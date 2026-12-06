use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::contract::{DeclaredStock, HoldError, HoldLine, ReleaseReason, StockLedger, StockLevel, StockReservations};
use super::model::*;
use super::repository::InventoryRepository;
use crate::error::AppError;
use crate::shared::outbox::{self, NewOutboxEvent};

#[derive(Clone)]
pub struct InventoryService {
    repo: InventoryRepository,
}

/// Merges duplicate offers and sorts by offer id: the single global lock order for stock rows.
pub fn normalize_lines(lines: &[HoldLine]) -> Result<Vec<(Uuid, i32)>, HoldError> {
    let mut merged: std::collections::BTreeMap<Uuid, i32> = std::collections::BTreeMap::new();
    for l in lines {
        if l.quantity <= 0 {
            return Err(HoldError::Insufficient { offer_id: l.offer_id, available: 0, requested: l.quantity });
        }
        let e = merged.entry(l.offer_id).or_insert(0);
        *e = e.checked_add(l.quantity).ok_or(HoldError::Insufficient { offer_id: l.offer_id, available: 0, requested: i32::MAX })?;
    }
    Ok(merged.into_iter().collect())
}

fn line_payload(lines: &[(Uuid, i32)]) -> Vec<ReservationLineV1> {
    lines.iter().map(|(o, q)| ReservationLineV1 { offer_id: *o, quantity: *q }).collect()
}

fn event<T: serde::Serialize>(aggregate: Uuid, name: &'static str, payload: &T) -> Result<NewOutboxEvent, HoldError> {
    let value = serde_json::to_value(payload).map_err(|e| HoldError::Store(e.to_string()))?;
    Ok(NewOutboxEvent::new("inventory", aggregate, name, 1, value))
}

impl InventoryService {
    pub fn new(repo: InventoryRepository) -> Self {
        Self { repo }
    }

    async fn close_held(
        conn: &mut PgConnection,
        id: Uuid,
        status: ReservationStatus,
        reason: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, HoldError> {
        let Some(r) = InventoryRepository::lock_reservation(conn, id).await? else {
            return Ok(false);
        };
        if r.status != "HELD" {
            return Ok(false);
        }
        let lines = InventoryRepository::lines(conn, id).await?;
        for (offer_id, qty) in &lines {
            InventoryRepository::unreserve(conn, *offer_id, *qty, now).await?;
        }
        InventoryRepository::close(conn, id, status.as_db(), reason, now).await?;
        let payload = ReservationReleasedV1 {
            reservation_id: id,
            holder_ref: r.holder_ref,
            reason: reason.to_string(),
            lines: line_payload(&lines),
            released_at: now,
        };
        outbox::enqueue(conn, &event(id, "reservation_released", &payload)?).await?;
        Ok(true)
    }

    /// Backstop sweeper: expires holds whose owner never closed them (`grace` after `expires_at`).
    /// The normal path is the owner (Ordering) releasing its hold in the same transaction as its own
    /// state change; this only guarantees stock is never stranded. One reservation per transaction keeps
    /// lock order global (offer-id order) and lets several replicas sweep concurrently.
    pub async fn expire_overdue(&self, grace: Duration, max: usize) -> Result<usize, AppError> {
        let mut done = 0;
        while done < max {
            let mut tx = self.repo.pool().begin().await?;
            let now = Utc::now();
            let Some(id) = InventoryRepository::claim_overdue(&mut tx, now - grace).await? else {
                tx.rollback().await?;
                break;
            };
            Self::close_held(&mut tx, id, ReservationStatus::Expired, ReleaseReason::Expired.as_str(), now).await?;
            tx.commit().await?;
            done += 1;
        }
        Ok(done)
    }
}

#[async_trait]
impl StockLedger for InventoryService {
    async fn levels(&self, offer_ids: &[Uuid]) -> Result<Vec<StockLevel>, AppError> {
        Ok(self.repo.levels(offer_ids).await?)
    }

    async fn declare_on_hand(&self, conn: &mut PgConnection, offer_id: Uuid, on_hand: i32, at: DateTime<Utc>) -> Result<DeclaredStock, AppError> {
        let (previous_on_hand, on_hand, reserved) = InventoryRepository::declare(conn, offer_id, on_hand, at).await?;
        if on_hand < reserved && previous_on_hand != Some(on_hand) {
            let payload = StockShortfallDetectedV1 { offer_id, on_hand, reserved, shortfall: reserved - on_hand, detected_at: at };
            let ev = NewOutboxEvent::new("inventory", offer_id, "stock_shortfall_detected", 1, serde_json::to_value(payload).map_err(|_| AppError::Internal)?);
            outbox::enqueue(conn, &ev).await?;
        }
        Ok(DeclaredStock { previous_on_hand, on_hand, reserved })
    }
}

#[async_trait]
impl StockReservations for InventoryService {
    async fn hold(&self, conn: &mut PgConnection, holder_ref: &str, lines: &[HoldLine], expires_at: DateTime<Utc>) -> Result<Uuid, HoldError> {
        let lines = normalize_lines(lines)?;
        let now = Utc::now();
        for (offer_id, qty) in &lines {
            if !InventoryRepository::try_reserve(conn, *offer_id, *qty, now).await? {
                return Err(match InventoryRepository::available(conn, *offer_id).await? {
                    Some(available) => HoldError::Insufficient { offer_id: *offer_id, available, requested: *qty },
                    None => HoldError::UnknownOffer(*offer_id),
                });
            }
        }
        let id = Uuid::new_v4();
        InventoryRepository::insert_reservation(conn, id, holder_ref, &lines, expires_at, now).await?;
        let payload = StockReservedV1 { reservation_id: id, holder_ref: holder_ref.to_string(), lines: line_payload(&lines), expires_at, reserved_at: now };
        outbox::enqueue(conn, &event(id, "stock_reserved", &payload)?).await?;
        Ok(id)
    }

    async fn release(&self, conn: &mut PgConnection, reservation_id: Uuid, reason: ReleaseReason) -> Result<bool, HoldError> {
        let status = match reason {
            ReleaseReason::Cancelled => ReservationStatus::Released,
            ReleaseReason::Expired => ReservationStatus::Expired,
        };
        Self::close_held(conn, reservation_id, status, reason.as_str(), Utc::now()).await
    }

    async fn commit(&self, conn: &mut PgConnection, reservation_id: Uuid) -> Result<(), HoldError> {
        let now = Utc::now();
        let r = InventoryRepository::lock_reservation(conn, reservation_id)
            .await?
            .ok_or(HoldError::NotHeld { status: "MISSING".into() })?;
        match r.status.as_str() {
            "COMMITTED" => return Ok(()),
            "HELD" if r.expires_at > now => {}
            "HELD" => return Err(HoldError::NotHeld { status: "EXPIRED".into() }),
            other => return Err(HoldError::NotHeld { status: other.to_string() }),
        }
        let lines = InventoryRepository::lines(conn, reservation_id).await?;
        for (offer_id, qty) in &lines {
            let on_hand = InventoryRepository::lock_on_hand(conn, *offer_id).await?;
            if on_hand < *qty {
                return Err(HoldError::Shortfall { offer_id: *offer_id, on_hand, requested: *qty });
            }
        }
        for (offer_id, qty) in &lines {
            InventoryRepository::consume(conn, *offer_id, *qty, now).await?;
        }
        InventoryRepository::close(conn, reservation_id, ReservationStatus::Committed.as_db(), "committed", now).await?;
        let payload = ReservationCommittedV1 { reservation_id, holder_ref: r.holder_ref, lines: line_payload(&lines), committed_at: now };
        outbox::enqueue(conn, &event(reservation_id, "reservation_committed", &payload)?).await?;
        Ok(())
    }

    async fn extend(&self, conn: &mut PgConnection, reservation_id: Uuid, until: DateTime<Utc>) -> Result<(), HoldError> {
        if InventoryRepository::extend(conn, reservation_id, until).await? {
            return Ok(());
        }
        let status = InventoryRepository::lock_reservation(conn, reservation_id).await?.map(|r| r.status).unwrap_or_else(|| "MISSING".into());
        Err(HoldError::NotHeld { status })
    }

    async fn check_committable(&self, conn: &mut PgConnection, reservation_id: Uuid) -> Result<(), HoldError> {
        let (status, expires_at, lines) =
            InventoryRepository::commit_preview(conn, reservation_id).await?.ok_or(HoldError::NotHeld { status: "MISSING".into() })?;
        match status.as_str() {
            "COMMITTED" => return Ok(()),
            "HELD" if expires_at > Utc::now() => {}
            "HELD" => return Err(HoldError::NotHeld { status: "EXPIRED".into() }),
            other => return Err(HoldError::NotHeld { status: other.to_string() }),
        }
        match lines.into_iter().find(|(_, qty, on_hand)| on_hand < qty) {
            Some((offer_id, requested, on_hand)) => Err(HoldError::Shortfall { offer_id, on_hand, requested }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_merged_and_sorted_into_global_lock_order() {
        let a = Uuid::from_u128(2);
        let b = Uuid::from_u128(1);
        let out = normalize_lines(&[HoldLine { offer_id: a, quantity: 1 }, HoldLine { offer_id: b, quantity: 2 }, HoldLine { offer_id: a, quantity: 3 }]).unwrap();
        assert_eq!(out, vec![(b, 2), (a, 4)]);
    }

    #[test]
    fn non_positive_quantities_are_rejected() {
        assert!(normalize_lines(&[HoldLine { offer_id: Uuid::nil(), quantity: 0 }]).is_err());
    }
}

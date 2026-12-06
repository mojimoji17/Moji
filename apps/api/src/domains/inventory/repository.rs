use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::contract::StockLevel;

/// Inventory-specific repository. Owns only the `inventory` schema.
#[derive(Clone)]
pub struct InventoryRepository {
    pool: PgPool,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ReservationRow {
    pub id: Uuid,
    pub holder_ref: String,
    pub status: String,
    pub expires_at: DateTime<Utc>,
}

impl InventoryRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn levels(&self, offer_ids: &[Uuid]) -> Result<Vec<StockLevel>, sqlx::Error> {
        let rows: Vec<(Uuid, i32, i32)> =
            sqlx::query_as("SELECT offer_id, on_hand, reserved FROM inventory.stock_levels WHERE offer_id = ANY($1)")
                .bind(offer_ids)
                .fetch_all(&self.pool)
                .await?;
        Ok(rows
            .into_iter()
            .map(|(offer_id, on_hand, reserved)| StockLevel { offer_id, on_hand, reserved, available: (on_hand - reserved).max(0) })
            .collect())
    }

    /// Upserts on_hand and returns (previous on_hand, new on_hand, reserved). Locks the row.
    pub async fn declare(conn: &mut PgConnection, offer_id: Uuid, on_hand: i32, at: DateTime<Utc>) -> Result<(Option<i32>, i32, i32), sqlx::Error> {
        let previous: Option<i32> =
            sqlx::query_scalar("SELECT on_hand FROM inventory.stock_levels WHERE offer_id = $1 FOR UPDATE")
                .bind(offer_id)
                .fetch_optional(&mut *conn)
                .await?;
        let (on_hand, reserved): (i32, i32) = sqlx::query_as(
            "INSERT INTO inventory.stock_levels (offer_id, on_hand, updated_at) VALUES ($1, $2, $3)
             ON CONFLICT (offer_id) DO UPDATE
                SET on_hand = EXCLUDED.on_hand,
                    version = inventory.stock_levels.version + CASE WHEN inventory.stock_levels.on_hand = EXCLUDED.on_hand THEN 0 ELSE 1 END,
                    updated_at = EXCLUDED.updated_at
             RETURNING on_hand, reserved",
        )
        .bind(offer_id)
        .bind(on_hand)
        .bind(at)
        .fetch_one(&mut *conn)
        .await?;
        Ok((previous, on_hand, reserved))
    }

    /// Conditional increment: succeeds only if enough free stock remains. Row lock serializes contenders.
    pub async fn try_reserve(conn: &mut PgConnection, offer_id: Uuid, qty: i32, at: DateTime<Utc>) -> Result<bool, sqlx::Error> {
        let n = sqlx::query(
            "UPDATE inventory.stock_levels
                SET reserved = reserved + $2, version = version + 1, updated_at = $3
              WHERE offer_id = $1 AND on_hand - reserved >= $2",
        )
        .bind(offer_id)
        .bind(qty)
        .bind(at)
        .execute(conn)
        .await?
        .rows_affected();
        Ok(n == 1)
    }

    pub async fn available(conn: &mut PgConnection, offer_id: Uuid) -> Result<Option<i32>, sqlx::Error> {
        sqlx::query_scalar("SELECT GREATEST(on_hand - reserved, 0) FROM inventory.stock_levels WHERE offer_id = $1")
            .bind(offer_id)
            .fetch_optional(conn)
            .await
    }

    pub async fn insert_reservation(
        conn: &mut PgConnection,
        id: Uuid,
        holder_ref: &str,
        lines: &[(Uuid, i32)],
        expires_at: DateTime<Utc>,
        at: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO inventory.reservations (id, holder_ref, status, expires_at, created_at) VALUES ($1, $2, 'HELD', $3, $4)")
            .bind(id)
            .bind(holder_ref)
            .bind(expires_at)
            .bind(at)
            .execute(&mut *conn)
            .await?;
        let offers: Vec<Uuid> = lines.iter().map(|l| l.0).collect();
        let qtys: Vec<i32> = lines.iter().map(|l| l.1).collect();
        sqlx::query(
            "INSERT INTO inventory.reservation_lines (reservation_id, offer_id, quantity)
             SELECT $1, o, q FROM UNNEST($2::uuid[], $3::int[]) AS t(o, q)",
        )
        .bind(id)
        .bind(&offers)
        .bind(&qtys)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    pub async fn lock_reservation(conn: &mut PgConnection, id: Uuid) -> Result<Option<ReservationRow>, sqlx::Error> {
        sqlx::query_as::<_, ReservationRow>("SELECT id, holder_ref, status, expires_at FROM inventory.reservations WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(conn)
            .await
    }

    /// Lines in offer-id order (the global lock order).
    pub async fn lines(conn: &mut PgConnection, id: Uuid) -> Result<Vec<(Uuid, i32)>, sqlx::Error> {
        sqlx::query_as("SELECT offer_id, quantity FROM inventory.reservation_lines WHERE reservation_id = $1 ORDER BY offer_id")
            .bind(id)
            .fetch_all(conn)
            .await
    }

    pub async fn unreserve(conn: &mut PgConnection, offer_id: Uuid, qty: i32, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE inventory.stock_levels SET reserved = reserved - $2, version = version + 1, updated_at = $3 WHERE offer_id = $1",
        )
        .bind(offer_id)
        .bind(qty)
        .bind(at)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// Locks the level and returns on_hand (for commit-time shortfall checks).
    pub async fn lock_on_hand(conn: &mut PgConnection, offer_id: Uuid) -> Result<i32, sqlx::Error> {
        sqlx::query_scalar("SELECT on_hand FROM inventory.stock_levels WHERE offer_id = $1 FOR UPDATE")
            .bind(offer_id)
            .fetch_one(conn)
            .await
    }

    pub async fn consume(conn: &mut PgConnection, offer_id: Uuid, qty: i32, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE inventory.stock_levels
                SET on_hand = on_hand - $2, reserved = reserved - $2, version = version + 1, updated_at = $3
              WHERE offer_id = $1",
        )
        .bind(offer_id)
        .bind(qty)
        .bind(at)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn close(conn: &mut PgConnection, id: Uuid, status: &str, reason: &str, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE inventory.reservations SET status = $2, close_reason = $3, closed_at = $4 WHERE id = $1")
            .bind(id)
            .bind(status)
            .bind(reason)
            .bind(at)
            .execute(conn)
            .await?;
        Ok(())
    }

    /// Picks one overdue HELD reservation, skipping rows other replicas are working on.
    pub async fn claim_overdue(conn: &mut PgConnection, cutoff: DateTime<Utc>) -> Result<Option<Uuid>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT id FROM inventory.reservations
              WHERE status = 'HELD' AND expires_at <= $1
              ORDER BY expires_at LIMIT 1 FOR UPDATE SKIP LOCKED",
        )
        .bind(cutoff)
        .fetch_optional(conn)
        .await
    }

    /// Moves a HELD reservation's deadline later (never earlier). Returns false when it is not HELD.
    pub async fn extend(conn: &mut PgConnection, id: Uuid, until: DateTime<Utc>) -> Result<bool, sqlx::Error> {
        let r = sqlx::query("UPDATE inventory.reservations SET expires_at = GREATEST(expires_at, $2) WHERE id = $1 AND status = 'HELD'")
            .bind(id)
            .bind(until)
            .execute(conn)
            .await?;
        Ok(r.rows_affected() == 1)
    }

    /// Read-only commit preview: the reservation row and, per line, the seller's current on-hand.
    pub async fn commit_preview(conn: &mut PgConnection, id: Uuid) -> Result<Option<(String, DateTime<Utc>, Vec<(Uuid, i32, i32)>)>, sqlx::Error> {
        let Some((status, expires_at)) =
            sqlx::query_as::<_, (String, DateTime<Utc>)>("SELECT status, expires_at FROM inventory.reservations WHERE id = $1")
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?
        else {
            return Ok(None);
        };
        let lines = sqlx::query_as::<_, (Uuid, i32, i32)>(
            "SELECT l.offer_id, l.quantity, s.on_hand FROM inventory.reservation_lines l
               JOIN inventory.stock_levels s ON s.offer_id = l.offer_id
              WHERE l.reservation_id = $1 ORDER BY l.offer_id",
        )
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
        Ok(Some((status, expires_at, lines)))
    }
}

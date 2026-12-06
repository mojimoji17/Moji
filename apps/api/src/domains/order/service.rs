use chrono::{Duration, Utc};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

use super::model::*;
use super::repository::{OrderRepository, PRICE_LOCK_POLICY};
use crate::domains::catalog::contract::{OfferQuote, PriceBook};
use crate::domains::inventory::contract::{HoldError, HoldLine, ReleaseReason, StockReservations};
use crate::domains::identity::model::Principal;
use crate::domains::identity::policy;
use crate::error::AppError;
use crate::shared::idempotency::{self, Claim};
use crate::shared::outbox::{self, NewOutboxEvent};
use crate::shared::text::normalize_iran_mobile;

pub const IDEMPOTENCY_SCOPE: &str = "ordering.place_order";

pub struct PlaceOrderOutcome {
    pub status: u16,
    pub body: serde_json::Value,
    pub replayed: bool,
}

#[derive(Clone)]
pub struct OrderService {
    repo: OrderRepository,
    price_book: Arc<dyn PriceBook>,
    reservations: Arc<dyn StockReservations>,
    price_lock: Duration,
}

/// Translates an inventory refusal into a buyer-facing message using the quoted titles.
fn hold_error(e: HoldError, quotes: &[OrderLine]) -> AppError {
    let title = |id: Uuid| quotes.iter().find(|l| l.offer_id == id).map(|l| l.title.clone()).unwrap_or_else(|| id.to_string());
    match e {
        HoldError::Insufficient { offer_id, available, requested } => AppError::Unprocessable(format!(
            "موجودی «{}» کافی نیست (قابل خرید: {available}، درخواستی: {requested})",
            title(offer_id)
        )),
        HoldError::UnknownOffer(offer_id) => AppError::Unprocessable(format!("موجودی «{}» در انبار ثبت نشده است", title(offer_id))),
        other => other.into(),
    }
}

/// Pure validation and normalization; no I/O. Unit-tested.
pub fn validate(cmd: &PlaceOrderCommand) -> Result<PlaceOrderCommand, AppError> {
    if cmd.lines.is_empty() || cmd.lines.len() > MAX_LINES {
        return Err(AppError::BadRequest(format!("سفارش باید بین ۱ تا {MAX_LINES} قلم داشته باشد")));
    }
    let mut seen = HashSet::new();
    for line in &cmd.lines {
        if !(1..=MAX_QUANTITY).contains(&line.quantity) {
            return Err(AppError::BadRequest(format!("تعداد هر قلم باید بین ۱ تا {MAX_QUANTITY} باشد")));
        }
        if !seen.insert(line.offer_id) {
            return Err(AppError::BadRequest("هر پیشنهاد فروش فقط یک بار در سفارش مجاز است".into()));
        }
    }
    let phone = normalize_iran_mobile(&cmd.customer_phone)
        .ok_or_else(|| AppError::BadRequest("شماره موبایل معتبر نیست (نمونه: 09123456789)".into()))?;
    let trimmed = |s: &str, label: &str, min: usize| -> Result<String, AppError> {
        let t = s.trim();
        if t.chars().count() < min || t.chars().count() > 500 {
            return Err(AppError::BadRequest(format!("{label} معتبر نیست")));
        }
        Ok(t.to_string())
    };
    Ok(PlaceOrderCommand {
        lines: cmd.lines.clone(),
        customer_phone: phone,
        shipping_province: trimmed(&cmd.shipping_province, "استان", 2)?,
        shipping_city: trimmed(&cmd.shipping_city, "شهر", 2)?,
        delivery_address: trimmed(&cmd.delivery_address, "آدرس تحویل", 10)?,
    })
}

/// Prices the order strictly from authoritative quotes. Pure function; unit-tested.
pub fn price_lines(cmd: &PlaceOrderCommand, quotes: &[OfferQuote]) -> Result<(Vec<OrderLine>, i64), AppError> {
    let by_id: HashMap<Uuid, &OfferQuote> = quotes.iter().map(|q| (q.offer_id, q)).collect();
    let mut lines = Vec::with_capacity(cmd.lines.len());
    let mut subtotal: i64 = 0;
    for (idx, req) in cmd.lines.iter().enumerate() {
        let q = by_id
            .get(&req.offer_id)
            .ok_or_else(|| AppError::Unprocessable(format!("پیشنهاد فروش {} در کاتالوگ وجود ندارد", req.offer_id)))?;
        if q.available_quantity < req.quantity {
            return Err(AppError::Unprocessable(format!(
                "موجودی «{}» کافی نیست (موجود: {}، درخواستی: {})",
                q.title, q.available_quantity, req.quantity
            )));
        }
        let line_total = q
            .unit_price_tomans
            .checked_mul(req.quantity as i64)
            .ok_or_else(|| AppError::Unprocessable("مبلغ سفارش بیش از حد مجاز است".into()))?;
        subtotal = subtotal
            .checked_add(line_total)
            .ok_or_else(|| AppError::Unprocessable("مبلغ سفارش بیش از حد مجاز است".into()))?;
        lines.push(OrderLine {
            line_no: idx as i32 + 1,
            offer_id: q.offer_id,
            product_id: q.product_id,
            seller_id: q.seller_id,
            title: q.title.clone(),
            unit_price_tomans: q.unit_price_tomans,
            quantity: req.quantity,
            line_total_tomans: line_total,
        });
    }
    Ok((lines, subtotal))
}

impl OrderService {
    pub fn new(
        repo: OrderRepository,
        price_book: Arc<dyn PriceBook>,
        reservations: Arc<dyn StockReservations>,
        price_lock_minutes: i64,
    ) -> Self {
        Self { repo, price_book, reservations, price_lock: Duration::minutes(price_lock_minutes) }
    }

    /// Places an order exactly once per Idempotency-Key.
    /// Order rows, the idempotency record and the outbox event commit in ONE transaction.
    /// Idempotency keys are scoped per customer: a key reused by another customer is a different request,
    /// and can never replay (or reveal) someone else's order.
    pub async fn place_order(&self, actor: &Principal, idempotency_key: &str, raw: PlaceOrderCommand) -> Result<PlaceOrderOutcome, AppError> {
        idempotency::validate_key(idempotency_key)?;
        let scope = format!("{IDEMPOTENCY_SCOPE}:{}", actor.user_id);
        let scope = scope.as_str();
        let fingerprint = idempotency::fingerprint(&raw);
        let cmd = validate(&raw)?;

        // 1. Fast path: completed replay, without holding a transaction.
        if let Some(Claim::Replay { status, body }) =
            idempotency::find_completed(self.repo.pool(), scope, idempotency_key, &fingerprint).await?
        {
            return Ok(PlaceOrderOutcome { status, body, replayed: true });
        }

        // 2. Authoritative quotes from the Catalog contract, BEFORE opening our transaction.
        //    Calling another domain while holding a pooled transaction would starve the pool under
        //    concurrent duplicates (found by the concurrency integration test).
        let offer_ids: Vec<Uuid> = cmd.lines.iter().map(|l| l.offer_id).collect();
        let priced = match self.price_book.quote(&offer_ids).await {
            Ok(quotes) => price_lines(&cmd, &quotes),
            Err(e) => Err(e),
        };
        let (lines, subtotal) = match priced {
            Ok(v) => v,
            Err(e) => {
                // A concurrent original may have completed meanwhile: honour it rather than failing the retry.
                if let Some(Claim::Replay { status, body }) =
                    idempotency::find_completed(self.repo.pool(), scope, idempotency_key, &fingerprint).await?
                {
                    return Ok(PlaceOrderOutcome { status, body, replayed: true });
                }
                return Err(e);
            }
        };

        // 3. Claim the key and write order + outbox + response atomically.
        let mut tx = self.repo.pool().begin().await?;
        if let Claim::Replay { status, body } = idempotency::claim(&mut tx, scope, idempotency_key, &fingerprint).await? {
            tx.rollback().await?;
            return Ok(PlaceOrderOutcome { status, body, replayed: true });
        }

        // 4. Hold stock in the SAME transaction: the order and its hold commit or vanish together.
        //    Concurrent duplicates are already serialized by the idempotency claim above, so a retry can
        //    never hold twice; competing buyers are serialized by the stock row locks.
        let now = Utc::now();
        let order_id = Uuid::new_v4();
        let expires_at = now + self.price_lock;
        let hold_lines: Vec<HoldLine> = lines.iter().map(|l| HoldLine { offer_id: l.offer_id, quantity: l.quantity }).collect();
        let reservation_id = match self.reservations.hold(&mut tx, &format!("ordering.order:{order_id}"), &hold_lines, expires_at).await {
            Ok(id) => id,
            Err(e) => {
                tx.rollback().await?;
                return Err(hold_error(e, &lines));
            }
        };

        let order = Order {
            id: order_id,
            customer_id: Some(actor.user_id),
            status: OrderStatus::PriceLocked,
            customer_phone: cmd.customer_phone.clone(),
            shipping: ShippingAddress {
                province: cmd.shipping_province.clone(),
                city: cmd.shipping_city.clone(),
                address: cmd.delivery_address.clone(),
            },
            lines,
            subtotal_tomans: subtotal,
            total_tomans: subtotal, // shipping & fees are added by Fulfillment/Pricing in later slices
            price_lock: PriceLock { locked_at: now, expires_at, policy: PRICE_LOCK_POLICY.into() },
            reservation_id: Some(reservation_id),
            created_at: now,
        };

        OrderRepository::insert(&mut tx, &order, idempotency_key).await?;

        let seller_ids: Vec<Uuid> = order.lines.iter().map(|l| l.seller_id).collect::<BTreeSet<_>>().into_iter().collect();
        let payload = OrderPlacedV1 {
            order_id: order.id,
            total_tomans: order.total_tomans,
            line_count: order.lines.len(),
            seller_ids,
            shipping_province: order.shipping.province.clone(),
            price_lock_expires_at: order.price_lock.expires_at,
            placed_at: now,
        };
        let event = NewOutboxEvent::new("ordering", order.id, "order_placed", 1, serde_json::to_value(payload).map_err(|_| AppError::Internal)?);
        outbox::enqueue(&mut tx, &event).await?;

        let body = serde_json::to_value(PlaceOrderResponse { order, event_id: event.id }).map_err(|_| AppError::Internal)?;
        idempotency::complete(&mut tx, scope, idempotency_key, 201, &body).await?;
        tx.commit().await?;

        Ok(PlaceOrderOutcome { status: 201, body, replayed: false })
    }

    /// Cancels an open order and returns its stock, atomically. Idempotent: cancelling a cancelled order
    /// returns it unchanged. Orders past payment cannot be cancelled here (refunds/disputes own that path).
    pub async fn cancel_order(&self, actor: &Principal, id: Uuid) -> Result<Order, AppError> {
        let mut tx = self.repo.pool().begin().await?;
        let state = OrderRepository::lock_state(&mut tx, id).await?.ok_or_else(|| AppError::NotFound("سفارش یافت نشد".into()))?;
        policy::require_owner_or_admin(actor, state.customer_id, "سفارش یافت نشد")?;
        let status = OrderStatus::from_db(&state.status).ok_or(AppError::Internal)?;
        if status == OrderStatus::Cancelled {
            tx.rollback().await?;
            return self.get_order(actor, id).await;
        }
        if !status.is_open() {
            return Err(AppError::Conflict("این سفارش در وضعیت فعلی قابل لغو نیست".into()));
        }
        let now = Utc::now();
        OrderRepository::close(&mut tx, id, OrderStatus::Cancelled, "cancelled_by_customer", now).await?;
        if let Some(rid) = state.reservation_id {
            self.reservations.release(&mut tx, rid, ReleaseReason::Cancelled).await?;
        }
        let payload = OrderCancelledV1 { order_id: id, cancelled_by: actor.user_id, previous_status: status, reservation_id: state.reservation_id, cancelled_at: now };
        let event = NewOutboxEvent::new("ordering", id, "order_cancelled", 1, serde_json::to_value(payload).map_err(|_| AppError::Internal)?);
        outbox::enqueue(&mut tx, &event).await?;
        tx.commit().await?;
        self.get_order(actor, id).await
    }

    /// Expires price-locked orders whose lock elapsed and returns their stock, one order per transaction
    /// (`SKIP LOCKED`: safe with several replicas). Returns how many orders were expired.
    pub async fn expire_due(&self, max: usize) -> Result<usize, AppError> {
        let mut done = 0;
        while done < max {
            let mut tx = self.repo.pool().begin().await?;
            let now = Utc::now();
            let Some(state) = OrderRepository::claim_lock_expired(&mut tx, now).await? else {
                tx.rollback().await?;
                break;
            };
            OrderRepository::close(&mut tx, state.id, OrderStatus::PriceLockExpired, "price_lock_expired", now).await?;
            if let Some(rid) = state.reservation_id {
                self.reservations.release(&mut tx, rid, ReleaseReason::Expired).await?;
            }
            let payload = OrderPriceLockExpiredV1 {
                order_id: state.id,
                reservation_id: state.reservation_id,
                price_lock_expires_at: state.price_lock_expires_at,
                expired_at: now,
            };
            let event = NewOutboxEvent::new("ordering", state.id, "order_price_lock_expired", 1, serde_json::to_value(payload).map_err(|_| AppError::Internal)?);
            outbox::enqueue(&mut tx, &event).await?;
            tx.commit().await?;
            done += 1;
        }
        Ok(done)
    }

    pub async fn get_order(&self, actor: &Principal, id: Uuid) -> Result<Order, AppError> {
        let order = self.repo.find(id).await?.ok_or_else(|| AppError::NotFound("سفارش یافت نشد".into()))?;
        policy::require_owner_or_admin(actor, order.customer_id, "سفارش یافت نشد")?;
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote(price: i64, qty: i32) -> OfferQuote {
        OfferQuote {
            offer_id: Uuid::new_v4(),
            product_id: Uuid::new_v4(),
            seller_id: Uuid::new_v4(),
            title: "لپ‌تاپ".into(),
            unit_price_tomans: price,
            available_quantity: qty,
            price_updated_at: Utc::now(),
        }
    }

    fn cmd(lines: Vec<OrderLineRequest>) -> PlaceOrderCommand {
        PlaceOrderCommand {
            lines,
            customer_phone: "۰۹۱۲۳۴۵۶۷۸۹".into(),
            shipping_province: "تهران".into(),
            shipping_city: "تهران".into(),
            delivery_address: "خیابان آزادی، پلاک ۱۲، واحد ۳".into(),
        }
    }

    #[test]
    fn prices_from_catalog_quotes_only() {
        let q1 = quote(18_500_000, 5);
        let q2 = quote(450_000, 10);
        let c = cmd(vec![
            OrderLineRequest { offer_id: q1.offer_id, quantity: 1 },
            OrderLineRequest { offer_id: q2.offer_id, quantity: 2 },
        ]);
        let (lines, subtotal) = price_lines(&c, &[q1, q2]).unwrap();
        assert_eq!(subtotal, 19_400_000);
        assert_eq!(lines[1].line_total_tomans, 900_000);
    }

    #[test]
    fn rejects_unknown_offer_and_insufficient_stock() {
        let q = quote(1_000_000, 1);
        let unknown = cmd(vec![OrderLineRequest { offer_id: Uuid::new_v4(), quantity: 1 }]);
        assert!(matches!(price_lines(&unknown, &[q.clone()]), Err(AppError::Unprocessable(_))));
        let too_many = cmd(vec![OrderLineRequest { offer_id: q.offer_id, quantity: 2 }]);
        assert!(matches!(price_lines(&too_many, &[q]), Err(AppError::Unprocessable(_))));
    }

    #[test]
    fn validation_normalizes_phone_and_rejects_duplicates() {
        let id = Uuid::new_v4();
        let ok = validate(&cmd(vec![OrderLineRequest { offer_id: id, quantity: 1 }])).unwrap();
        assert_eq!(ok.customer_phone, "09123456789");
        let dup = cmd(vec![OrderLineRequest { offer_id: id, quantity: 1 }, OrderLineRequest { offer_id: id, quantity: 2 }]);
        assert!(validate(&dup).is_err());
    }
}

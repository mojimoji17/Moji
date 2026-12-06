use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{Order, OrderLine, OrderStatus, PriceLock, ShippingAddress};

/// Ordering-specific repository. Owns only the `ordering` schema.
#[derive(Clone)]
pub struct OrderRepository {
    pool: PgPool,
}

#[derive(sqlx::FromRow)]
struct OrderRow {
    id: Uuid,
    customer_id: Option<Uuid>,
    status: String,
    customer_phone: String,
    shipping_province: String,
    shipping_city: String,
    delivery_address: String,
    subtotal_tomans: i64,
    total_tomans: i64,
    price_locked_at: DateTime<Utc>,
    price_lock_expires_at: DateTime<Utc>,
    reservation_id: Option<Uuid>,
    payment_window_ends_at: Option<DateTime<Utc>>,
    paid_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

/// Minimal locked view used for state transitions.
#[derive(Debug, sqlx::FromRow)]
pub struct OrderStateRow {
    pub id: Uuid,
    pub customer_id: Option<Uuid>,
    pub status: String,
    pub reservation_id: Option<Uuid>,
    pub price_lock_expires_at: DateTime<Utc>,
    pub payment_window_ends_at: Option<DateTime<Utc>>,
    pub payment_ref: Option<Uuid>,
    pub total_tomans: i64,
    pub customer_phone: String,
}

const STATE_COLUMNS: &str =
    "id, customer_id, status, reservation_id, price_lock_expires_at, payment_window_ends_at, payment_ref, total_tomans, customer_phone";

#[derive(sqlx::FromRow)]
struct LineRow {
    line_no: i32,
    offer_id: Uuid,
    product_id: Uuid,
    seller_id: Uuid,
    title_snapshot: String,
    unit_price_tomans: i64,
    quantity: i32,
    line_total_tomans: i64,
}

pub const PRICE_LOCK_POLICY: &str =
    "قیمت هر قلم در لحظه ثبت سفارش از کاتالوگ خوانده و تا پایان مهلت قفل قیمت ثابت می‌ماند؛ تغییر قیمت فروشنده پس از ثبت، روی این سفارش اثری ندارد.";

impl OrderRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn insert(conn: &mut PgConnection, order: &Order, idempotency_key: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO ordering.orders (id, customer_id, customer_phone, shipping_province, shipping_city, delivery_address,
                status, subtotal_tomans, total_tomans, price_locked_at, price_lock_expires_at, idempotency_key, created_at, updated_at,
                reservation_id)
             VALUES ($1,$13,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$12,$14)",
        )
        .bind(order.id)
        .bind(&order.customer_phone)
        .bind(&order.shipping.province)
        .bind(&order.shipping.city)
        .bind(&order.shipping.address)
        .bind(order.status.as_db())
        .bind(order.subtotal_tomans)
        .bind(order.total_tomans)
        .bind(order.price_lock.locked_at)
        .bind(order.price_lock.expires_at)
        .bind(idempotency_key)
        .bind(order.created_at)
        .bind(order.customer_id)
        .bind(order.reservation_id)
        .execute(&mut *conn)
        .await?;

        for line in &order.lines {
            sqlx::query(
                "INSERT INTO ordering.order_lines (order_id, line_no, offer_id, product_id, seller_id, title_snapshot,
                    unit_price_tomans, quantity, line_total_tomans)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            )
            .bind(order.id)
            .bind(line.line_no)
            .bind(line.offer_id)
            .bind(line.product_id)
            .bind(line.seller_id)
            .bind(&line.title)
            .bind(line.unit_price_tomans)
            .bind(line.quantity)
            .bind(line.line_total_tomans)
            .execute(&mut *conn)
            .await?;
        }
        Ok(())
    }

    pub async fn find(&self, id: Uuid) -> Result<Option<Order>, sqlx::Error> {
        let Some(row) = sqlx::query_as::<_, OrderRow>(
            "SELECT id, customer_id, status, customer_phone, shipping_province, shipping_city, delivery_address,
                    subtotal_tomans, total_tomans, price_locked_at, price_lock_expires_at, reservation_id,
                    payment_window_ends_at, paid_at, created_at
               FROM ordering.orders WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };

        let lines = sqlx::query_as::<_, LineRow>(
            "SELECT line_no, offer_id, product_id, seller_id, title_snapshot, unit_price_tomans, quantity, line_total_tomans
               FROM ordering.order_lines WHERE order_id = $1 ORDER BY line_no",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;

        let status = OrderStatus::from_db(&row.status)
            .ok_or_else(|| sqlx::Error::Decode(format!("unknown order status {}", row.status).into()))?;
        Ok(Some(Order {
            id: row.id,
            customer_id: row.customer_id,
            status,
            customer_phone: row.customer_phone,
            shipping: ShippingAddress { province: row.shipping_province, city: row.shipping_city, address: row.delivery_address },
            lines: lines
                .into_iter()
                .map(|l| OrderLine {
                    line_no: l.line_no,
                    offer_id: l.offer_id,
                    product_id: l.product_id,
                    seller_id: l.seller_id,
                    title: l.title_snapshot,
                    unit_price_tomans: l.unit_price_tomans,
                    quantity: l.quantity,
                    line_total_tomans: l.line_total_tomans,
                })
                .collect(),
            subtotal_tomans: row.subtotal_tomans,
            total_tomans: row.total_tomans,
            price_lock: PriceLock { locked_at: row.price_locked_at, expires_at: row.price_lock_expires_at, policy: PRICE_LOCK_POLICY.into() },
            reservation_id: row.reservation_id,
            payment_window_ends_at: row.payment_window_ends_at,
            paid_at: row.paid_at,
            created_at: row.created_at,
        }))
    }

    pub async fn lock_state(conn: &mut PgConnection, id: Uuid) -> Result<Option<OrderStateRow>, sqlx::Error> {
        sqlx::query_as::<_, OrderStateRow>(&format!("SELECT {STATE_COLUMNS} FROM ordering.orders WHERE id = $1 FOR UPDATE"))
            .bind(id)
            .fetch_optional(conn)
            .await
    }

    /// Unlocked snapshot of the state (read-only checks).
    pub async fn read_state(conn: &mut PgConnection, id: Uuid) -> Result<Option<OrderStateRow>, sqlx::Error> {
        sqlx::query_as::<_, OrderStateRow>(&format!("SELECT {STATE_COLUMNS} FROM ordering.orders WHERE id = $1"))
            .bind(id)
            .fetch_optional(conn)
            .await
    }

    pub async fn open_payment_window(conn: &mut PgConnection, id: Uuid, until: DateTime<Utc>, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE ordering.orders SET status = 'PAYMENT_PENDING', payment_window_ends_at = $2, updated_at = $3, version = version + 1
              WHERE id = $1",
        )
        .bind(id)
        .bind(until)
        .bind(at)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn set_status(conn: &mut PgConnection, id: Uuid, status: OrderStatus, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE ordering.orders SET status = $2, updated_at = $3, version = version + 1 WHERE id = $1")
            .bind(id)
            .bind(status.as_db())
            .bind(at)
            .execute(conn)
            .await?;
        Ok(())
    }

    pub async fn mark_paid(conn: &mut PgConnection, id: Uuid, payment_ref: Uuid, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE ordering.orders SET status = 'PAID', paid_at = $3, payment_ref = $2, updated_at = $3, version = version + 1 WHERE id = $1",
        )
        .bind(id)
        .bind(payment_ref)
        .bind(at)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn mark_refund_pending(conn: &mut PgConnection, id: Uuid, payment_ref: Uuid, reason: &str, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE ordering.orders SET status = 'REFUND_PENDING', payment_ref = $2, close_reason = $3, updated_at = $4, version = version + 1
              WHERE id = $1",
        )
        .bind(id)
        .bind(payment_ref)
        .bind(reason)
        .bind(at)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn close(conn: &mut PgConnection, id: Uuid, status: OrderStatus, reason: &str, at: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE ordering.orders SET status = $2, close_reason = $3, closed_at = $4, updated_at = $4, version = version + 1 WHERE id = $1",
        )
        .bind(id)
        .bind(status.as_db())
        .bind(reason)
        .bind(at)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// One price-locked order whose lock has elapsed, skipping rows other replicas hold.
    pub async fn claim_lock_expired(conn: &mut PgConnection, now: DateTime<Utc>) -> Result<Option<OrderStateRow>, sqlx::Error> {
        // PAYMENT_PENDING belongs to Payment (its reconciler closes windows). The second clause is only a
        // backstop so an order can never stay pending forever if that owner fails.
        sqlx::query_as::<_, OrderStateRow>(&format!(
            "SELECT {STATE_COLUMNS} FROM ordering.orders
              WHERE (status = 'PRICE_LOCKED' AND price_lock_expires_at <= $1)
                 OR (status = 'PAYMENT_PENDING' AND payment_window_ends_at <= $1 - interval '1 hour')
              ORDER BY price_lock_expires_at LIMIT 1 FOR UPDATE SKIP LOCKED"
        ))
        .bind(now)
        .fetch_optional(conn)
        .await
    }
}

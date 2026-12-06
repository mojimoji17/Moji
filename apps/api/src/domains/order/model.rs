use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_LINES: usize = 50;
pub const MAX_QUANTITY: i32 = 100;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderStatus {
    PriceLocked,
    PaymentPending,
    Paid,
    /// Money was captured but the order could not take it (stock gone, order closed): refund owed.
    RefundPending,
    FulfillmentProcessing,
    Shipped,
    Delivered,
    Disputed,
    Cancelled,
    PriceLockExpired,
}

impl OrderStatus {
    pub fn as_db(&self) -> &'static str {
        match self {
            OrderStatus::PriceLocked => "PRICE_LOCKED",
            OrderStatus::PaymentPending => "PAYMENT_PENDING",
            OrderStatus::Paid => "PAID",
            OrderStatus::RefundPending => "REFUND_PENDING",
            OrderStatus::FulfillmentProcessing => "FULFILLMENT_PROCESSING",
            OrderStatus::Shipped => "SHIPPED",
            OrderStatus::Delivered => "DELIVERED",
            OrderStatus::Disputed => "DISPUTED",
            OrderStatus::Cancelled => "CANCELLED",
            OrderStatus::PriceLockExpired => "PRICE_LOCK_EXPIRED",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        Some(match s {
            "PRICE_LOCKED" => OrderStatus::PriceLocked,
            "PAYMENT_PENDING" => OrderStatus::PaymentPending,
            "PAID" => OrderStatus::Paid,
            "REFUND_PENDING" => OrderStatus::RefundPending,
            "FULFILLMENT_PROCESSING" => OrderStatus::FulfillmentProcessing,
            "SHIPPED" => OrderStatus::Shipped,
            "DELIVERED" => OrderStatus::Delivered,
            "DISPUTED" => OrderStatus::Disputed,
            "CANCELLED" => OrderStatus::Cancelled,
            "PRICE_LOCK_EXPIRED" => OrderStatus::PriceLockExpired,
            _ => return None,
        })
    }
}

/// Client request. Prices are NEVER accepted from the client: they come from the Catalog PriceBook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaceOrderCommand {
    pub lines: Vec<OrderLineRequest>,
    pub customer_phone: String,
    pub shipping_province: String,
    pub shipping_city: String,
    pub delivery_address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderLineRequest {
    pub offer_id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OrderLine {
    pub line_no: i32,
    pub offer_id: Uuid,
    pub product_id: Uuid,
    pub seller_id: Uuid,
    pub title: String,
    pub unit_price_tomans: i64,
    pub quantity: i32,
    pub line_total_tomans: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PriceLock {
    pub locked_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShippingAddress {
    pub province: String,
    pub city: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Order {
    pub id: Uuid,
    /// Owning customer (identity user id). `None` only for orders placed before Identity existed.
    pub customer_id: Option<Uuid>,
    pub status: OrderStatus,
    pub customer_phone: String,
    pub shipping: ShippingAddress,
    pub lines: Vec<OrderLine>,
    pub subtotal_tomans: i64,
    pub total_tomans: i64,
    pub price_lock: PriceLock,
    /// Inventory hold backing this order (identity reference to the Inventory context).
    /// Held until payment commits it, the customer cancels, or the price lock expires.
    #[serde(default)]
    pub reservation_id: Option<Uuid>,
    /// While PAYMENT_PENDING: price and stock are kept for the buyer at the gateway until this moment.
    #[serde(default)]
    pub payment_window_ends_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub paid_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl OrderStatus {
    /// States in which the order still holds stock and may be cancelled by its owner.
    pub fn is_open(&self) -> bool {
        matches!(self, OrderStatus::PriceLocked | OrderStatus::PaymentPending)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaceOrderResponse {
    pub order: Order,
    pub event_id: Uuid,
}

/// Event payload: `commerce.ordering.order_placed.v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderPlacedV1 {
    pub order_id: Uuid,
    pub total_tomans: i64,
    pub line_count: usize,
    pub seller_ids: Vec<Uuid>,
    pub shipping_province: String,
    pub price_lock_expires_at: DateTime<Utc>,
    pub placed_at: DateTime<Utc>,
}

/// Event payload: `commerce.ordering.order_cancelled.v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderCancelledV1 {
    pub order_id: Uuid,
    /// The acting user; the nil UUID when the system cancelled (e.g. stock no longer deliverable).
    pub cancelled_by: Uuid,
    pub previous_status: OrderStatus,
    pub reservation_id: Option<Uuid>,
    pub cancelled_at: DateTime<Utc>,
    /// Additive (v1-compatible): why the system cancelled. Absent for customer cancellations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Event payload: `commerce.ordering.order_price_lock_expired.v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderPriceLockExpiredV1 {
    pub order_id: Uuid,
    pub reservation_id: Option<Uuid>,
    pub price_lock_expires_at: DateTime<Utc>,
    pub expired_at: DateTime<Utc>,
}

/// Event payload: `commerce.ordering.order_paid.v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderPaidV1 {
    pub order_id: Uuid,
    pub payment_ref: Uuid,
    pub total_tomans: i64,
    pub reservation_id: Option<Uuid>,
    pub paid_at: DateTime<Utc>,
}

/// Event payload: `commerce.ordering.order_refund_pending.v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderRefundPendingV1 {
    pub order_id: Uuid,
    pub payment_ref: Uuid,
    pub previous_status: OrderStatus,
    pub reason: String,
    pub total_tomans: i64,
    pub detected_at: DateTime<Utc>,
}

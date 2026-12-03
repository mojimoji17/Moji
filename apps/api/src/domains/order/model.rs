use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::shared::types::Money;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderStatus {
    PriceLocked,
    PaymentPending,
    Paid,
    FulfillmentProcessing,
    Shipped,
    Delivered,
    Disputed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceLockGuarantee {
    pub locked_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub guaranteed_total_tomans: i64,
    pub inflation_buffer_absorbed_by_platform_tomans: i64,
    pub price_freeze_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateOrderCommand {
    pub solution_bundle_id: Uuid,
    pub customer_phone: String,
    pub customer_province: String,
    pub customer_city: String,
    pub delivery_address: String,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderPlacedEventPayload {
    pub order_id: Uuid,
    pub bundle_id: Uuid,
    pub total_amount_tomans: i64,
    pub customer_phone: String,
    pub idempotency_key: String,
    pub price_lock_expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub solution_bundle_id: Uuid,
    pub customer_phone: String,
    pub shipping_province: String,
    pub total_amount: Money,
    pub status: OrderStatus,
    pub price_lock: PriceLockGuarantee,
    pub idempotency_key: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderCreationResult {
    pub order: Order,
    pub outbox_event_id: Uuid,
    pub outbox_status: String,
    pub payment_url_simulation: String,
    pub message: String,
}

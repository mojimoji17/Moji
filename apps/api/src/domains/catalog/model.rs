use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Product {
    pub id: Uuid,
    pub sku: String,
    pub title: String,
    pub category: String,
    pub attributes: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

/// Offer read model: catalog facts merged with live stock from the Inventory contract.
#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    pub id: Uuid,
    pub product_id: Uuid,
    pub seller_id: Uuid,
    pub product_title: String,
    pub price_tomans: i64,
    /// Seller-declared on-hand quantity.
    pub stock_quantity: i32,
    /// Units held by unpaid orders (price-locked checkouts).
    pub reserved_quantity: i32,
    /// What a new buyer can take now: `max(stock_quantity - reserved_quantity, 0)`.
    pub available_quantity: i32,
    pub version: i64,
    pub price_updated_at: DateTime<Utc>,
    pub stock_verified_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProductCommand {
    pub sku: String,
    pub title: String,
    pub category: String,
    #[serde(default)]
    pub attributes: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertOfferCommand {
    pub price_tomans: i64,
    pub stock_quantity: i32,
}

/// Event payload: `commerce.catalog.offer_price_changed.v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfferPriceChangedV1 {
    pub offer_id: Uuid,
    pub product_id: Uuid,
    pub seller_id: Uuid,
    pub previous_price_tomans: Option<i64>,
    pub new_price_tomans: i64,
    pub change_pct: Option<f64>,
    pub changed_at: DateTime<Utc>,
}

/// Event payload: `commerce.catalog.offer_stock_changed.v1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfferStockChangedV1 {
    pub offer_id: Uuid,
    pub previous_quantity: Option<i32>,
    pub new_quantity: i32,
    pub verified_at: DateTime<Utc>,
}

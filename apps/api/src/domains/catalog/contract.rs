//! Published language of the Catalog context. Other domains depend on this trait, never on catalog tables.
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
pub struct OfferQuote {
    pub offer_id: Uuid,
    pub product_id: Uuid,
    pub seller_id: Uuid,
    pub title: String,
    pub unit_price_tomans: i64,
    pub available_quantity: i32,
    pub price_updated_at: DateTime<Utc>,
}

#[async_trait]
pub trait PriceBook: Send + Sync {
    /// Returns authoritative current quotes for the given offers. Missing offers are simply absent.
    async fn quote(&self, offer_ids: &[Uuid]) -> Result<Vec<OfferQuote>, AppError>;
}

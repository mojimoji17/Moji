use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IngestionSourceType {
    CsvFile,
    JsonFeed,
    TelegramCatalogText,
    DirectApi,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestSellerPayload {
    pub seller_id: Uuid,
    pub source_type: IngestionSourceType,
    pub raw_content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedProductItem {
    pub id: Uuid,
    pub raw_line: String,
    pub title: String,
    pub recognized_category: String,
    pub standardized_price_tomans: i64,
    pub recognized_currency: String,
    pub available_quantity: u32,
    pub detected_warranty: String,
    pub confidence_score: f32,
    pub validation_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestionBatchSummary {
    pub batch_id: Uuid,
    pub seller_id: Uuid,
    pub source_type: IngestionSourceType,
    pub total_raw_lines_detected: usize,
    pub successfully_normalized: usize,
    pub items: Vec<NormalizedProductItem>,
    pub trust_impact_note: String,
    pub processed_at: DateTime<Utc>,
}

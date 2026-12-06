use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReservationStatus {
    Held,
    Committed,
    Released,
    Expired,
}

impl ReservationStatus {
    pub fn as_db(&self) -> &'static str {
        match self {
            ReservationStatus::Held => "HELD",
            ReservationStatus::Committed => "COMMITTED",
            ReservationStatus::Released => "RELEASED",
            ReservationStatus::Expired => "EXPIRED",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReservationLineV1 {
    pub offer_id: Uuid,
    pub quantity: i32,
}

/// `commerce.inventory.stock_reserved.v1`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockReservedV1 {
    pub reservation_id: Uuid,
    pub holder_ref: String,
    pub lines: Vec<ReservationLineV1>,
    pub expires_at: DateTime<Utc>,
    pub reserved_at: DateTime<Utc>,
}

/// `commerce.inventory.reservation_released.v1` (reason: cancelled | expired)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReservationReleasedV1 {
    pub reservation_id: Uuid,
    pub holder_ref: String,
    pub reason: String,
    pub lines: Vec<ReservationLineV1>,
    pub released_at: DateTime<Utc>,
}

/// `commerce.inventory.reservation_committed.v1`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReservationCommittedV1 {
    pub reservation_id: Uuid,
    pub holder_ref: String,
    pub lines: Vec<ReservationLineV1>,
    pub committed_at: DateTime<Utc>,
}

/// `commerce.inventory.stock_shortfall_detected.v1`: a seller declared less stock than is already held.
/// Consumed by Trust (seller reliability) and operations (contact buyer/seller before payment capture).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockShortfallDetectedV1 {
    pub offer_id: Uuid,
    pub on_hand: i32,
    pub reserved: i32,
    pub shortfall: i32,
    pub detected_at: DateTime<Utc>,
}

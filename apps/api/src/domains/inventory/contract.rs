//! Published language of the Inventory context.
//!
//! Transactional ports take the caller's `PgConnection`: inside the modular monolith a hold must commit or
//! roll back together with the business fact that needs it (an order, a cancellation, a payment), so no
//! compensation logic, orphaned holds or double holds can exist. The port touches only `inventory.*` tables.
//! Extraction path (ADR-0005): the same operations become a TTL-hold API + saga; callers keep this trait.
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StockLevel {
    pub offer_id: Uuid,
    pub on_hand: i32,
    pub reserved: i32,
    /// `max(on_hand - reserved, 0)`: what a new buyer can actually take.
    pub available: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldLine {
    pub offer_id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DeclaredStock {
    pub previous_on_hand: Option<i32>,
    pub on_hand: i32,
    pub reserved: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldError {
    /// Not enough free stock for one line (the first one found, in offer-id order).
    Insufficient { offer_id: Uuid, available: i32, requested: i32 },
    UnknownOffer(Uuid),
    /// Reservation is not HELD any more (released, expired or already committed elsewhere).
    NotHeld { status: String },
    /// Commit would take more than the seller now declares on hand.
    Shortfall { offer_id: Uuid, on_hand: i32, requested: i32 },
    Store(String),
}

impl From<sqlx::Error> for HoldError {
    fn from(e: sqlx::Error) -> Self {
        tracing::error!(error = %e, "inventory store error");
        HoldError::Store(e.to_string())
    }
}

impl From<HoldError> for AppError {
    fn from(e: HoldError) -> Self {
        match e {
            HoldError::Insufficient { available, requested, .. } => {
                AppError::Unprocessable(format!("موجودی کافی نیست (قابل رزرو: {available}، درخواستی: {requested})"))
            }
            HoldError::UnknownOffer(_) => AppError::Unprocessable("پیشنهاد فروش در انبار ثبت نشده است".into()),
            HoldError::NotHeld { .. } => AppError::Conflict("رزرو موجودی دیگر فعال نیست".into()),
            HoldError::Shortfall { .. } => AppError::Conflict("موجودی اعلام‌شده فروشنده برای تحویل این رزرو کافی نیست".into()),
            HoldError::Store(_) => AppError::Internal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseReason {
    Cancelled,
    Expired,
}

impl ReleaseReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReleaseReason::Cancelled => "cancelled",
            ReleaseReason::Expired => "expired",
        }
    }
}

/// Read side + seller declarations. Used by Catalog.
#[async_trait]
pub trait StockLedger: Send + Sync {
    /// Current levels for the given offers. Offers without a level are absent.
    async fn levels(&self, offer_ids: &[Uuid]) -> Result<Vec<StockLevel>, AppError>;

    /// Records the seller's declared on-hand quantity in the caller's transaction.
    /// Emits `inventory.stock_shortfall_detected` when the new figure is below active holds.
    async fn declare_on_hand(&self, conn: &mut PgConnection, offer_id: Uuid, on_hand: i32, at: DateTime<Utc>) -> Result<DeclaredStock, AppError>;
}

/// Hold lifecycle. Used by Ordering (and Payment when capture lands).
#[async_trait]
pub trait StockReservations: Send + Sync {
    /// Atomically holds every line or none. Rows are locked in offer-id order, so concurrent
    /// multi-line holds can never deadlock and the last unit can never be sold twice.
    async fn hold(&self, conn: &mut PgConnection, holder_ref: &str, lines: &[HoldLine], expires_at: DateTime<Utc>) -> Result<Uuid, HoldError>;

    /// Returns stock to the pool. Idempotent: releasing a non-HELD reservation is a no-op returning `false`.
    async fn release(&self, conn: &mut PgConnection, reservation_id: Uuid, reason: ReleaseReason) -> Result<bool, HoldError>;

    /// Converts the hold into a sale (on_hand and reserved both decrease). Idempotent for COMMITTED.
    async fn commit(&self, conn: &mut PgConnection, reservation_id: Uuid) -> Result<(), HoldError>;

    /// Keeps a HELD reservation alive until at least `until` (never shortens it). Used while the buyer is
    /// at the payment gateway, so stock cannot be released under a payment in flight.
    async fn extend(&self, conn: &mut PgConnection, reservation_id: Uuid, until: DateTime<Utc>) -> Result<(), HoldError>;

    /// Read-only: would `commit` succeed now? Lets Payment decide *before* capturing money whether the
    /// order can still take it (an unverified gateway payment is returned to the buyer by the bank).
    async fn check_committable(&self, conn: &mut PgConnection, reservation_id: Uuid) -> Result<(), HoldError>;
}

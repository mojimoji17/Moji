//! Published language of the Ordering context towards Payment.
//!
//! Payment never touches `ordering.*`: it asks Ordering, through this port, to open a payment window, to say
//! whether an order can still take money, and to settle. Write ports take the caller's `PgConnection` so a
//! settlement commits together with the payment record that justifies it (ADR-0006).
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::domains::identity::model::Principal;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayableOrder {
    pub order_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub total_tomans: i64,
    pub customer_phone: String,
    pub price_lock_expires_at: DateTime<Utc>,
    /// Set once a payment window is open: price and stock are kept until then.
    pub payment_window_ends_at: Option<DateTime<Utc>>,
}

/// Whether the order can take money *right now*. Asked before verifying a gateway payment: an unverified
/// payment is returned to the buyer by the bank, so refusing here costs the buyer nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settleability {
    Payable,
    AlreadyPaid { payment_ref: Option<Uuid> },
    /// Open, but its stock can no longer be delivered (seller shortfall, hold gone).
    Unfulfillable { reason: String },
    /// Cancelled, expired, refunded…
    Closed { status: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettleOutcome {
    /// The order is PAID by this payment (idempotent).
    Paid,
    /// Already paid by a different payment: this one must be refunded.
    PaidByOther,
    /// The order could not take the money; it is now REFUND_PENDING (or was already closed).
    Unfulfillable { reason: String },
}

#[async_trait]
pub trait OrderPayments: Send + Sync {
    /// Read-only pre-check before talking to a gateway: owner only, open, price lock still valid.
    async fn payable(&self, actor: &Principal, order_id: Uuid, now: DateTime<Utc>) -> Result<PayableOrder, AppError>;

    /// Moves the order to PAYMENT_PENDING and keeps price + stock until the window ends (re-checked under
    /// the row lock). The window is bounded: at most `window` past the price-lock expiry, so re-initiating
    /// can never hold stock indefinitely. The hold is extended by `settle_grace` beyond the window so a
    /// late verification can still commit it.
    async fn open_payment_window(
        &self,
        conn: &mut PgConnection,
        actor: &Principal,
        order_id: Uuid,
        window: Duration,
        settle_grace: Duration,
        now: DateTime<Utc>,
    ) -> Result<PayableOrder, AppError>;

    async fn settleability(&self, conn: &mut PgConnection, order_id: Uuid) -> Result<Settleability, AppError>;

    /// Commits the stock and marks the order PAID by `payment_ref`, or records that it cannot take the money.
    async fn settle_paid(&self, conn: &mut PgConnection, order_id: Uuid, payment_ref: Uuid, now: DateTime<Utc>) -> Result<SettleOutcome, AppError>;

    /// System cancellation of an open order that can no longer be delivered; releases its stock.
    async fn cancel_unfulfillable(&self, conn: &mut PgConnection, order_id: Uuid, reason: &str, now: DateTime<Utc>) -> Result<(), AppError>;

    /// No payment is in flight any more: PAYMENT_PENDING returns to PRICE_LOCKED (no-op in any other state).
    /// The buyer may retry while the price lock lasts; otherwise the expiry sweeper closes the order.
    async fn close_payment_window(&self, conn: &mut PgConnection, order_id: Uuid, now: DateTime<Utc>) -> Result<(), AppError>;
}

//! Card payment through a Shaparak redirect gateway, settled exactly once against the order.
//!
//! Invariants (ADR-0006):
//! 1. The callback is a hint. Money exists only when *we* verify server-side, with the amount from our records.
//! 2. We verify only after Ordering confirms the order can still take the money. Gateways run with
//!    auto-verify off, so a payment we decline to verify is returned to the buyer by the bank: refusing costs
//!    the buyer nothing and needs no refund operation.
//! 3. Settlement (order PAID + stock committed + attempt CAPTURED + events) is one transaction; a partial
//!    unique index guarantees at most one captured attempt per order.
//! 4. No HTTP call is made while a database transaction is open.
//! 5. Every non-terminal attempt has a `next_check_at`; the reconciler drives it to a terminal state even if
//!    the buyer never comes back from the bank.
use chrono::{DateTime, Duration, Utc};
use std::sync::Arc;
use uuid::Uuid;

use super::model::*;
use super::repository::{NewAttempt, Outcome, PaymentRepository};
use crate::domains::identity::model::Principal;
use crate::domains::order::contract::{OrderPayments, SettleOutcome, Settleability};
use crate::domains::payment::gateway::{GatewayError, GatewayRequest, PaymentGateway, Receipt, VerifyOutcome};
use crate::error::AppError;
use crate::shared::idempotency::{self, Claim};
use crate::shared::outbox::{self, NewOutboxEvent};

pub const IDEMPOTENCY_SCOPE: &str = "payment.initiate";

#[derive(Debug, Clone)]
pub struct PaymentSettings {
    /// Where the gateway sends the buyer back (the web app's return page).
    pub callback_url: String,
    /// How long price + stock are kept while the buyer is at the gateway.
    pub window: Duration,
    /// Extra time after the window in which a late/uncertain verification may still settle.
    pub settle_grace: Duration,
    pub max_attempts_per_order: i64,
}

impl Default for PaymentSettings {
    fn default() -> Self {
        Self {
            callback_url: "http://localhost:3000/checkout/return".into(),
            window: Duration::minutes(20),
            settle_grace: Duration::minutes(10),
            max_attempts_per_order: 5,
        }
    }
}

pub struct InitiateOutcome {
    pub status: u16,
    pub body: serde_json::Value,
    pub replayed: bool,
}

#[derive(serde::Serialize)]
struct InitiateFingerprint {
    order_id: Uuid,
}

#[derive(Clone)]
pub struct PaymentCheckoutService {
    repo: PaymentRepository,
    orders: Arc<dyn OrderPayments>,
    gateway: Option<Arc<dyn PaymentGateway>>,
    settings: PaymentSettings,
}

/// Retry delay for an uncertain verification: 15 s doubling, capped at 5 min. Pure; unit-tested.
pub fn backoff(check_count: i32) -> Duration {
    let secs = 15i64.saturating_mul(1i64 << check_count.clamp(0, 5));
    Duration::seconds(secs.min(300))
}

fn ev<T: serde::Serialize>(attempt_id: Uuid, name: &'static str, payload: &T) -> Result<NewOutboxEvent, AppError> {
    Ok(NewOutboxEvent::new("payment", attempt_id, name, 1, serde_json::to_value(payload).map_err(|_| AppError::Internal)?))
}

impl PaymentCheckoutService {
    pub fn new(repo: PaymentRepository, orders: Arc<dyn OrderPayments>, gateway: Option<Arc<dyn PaymentGateway>>, settings: PaymentSettings) -> Self {
        Self { repo, orders, gateway, settings }
    }

    fn gateway(&self) -> Result<&Arc<dyn PaymentGateway>, AppError> {
        self.gateway.as_ref().ok_or_else(|| AppError::ServiceUnavailable("درگاه پرداخت پیکربندی نشده است".into()))
    }

    /// Starts a gateway session for the buyer's order, exactly once per Idempotency-Key.
    pub async fn initiate(&self, actor: &Principal, idempotency_key: &str, order_id: Uuid) -> Result<InitiateOutcome, AppError> {
        idempotency::validate_key(idempotency_key)?;
        let scope = format!("{IDEMPOTENCY_SCOPE}:{}", actor.user_id);
        let fingerprint = idempotency::fingerprint(&InitiateFingerprint { order_id });
        if let Some(Claim::Replay { status, body }) = idempotency::find_completed(self.repo.pool(), &scope, idempotency_key, &fingerprint).await? {
            return Ok(InitiateOutcome { status, body, replayed: true });
        }
        let gateway = self.gateway()?.clone();

        // 1. Read-only pre-check, then talk to the gateway with no transaction open.
        let now = Utc::now();
        let order = self.orders.payable(actor, order_id, now).await?;
        let amount_rials = order.total_tomans.checked_mul(10).ok_or_else(|| AppError::Unprocessable("مبلغ سفارش بیش از حد مجاز است".into()))?;
        let short = &order_id.simple().to_string()[..8];
        let description = format!("پرداخت سفارش {short}");
        let session = gateway
            .request(&GatewayRequest {
                order_id,
                amount_rials,
                description: &description,
                callback_url: &self.settings.callback_url,
                mobile: Some(&order.customer_phone),
            })
            .await
            .map_err(|e| match e {
                GatewayError::Rejected { .. } => AppError::ServiceUnavailable("درگاه پرداخت درخواست را نپذیرفت؛ لطفاً کمی بعد دوباره تلاش کنید".into()),
                GatewayError::Unavailable(_) => AppError::ServiceUnavailable("درگاه پرداخت در دسترس نیست؛ لطفاً کمی بعد دوباره تلاش کنید".into()),
            })?;

        // 2. One transaction: idempotency claim, payment window (order + stock), attempt, event, response.
        //    If the order changed meanwhile, this fails and the unused authority simply expires at the gateway.
        let mut tx = self.repo.pool().begin().await?;
        if let Claim::Replay { status, body } = idempotency::claim(&mut tx, &scope, idempotency_key, &fingerprint).await? {
            tx.rollback().await?;
            return Ok(InitiateOutcome { status, body, replayed: true });
        }
        if PaymentRepository::count_for_order(&mut tx, order_id).await? >= self.settings.max_attempts_per_order {
            tx.rollback().await?;
            return Err(AppError::Conflict("تعداد تلاش‌های پرداخت این سفارش به سقف رسیده است".into()));
        }
        let now = Utc::now();
        let opened = self.orders.open_payment_window(&mut tx, actor, order_id, self.settings.window, self.settings.settle_grace, now).await?;
        let window_ends_at = opened.payment_window_ends_at.ok_or(AppError::Internal)?;
        let attempt_id = Uuid::new_v4();
        PaymentRepository::insert(
            &mut tx,
            &NewAttempt {
                id: attempt_id,
                order_id,
                customer_id: opened.customer_id,
                provider: gateway.provider(),
                authority: &session.authority,
                amount_rials,
                redirect_url: &session.redirect_url,
                window_ends_at,
                settle_deadline: window_ends_at + self.settings.settle_grace,
            },
            now,
        )
        .await?;
        let payload = PaymentInitiatedV1 { attempt_id, order_id, provider: gateway.provider().into(), amount_rials, window_ends_at, initiated_at: now };
        outbox::enqueue(&mut tx, &ev(attempt_id, "payment_initiated", &payload)?).await?;
        let body = serde_json::to_value(PaymentInitiated {
            attempt_id,
            order_id,
            provider: gateway.provider().into(),
            redirect_url: session.redirect_url,
            amount_tomans: order.total_tomans,
            window_ends_at,
        })
        .map_err(|_| AppError::Internal)?;
        idempotency::complete(&mut tx, &scope, idempotency_key, 201, &body).await?;
        tx.commit().await?;
        Ok(InitiateOutcome { status: 201, body, replayed: false })
    }

    /// Drives an attempt to its outcome. Called by the buyer's return from the gateway and by the reconciler;
    /// safe to call any number of times, concurrently.
    pub async fn complete(&self, provider: &str, authority: &str) -> Result<PaymentResult, AppError> {
        let authority = authority.trim();
        if authority.is_empty() || authority.len() > 64 || !authority.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(AppError::BadRequest("شناسه تراکنش معتبر نیست".into()));
        }
        let attempt = self.repo.find_by_authority(provider, authority).await?.ok_or_else(|| AppError::NotFound("تراکنش یافت نشد".into()))?;
        if attempt.status().is_terminal() {
            return Ok(PaymentResult::from(&attempt));
        }
        let gateway = self.gateway()?.clone();
        if gateway.provider() != attempt.provider {
            return Err(AppError::ServiceUnavailable("درگاه این تراکنش در دسترس نیست".into()));
        }

        // Invariant 2: decide BEFORE capturing money whether the order can take it.
        let settleability = {
            let mut conn = self.repo.pool().acquire().await?;
            self.orders.settleability(&mut conn, attempt.order_id).await?
        };
        match settleability {
            Settleability::Payable => {}
            Settleability::AlreadyPaid { payment_ref } if payment_ref == Some(attempt.id) => {}
            Settleability::AlreadyPaid { .. } => return self.not_verified(&attempt, "order_already_paid", false).await,
            Settleability::Unfulfillable { reason } => return self.not_verified(&attempt, &reason, true).await,
            Settleability::Closed { status } => return self.not_verified(&attempt, &format!("order_{}", status.to_lowercase()), false).await,
        }

        match gateway.verify(authority, attempt.amount_rials).await {
            VerifyOutcome::Paid(receipt) => self.settle(&attempt, &receipt, gateway.as_ref()).await,
            VerifyOutcome::Rejected { code, message } => {
                tracing::info!(attempt = %attempt.id, code, %message, "payment not completed at gateway");
                if code == -50 {
                    tracing::error!(attempt = %attempt.id, "gateway reports amount mismatch: possible tampering");
                }
                self.close_unpaid(&attempt, AttemptStatus::Failed, &format!("gateway_{code}"), Some(code)).await
            }
            VerifyOutcome::Unavailable(reason) => self.defer(&attempt, &reason).await,
        }
    }

    async fn settle(&self, attempt: &AttemptRow, receipt: &Receipt, gateway: &dyn PaymentGateway) -> Result<PaymentResult, AppError> {
        let mut tx = self.repo.pool().begin().await?;
        let current = PaymentRepository::lock(&mut tx, attempt.id).await?.ok_or(AppError::Internal)?;
        if current.status().is_terminal() {
            tx.rollback().await?;
            return Ok(PaymentResult::from(&current));
        }
        let now = Utc::now();
        let outcome = self.orders.settle_paid(&mut tx, attempt.order_id, attempt.id, now).await?;
        let (status, reason) = match &outcome {
            SettleOutcome::Paid => (AttemptStatus::Captured, "captured".to_string()),
            SettleOutcome::PaidByOther => (AttemptStatus::RefundRequired, "order_paid_by_other_attempt".to_string()),
            SettleOutcome::Unfulfillable { reason } => (AttemptStatus::RefundRequired, reason.clone()),
        };
        PaymentRepository::finish(
            &mut tx,
            attempt.id,
            &Outcome {
                status,
                reason: &reason,
                provider_code: Some(receipt.provider_code),
                ref_id: Some(&receipt.ref_id),
                card_pan_masked: receipt.card_pan_masked.as_deref(),
                fee_rials: receipt.fee_rials,
            },
            now,
        )
        .await?;
        if status == AttemptStatus::Captured {
            let p = PaymentCapturedV1 {
                attempt_id: attempt.id,
                order_id: attempt.order_id,
                provider: attempt.provider.clone(),
                amount_rials: attempt.amount_rials,
                ref_id: receipt.ref_id.clone(),
                card_pan_masked: receipt.card_pan_masked.clone(),
                fee_rials: receipt.fee_rials,
                captured_at: now,
            };
            outbox::enqueue(&mut tx, &ev(attempt.id, "payment_captured", &p)?).await?;
        } else {
            tracing::warn!(attempt = %attempt.id, %reason, "verified payment cannot be honoured: refund required");
            let p = PaymentRefundRequiredV1 {
                attempt_id: attempt.id,
                order_id: attempt.order_id,
                provider: attempt.provider.clone(),
                amount_rials: attempt.amount_rials,
                ref_id: receipt.ref_id.clone(),
                reason: reason.clone(),
                detected_at: now,
            };
            outbox::enqueue(&mut tx, &ev(attempt.id, "payment_refund_required", &p)?).await?;
        }
        tx.commit().await?;

        if status == AttemptStatus::RefundRequired {
            self.try_reverse(attempt, gateway).await;
        }
        let row = PaymentRepository::lock(&mut *self.repo.pool().acquire().await?, attempt.id).await?.ok_or(AppError::Internal)?;
        Ok(PaymentResult::from(&row))
    }

    /// Best effort: a reversal needs the provider's permission (IP allow-list). Failure leaves a recorded
    /// REFUND_REQUIRED for operations; it never undoes the recorded truth that money was captured.
    async fn try_reverse(&self, attempt: &AttemptRow, gateway: &dyn PaymentGateway) {
        let result = gateway.reverse(&attempt.authority).await;
        let now = Utc::now();
        let outcome: Result<(), AppError> = async {
            let mut tx = self.repo.pool().begin().await?;
            match &result {
                Ok(()) => {
                    PaymentRepository::record_reversal(&mut tx, attempt.id, None, now).await?;
                    let p = PaymentReversedV1 {
                        attempt_id: attempt.id,
                        order_id: attempt.order_id,
                        provider: attempt.provider.clone(),
                        amount_rials: attempt.amount_rials,
                        reversed_at: now,
                    };
                    outbox::enqueue(&mut tx, &ev(attempt.id, "payment_reversed", &p)?).await?;
                }
                Err(e) => PaymentRepository::record_reversal(&mut tx, attempt.id, Some(&e.to_string()), now).await?,
            }
            tx.commit().await?;
            Ok(())
        }
        .await;
        if let Err(e) = outcome {
            tracing::error!(attempt = %attempt.id, error = %e, "could not record reversal outcome");
        }
    }

    /// Declines to verify: the order cannot take this money, so it is never captured.
    async fn not_verified(&self, attempt: &AttemptRow, reason: &str, cancel_order: bool) -> Result<PaymentResult, AppError> {
        let mut tx = self.repo.pool().begin().await?;
        let current = PaymentRepository::lock(&mut tx, attempt.id).await?.ok_or(AppError::Internal)?;
        if current.status().is_terminal() {
            tx.rollback().await?;
            return Ok(PaymentResult::from(&current));
        }
        let now = Utc::now();
        if cancel_order {
            self.orders.cancel_unfulfillable(&mut tx, attempt.order_id, reason, now).await?;
        }
        self.finish_unpaid(&mut tx, attempt, AttemptStatus::NotVerified, reason, None, now).await?;
        tx.commit().await?;
        Ok(self.result(attempt.id).await?)
    }

    async fn close_unpaid(&self, attempt: &AttemptRow, status: AttemptStatus, reason: &str, code: Option<i32>) -> Result<PaymentResult, AppError> {
        let mut tx = self.repo.pool().begin().await?;
        let current = PaymentRepository::lock(&mut tx, attempt.id).await?.ok_or(AppError::Internal)?;
        if current.status().is_terminal() {
            tx.rollback().await?;
            return Ok(PaymentResult::from(&current));
        }
        self.finish_unpaid(&mut tx, attempt, status, reason, code, Utc::now()).await?;
        tx.commit().await?;
        Ok(self.result(attempt.id).await?)
    }

    async fn finish_unpaid(
        &self,
        conn: &mut sqlx::PgConnection,
        attempt: &AttemptRow,
        status: AttemptStatus,
        reason: &str,
        code: Option<i32>,
        now: DateTime<Utc>,
    ) -> Result<(), AppError> {
        PaymentRepository::finish(conn, attempt.id, &Outcome { status, reason, provider_code: code, ref_id: None, card_pan_masked: None, fee_rials: None }, now).await?;
        if !PaymentRepository::other_active(conn, attempt.order_id, attempt.id).await? {
            self.orders.close_payment_window(conn, attempt.order_id, now).await?;
        }
        let p = PaymentFailedV1 {
            attempt_id: attempt.id,
            order_id: attempt.order_id,
            provider: attempt.provider.clone(),
            status,
            reason: reason.to_string(),
            provider_code: code,
            failed_at: now,
        };
        outbox::enqueue(conn, &ev(attempt.id, "payment_failed", &p)?).await?;
        Ok(())
    }

    /// No definitive answer: retry with backoff until the settlement deadline, then give up without
    /// capturing (the bank returns an unverified payment).
    async fn defer(&self, attempt: &AttemptRow, reason: &str) -> Result<PaymentResult, AppError> {
        tracing::warn!(attempt = %attempt.id, %reason, "payment verification deferred");
        let mut tx = self.repo.pool().begin().await?;
        let current = PaymentRepository::lock(&mut tx, attempt.id).await?.ok_or(AppError::Internal)?;
        if current.status().is_terminal() {
            tx.rollback().await?;
            return Ok(PaymentResult::from(&current));
        }
        let now = Utc::now();
        if now >= current.settle_deadline {
            self.finish_unpaid(&mut tx, attempt, AttemptStatus::Expired, "verification_deadline_passed", None, now).await?;
        } else {
            let next = (now + backoff(current.check_count)).min(current.settle_deadline);
            PaymentRepository::defer(&mut tx, attempt.id, "gateway_unavailable", next, now).await?;
        }
        tx.commit().await?;
        Ok(self.result(attempt.id).await?)
    }

    async fn result(&self, id: Uuid) -> Result<PaymentResult, AppError> {
        let mut conn = self.repo.pool().acquire().await?;
        let row = PaymentRepository::lock(&mut conn, id).await?.ok_or(AppError::Internal)?;
        Ok(PaymentResult::from(&row))
    }

    /// Reconciler: drives due attempts (window over without a callback, or verification deferred).
    /// Returns how many were processed.
    pub async fn reconcile_due(&self, max: usize) -> Result<usize, AppError> {
        let mut done = 0;
        while done < max {
            let now = Utc::now();
            let Some((provider, authority)) = self.repo.lease_due(now, now + Duration::seconds(60)).await? else {
                break;
            };
            if let Err(e) = self.complete(&provider, &authority).await {
                tracing::warn!(%authority, error = %e, "payment reconciliation step failed; lease will retry");
            }
            done += 1;
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::backoff;
    use chrono::Duration;

    #[test]
    fn backoff_doubles_and_caps() {
        assert_eq!(backoff(0), Duration::seconds(15));
        assert_eq!(backoff(1), Duration::seconds(30));
        assert_eq!(backoff(3), Duration::seconds(120));
        assert_eq!(backoff(9), Duration::seconds(300));
    }
}

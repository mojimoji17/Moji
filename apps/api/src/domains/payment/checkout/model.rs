use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AttemptStatus {
    Pending,
    Verifying,
    Captured,
    RefundRequired,
    NotVerified,
    Failed,
    Expired,
}

impl AttemptStatus {
    pub fn as_db(&self) -> &'static str {
        match self {
            AttemptStatus::Pending => "PENDING",
            AttemptStatus::Verifying => "VERIFYING",
            AttemptStatus::Captured => "CAPTURED",
            AttemptStatus::RefundRequired => "REFUND_REQUIRED",
            AttemptStatus::NotVerified => "NOT_VERIFIED",
            AttemptStatus::Failed => "FAILED",
            AttemptStatus::Expired => "EXPIRED",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        Some(match s {
            "PENDING" => AttemptStatus::Pending,
            "VERIFYING" => AttemptStatus::Verifying,
            "CAPTURED" => AttemptStatus::Captured,
            "REFUND_REQUIRED" => AttemptStatus::RefundRequired,
            "NOT_VERIFIED" => AttemptStatus::NotVerified,
            "FAILED" => AttemptStatus::Failed,
            "EXPIRED" => AttemptStatus::Expired,
            _ => return None,
        })
    }

    pub fn is_terminal(&self) -> bool {
        !matches!(self, AttemptStatus::Pending | AttemptStatus::Verifying)
    }

    /// Buyer-facing explanation (Persian), used by the return page.
    pub fn buyer_message(&self) -> &'static str {
        match self {
            AttemptStatus::Pending => "در انتظار تکمیل پرداخت در درگاه بانک.",
            AttemptStatus::Verifying => "پرداخت در حال تأیید با بانک است. نتیجه تا چند دقیقه دیگر مشخص می‌شود؛ لازم نیست دوباره پرداخت کنید.",
            AttemptStatus::Captured => "پرداخت با موفقیت انجام شد و سفارش شما ثبت قطعی شد.",
            AttemptStatus::RefundRequired => "پرداخت انجام شد اما سفارش دیگر قابل تحویل نیست؛ مبلغ به حساب شما بازگردانده می‌شود.",
            AttemptStatus::NotVerified => "این پرداخت تأیید نشد، چون سفارش دیگر قابل پرداخت نبود. اگر مبلغی از حساب شما کسر شده باشد، بانک آن را خودکار به حساب‌تان برمی‌گرداند.",
            AttemptStatus::Failed => "پرداخت انجام نشد یا لغو شد. تا پایان مهلت قفل قیمت می‌توانید دوباره پرداخت کنید.",
            AttemptStatus::Expired => "نتیجه پرداخت به‌موقع از بانک دریافت نشد و پرداخت تأیید نشد. اگر مبلغی کسر شده باشد، بانک آن را خودکار به حساب‌تان برمی‌گرداند.",
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AttemptRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub provider: String,
    pub authority: String,
    pub amount_rials: i64,
    pub status: String,
    pub redirect_url: String,
    pub ref_id: Option<String>,
    pub card_pan_masked: Option<String>,
    pub window_ends_at: DateTime<Utc>,
    pub settle_deadline: DateTime<Utc>,
    pub check_count: i32,
}

impl AttemptRow {
    pub fn status(&self) -> AttemptStatus {
        AttemptStatus::from_db(&self.status).unwrap_or(AttemptStatus::Verifying)
    }
}

/// Response of `POST /api/v1/orders/{id}/payments`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentInitiated {
    pub attempt_id: Uuid,
    pub order_id: Uuid,
    pub provider: String,
    pub redirect_url: String,
    pub amount_tomans: i64,
    pub window_ends_at: DateTime<Utc>,
}

/// Body of `POST /api/v1/payments/{provider}/return`. The gateway's own query parameters, forwarded as-is.
/// `status` is only a hint: the outcome always comes from server-side verification.
#[derive(Debug, Clone, Deserialize)]
pub struct GatewayReturn {
    pub authority: String,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PaymentResult {
    pub attempt_id: Uuid,
    pub order_id: Uuid,
    pub status: AttemptStatus,
    pub amount_tomans: i64,
    pub ref_id: Option<String>,
    pub card_pan_masked: Option<String>,
    pub message: String,
}

impl From<&AttemptRow> for PaymentResult {
    fn from(a: &AttemptRow) -> Self {
        let status = a.status();
        PaymentResult {
            attempt_id: a.id,
            order_id: a.order_id,
            status,
            amount_tomans: a.amount_rials / 10,
            ref_id: if matches!(status, AttemptStatus::Captured | AttemptStatus::RefundRequired) { a.ref_id.clone() } else { None },
            card_pan_masked: a.card_pan_masked.clone(),
            message: status.buyer_message().to_string(),
        }
    }
}

// ---- Events (aggregate `payment`) ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentInitiatedV1 {
    pub attempt_id: Uuid,
    pub order_id: Uuid,
    pub provider: String,
    pub amount_rials: i64,
    pub window_ends_at: DateTime<Utc>,
    pub initiated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentCapturedV1 {
    pub attempt_id: Uuid,
    pub order_id: Uuid,
    pub provider: String,
    pub amount_rials: i64,
    pub ref_id: String,
    pub card_pan_masked: Option<String>,
    pub fee_rials: Option<i64>,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentFailedV1 {
    pub attempt_id: Uuid,
    pub order_id: Uuid,
    pub provider: String,
    /// FAILED (gateway: not paid), NOT_VERIFIED (deliberately not captured), EXPIRED (no answer in time).
    pub status: AttemptStatus,
    pub reason: String,
    pub provider_code: Option<i32>,
    pub failed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRefundRequiredV1 {
    pub attempt_id: Uuid,
    pub order_id: Uuid,
    pub provider: String,
    pub amount_rials: i64,
    pub ref_id: String,
    pub reason: String,
    pub detected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentReversedV1 {
    pub attempt_id: Uuid,
    pub order_id: Uuid,
    pub provider: String,
    pub amount_rials: i64,
    pub reversed_at: DateTime<Utc>,
}

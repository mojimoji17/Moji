//! Gateway port: what Payment needs from any Iranian (Shaparak) redirect gateway.
//!
//! Every such gateway has the same shape: request a session (authority/token) server-side, redirect the buyer,
//! receive a callback that is only a *hint*, then **verify server-side** with the amount from our own records.
//! Verify is the capture step: an unverified payment is returned to the buyer by the bank. Adapters translate
//! provider codes into three outcomes so the service never interprets provider-specific numbers.
pub mod zarinpal;

use async_trait::async_trait;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct GatewayRequest<'a> {
    pub order_id: Uuid,
    pub amount_rials: i64,
    pub description: &'a str,
    pub callback_url: &'a str,
    pub mobile: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewaySession {
    pub authority: String,
    pub redirect_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// Bank/Shaparak reference shown to the buyer and used for disputes.
    pub ref_id: String,
    pub card_pan_masked: Option<String>,
    pub fee_rials: Option<i64>,
    /// Provider success code (ZarinPal: 100 verified now, 101 verified before).
    pub provider_code: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyOutcome {
    /// Money is captured.
    Paid(Receipt),
    /// Definitive: not paid, cancelled, invalid or tampered session. Nothing will be captured.
    Rejected { code: i32, message: String },
    /// No definitive answer (network, timeout, provider outage, merchant misconfiguration). Retry later.
    Unavailable(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GatewayError {
    #[error("gateway rejected the request ({code}): {message}")]
    Rejected { code: i32, message: String },
    #[error("gateway unavailable: {0}")]
    Unavailable(String),
}

#[async_trait]
pub trait PaymentGateway: Send + Sync {
    fn provider(&self) -> &'static str;
    async fn request(&self, req: &GatewayRequest<'_>) -> Result<GatewaySession, GatewayError>;
    /// Idempotent at the provider: verifying an already-verified session returns `Paid` again.
    async fn verify(&self, authority: &str, amount_rials: i64) -> VerifyOutcome;
    /// Best-effort reversal of a verified payment we cannot honour.
    async fn reverse(&self, authority: &str) -> Result<(), GatewayError>;
}

/// Keeps the first 6 and last 4 digits (BIN + last four, PCI-style); everything else becomes `*`.
pub fn mask_pan(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    let n = chars.len();
    chars
        .iter()
        .enumerate()
        .map(|(i, c)| if n > 10 && (i < 6 || i >= n - 4) { *c } else { '*' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::mask_pan;

    #[test]
    fn pans_are_always_masked() {
        assert_eq!(mask_pan("6037991234565995"), "603799******5995");
        assert_eq!(mask_pan("502229******5995"), "502229******5995");
        assert_eq!(mask_pan("6037-9912-3456-5995"), "603799******5995");
        assert_eq!(mask_pan("1234"), "****");
    }
}

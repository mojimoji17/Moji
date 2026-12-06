//! ZarinPal adapter, REST v4 (`/pg/v4/payment/{request,verify,reverse}.json`, StartPay redirect).
//!
//! Amounts are always sent in Rials with `currency: "IRR"` so request and verify can never disagree on units.
//! Response envelopes are `{"data": {...}, "errors": [...]}` where the unused side is `[]`, so parsing is
//! deliberately tolerant and classification is by `code` only.
use async_trait::async_trait;
use serde_json::{json, Value};
use std::time::Duration;

use super::{mask_pan, GatewayError, GatewayRequest, GatewaySession, PaymentGateway, Receipt, VerifyOutcome};

pub const PROVIDER: &str = "zarinpal";
pub const LIVE_API: &str = "https://payment.zarinpal.com";
pub const SANDBOX_API: &str = "https://sandbox.zarinpal.com";

#[derive(Clone)]
pub struct ZarinpalConfig {
    pub merchant_id: String,
    /// API host, e.g. `https://payment.zarinpal.com` (tests point it at a local fake).
    pub api_base: String,
    /// Host of the StartPay page; defaults to `api_base`.
    pub startpay_base: Option<String>,
}

impl std::fmt::Debug for ZarinpalConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ZarinpalConfig").field("merchant_id", &"<redacted>").field("api_base", &self.api_base).finish()
    }
}

pub struct ZarinpalGateway {
    cfg: ZarinpalConfig,
    http: reqwest::Client,
}

/// Response code families. Public so they are unit-tested without HTTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeClass {
    Success,
    /// Buyer/session level: definitive (-50 amount mismatch, -51 not paid, -53/-54/-55 invalid/tampered).
    Definitive,
    /// Merchant/terminal level or unknown: not the buyer's fault and not definitive about the money.
    Retryable,
}

pub fn classify(code: i64) -> CodeClass {
    match code {
        100 | 101 => CodeClass::Success,
        -55..=-50 => CodeClass::Definitive,
        _ => CodeClass::Retryable,
    }
}

fn code_of(v: &Value) -> Option<i64> {
    let c = v.get("code")?;
    c.as_i64().or_else(|| c.as_str().and_then(|s| s.trim().parse().ok()))
}

/// Extracts `(code, message, data)` from a v4 envelope; errors win over data.
pub fn envelope(body: &Value) -> Option<(i64, String, Value)> {
    if let Some(err) = body.get("errors").filter(|e| e.is_object()) {
        if let Some(code) = code_of(err) {
            let msg = err.get("message").and_then(Value::as_str).unwrap_or_default().to_string();
            return Some((code, msg, Value::Null));
        }
    }
    let data = body.get("data").filter(|d| d.is_object())?;
    let code = code_of(data)?;
    let msg = data.get("message").and_then(Value::as_str).unwrap_or_default().to_string();
    Some((code, msg, data.clone()))
}

/// Pure classification of a verify response. Unit-tested against documented shapes.
pub fn interpret_verify(http_status: u16, body: Option<&Value>, authority: &str) -> VerifyOutcome {
    let Some((code, message, data)) = body.and_then(envelope) else {
        return VerifyOutcome::Unavailable(format!("unreadable verify response (HTTP {http_status})"));
    };
    match classify(code) {
        CodeClass::Success => {
            let ref_id = data
                .get("ref_id")
                .and_then(|r| r.as_i64().map(|n| n.to_string()).or_else(|| r.as_str().map(String::from)))
                .filter(|r| !r.is_empty())
                // 101 responses may omit ref_id; the authority then identifies the capture.
                .unwrap_or_else(|| authority.to_string());
            VerifyOutcome::Paid(Receipt {
                ref_id,
                card_pan_masked: data.get("card_pan").and_then(Value::as_str).filter(|p| !p.is_empty()).map(mask_pan),
                fee_rials: data.get("fee").and_then(Value::as_i64),
                provider_code: code as i32,
            })
        }
        CodeClass::Definitive => VerifyOutcome::Rejected { code: code as i32, message },
        CodeClass::Retryable => VerifyOutcome::Unavailable(format!("provider code {code}: {message}")),
    }
}

impl ZarinpalGateway {
    pub fn new(cfg: ZarinpalConfig) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(10))
            .user_agent("commerce-os-iran/1")
            .build()?;
        Ok(Self { cfg, http })
    }

    async fn post(&self, path: &str, body: Value) -> Result<(u16, Option<Value>), GatewayError> {
        let url = format!("{}{}", self.cfg.api_base.trim_end_matches('/'), path);
        let res = self
            .http
            .post(url)
            .header("accept", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| GatewayError::Unavailable(if e.is_timeout() { "timeout".into() } else { "connection failed".into() }))?;
        let status = res.status().as_u16();
        let parsed = res.json::<Value>().await.ok();
        Ok((status, parsed))
    }
}

#[async_trait]
impl PaymentGateway for ZarinpalGateway {
    fn provider(&self) -> &'static str {
        PROVIDER
    }

    async fn request(&self, req: &GatewayRequest<'_>) -> Result<GatewaySession, GatewayError> {
        // auto_verify=false overrides the panel setting per request: capture happens only when WE verify,
        // after confirming the order can still take the money. Unverified payments are returned to the
        // buyer by ZarinPal/the bank (docs: paymentGateway/moreFeatures/session-validation).
        let mut metadata = json!({ "order_id": req.order_id.to_string(), "auto_verify": false });
        if let Some(m) = req.mobile {
            metadata["mobile"] = json!(m);
        }
        let body = json!({
            "merchant_id": self.cfg.merchant_id,
            "amount": req.amount_rials,
            "currency": "IRR",
            "description": req.description,
            "callback_url": req.callback_url,
            "metadata": metadata,
        });
        let (status, parsed) = self.post("/pg/v4/payment/request.json", body).await?;
        let Some((code, message, data)) = parsed.as_ref().and_then(envelope) else {
            return Err(GatewayError::Unavailable(format!("unreadable request response (HTTP {status})")));
        };
        if code != 100 {
            tracing::warn!(code, %message, "zarinpal refused payment request");
            return Err(GatewayError::Rejected { code: code as i32, message });
        }
        let authority = data
            .get("authority")
            .and_then(Value::as_str)
            .filter(|a| !a.is_empty() && a.len() <= 64 && a.chars().all(|c| c.is_ascii_alphanumeric()))
            .ok_or_else(|| GatewayError::Unavailable("missing or malformed authority".into()))?
            .to_string();
        let start = self.cfg.startpay_base.as_deref().unwrap_or(&self.cfg.api_base).trim_end_matches('/');
        Ok(GatewaySession { redirect_url: format!("{start}/pg/StartPay/{authority}"), authority })
    }

    async fn verify(&self, authority: &str, amount_rials: i64) -> VerifyOutcome {
        let body = json!({ "merchant_id": self.cfg.merchant_id, "amount": amount_rials, "authority": authority });
        match self.post("/pg/v4/payment/verify.json", body).await {
            Ok((status, parsed)) => interpret_verify(status, parsed.as_ref(), authority),
            Err(e) => VerifyOutcome::Unavailable(e.to_string()),
        }
    }

    async fn reverse(&self, authority: &str) -> Result<(), GatewayError> {
        let body = json!({ "merchant_id": self.cfg.merchant_id, "authority": authority });
        let (status, parsed) = self.post("/pg/v4/payment/reverse.json", body).await?;
        match parsed.as_ref().and_then(envelope) {
            Some((100, _, _)) => Ok(()),
            Some((code, message, _)) => Err(GatewayError::Rejected { code: code as i32, message }),
            None => Err(GatewayError::Unavailable(format!("unreadable reverse response (HTTP {status})"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_now_and_before_are_both_paid() {
        let ok = json!({"data": {"code": 100, "message": "Verified", "card_hash": "x", "card_pan": "502229******5995",
                                 "ref_id": 201, "fee_type": "Merchant", "fee": 0}, "errors": []});
        assert_eq!(
            interpret_verify(200, Some(&ok), "A1"),
            VerifyOutcome::Paid(Receipt { ref_id: "201".into(), card_pan_masked: Some("502229******5995".into()), fee_rials: Some(0), provider_code: 100 })
        );
        let again = json!({"data": {"code": 101, "message": "Verified"}, "errors": []});
        assert!(matches!(interpret_verify(200, Some(&again), "A1"), VerifyOutcome::Paid(r) if r.ref_id == "A1" && r.provider_code == 101));
    }

    #[test]
    fn session_errors_are_definitive_merchant_errors_are_retryable() {
        let unpaid = json!({"data": [], "errors": {"code": -51, "message": "Session is not valid", "validations": []}});
        assert!(matches!(interpret_verify(200, Some(&unpaid), "A"), VerifyOutcome::Rejected { code: -51, .. }));
        let amount = json!({"data": [], "errors": {"code": "-50", "message": "Amount mismatch"}});
        assert!(matches!(interpret_verify(400, Some(&amount), "A"), VerifyOutcome::Rejected { code: -50, .. }));
        let throttled = json!({"data": [], "errors": {"code": -12, "message": "Too many attempts"}});
        assert!(matches!(interpret_verify(429, Some(&throttled), "A"), VerifyOutcome::Unavailable(_)));
        assert!(matches!(interpret_verify(502, None, "A"), VerifyOutcome::Unavailable(_)));
    }

    #[test]
    fn code_classes() {
        assert_eq!(classify(100), CodeClass::Success);
        assert_eq!(classify(-54), CodeClass::Definitive);
        assert_eq!(classify(-10), CodeClass::Retryable);
        assert_eq!(classify(-999), CodeClass::Retryable);
    }
}

//! One-time codes and the SMS port. Codes are uniformly random, never stored in clear,
//! bound to their challenge id (a code cannot be replayed against another challenge) and compared in constant time.
use async_trait::async_trait;
use hmac::{Hmac, Mac};
use rand::Rng;
use sha2::Sha256;
use subtle::ConstantTimeEq;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub const OTP_DIGITS: usize = 6;

pub fn generate_code() -> String {
    let n: u32 = rand::rngs::OsRng.gen_range(0..1_000_000);
    format!("{n:06}")
}

pub fn hash_code(pepper: &[u8], challenge_id: Uuid, code: &str) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(pepper).expect("HMAC accepts any key length");
    mac.update(challenge_id.as_bytes());
    mac.update(code.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

pub fn verify_code(pepper: &[u8], challenge_id: Uuid, code: &str, stored_hash: &[u8]) -> bool {
    let candidate = hash_code(pepper, challenge_id, code);
    candidate.ct_eq(stored_hash).into()
}

/// Accepts Persian/Arabic-Indic digits and surrounding whitespace; returns exactly OTP_DIGITS ASCII digits.
pub fn normalize_code(raw: &str) -> Option<String> {
    let ascii = crate::shared::text::normalize_digits(raw.trim());
    (ascii.len() == OTP_DIGITS && ascii.chars().all(|c| c.is_ascii_digit())).then_some(ascii)
}

/// Outbound SMS port. Production adapters (e.g. Kavenegar / SMS.ir verify-lookup APIs) implement this.
#[async_trait]
pub trait SmsSender: Send + Sync {
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), String>;
}

/// Development-only adapter: writes the code to the log. Refused by configuration when APP_ENV=production.
pub struct LogSmsSender;

#[async_trait]
impl SmsSender for LogSmsSender {
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), String> {
        tracing::warn!(%phone, %code, "DEV SMS adapter: OTP not sent over SMS");
        Ok(())
    }
}

/// Test adapter that records the last code per phone.
#[derive(Default)]
pub struct RecordingSmsSender {
    pub sent: std::sync::Mutex<Vec<(String, String)>>,
}

impl RecordingSmsSender {
    pub fn last_code_for(&self, phone: &str) -> Option<String> {
        self.sent.lock().unwrap().iter().rev().find(|(p, _)| p == phone).map(|(_, c)| c.clone())
    }
}

#[async_trait]
impl SmsSender for RecordingSmsSender {
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), String> {
        self.sent.lock().unwrap().push((phone.to_string(), code.to_string()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_six_digits_and_bound_to_challenge() {
        let pepper = b"0123456789abcdef0123456789abcdef";
        let code = generate_code();
        assert_eq!(code.len(), 6);
        let (c1, c2) = (Uuid::new_v4(), Uuid::new_v4());
        let h = hash_code(pepper, c1, &code);
        assert!(verify_code(pepper, c1, &code, &h));
        assert!(!verify_code(pepper, c2, &code, &h), "same code, other challenge");
        assert!(!verify_code(b"another-pepper-another-pepper-xx", c1, &code, &h));
    }

    #[test]
    fn normalizes_persian_digits() {
        assert_eq!(normalize_code(" ۱۲۳۴۵۶ ").as_deref(), Some("123456"));
        assert!(normalize_code("12345").is_none());
        assert!(normalize_code("12a456").is_none());
    }
}

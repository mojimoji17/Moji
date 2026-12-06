use std::time::Duration;

/// Runtime configuration, read from environment variables (12-factor).
/// DATABASE_URL and NATS_URL are mandatory: the platform never silently falls back to in-memory storage.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub database_max_connections: u32,
    pub nats_url: String,
    pub events_stream: String,
    pub outbox_poll_interval: Duration,
    pub outbox_batch_size: i64,
    pub outbox_max_attempts: i32,
    pub price_lock_minutes: i64,
    pub expiry_sweep_interval: Duration,
    pub reservation_backstop_grace_secs: i64,
    pub app_env: AppEnv,
    pub cors_allowed_origins: Vec<String>,
    pub identity: IdentityConfig,
    pub payments: PaymentsConfig,
}

/// Card payments. `PAYMENT_PROVIDER=zarinpal` (default) or `disabled`. The merchant id is a secret.
#[derive(Clone)]
pub struct PaymentsConfig {
    pub provider: String,
    pub zarinpal_merchant_id: Option<String>,
    pub zarinpal_api_base: String,
    pub zarinpal_startpay_base: Option<String>,
    pub callback_url: String,
    pub window_minutes: i64,
    pub settle_grace_minutes: i64,
    pub max_attempts_per_order: i64,
    pub reconcile_interval: Duration,
}

impl std::fmt::Debug for PaymentsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaymentsConfig")
            .field("provider", &self.provider)
            .field("zarinpal_merchant_id", &self.zarinpal_merchant_id.as_ref().map(|_| "<redacted>"))
            .field("zarinpal_api_base", &self.zarinpal_api_base)
            .field("callback_url", &self.callback_url)
            .finish_non_exhaustive()
    }
}

impl PaymentsConfig {
    pub fn from_env(env: AppEnv) -> Result<Self, ConfigError> {
        let prod = env == AppEnv::Production;
        let provider = std::env::var("PAYMENT_PROVIDER").unwrap_or_else(|_| "zarinpal".into());
        if !matches!(provider.as_str(), "zarinpal" | "disabled") {
            return Err(ConfigError::Invalid("PAYMENT_PROVIDER", provider));
        }
        let sandbox: bool = parsed("ZARINPAL_SANDBOX", !prod)?;
        if prod && sandbox && provider == "zarinpal" {
            return Err(ConfigError::Invalid("ZARINPAL_SANDBOX", "sandbox is not allowed in production".into()));
        }
        let merchant = secret("ZARINPAL_MERCHANT_ID", "ZARINPAL_MERCHANT_ID_FILE")?;
        let merchant = match merchant {
            Some(m) if m.len() == 36 => Some(m),
            Some(_) => return Err(ConfigError::Invalid("ZARINPAL_MERCHANT_ID", "must be the 36-character merchant code".into())),
            // The sandbox accepts any well-formed merchant code.
            None if sandbox => Some("00000000-0000-0000-0000-000000000000".into()),
            None if prod && provider == "zarinpal" => return Err(ConfigError::Missing("ZARINPAL_MERCHANT_ID (or ZARINPAL_MERCHANT_ID_FILE)")),
            None => None,
        };
        let default_base = if sandbox { crate::domains::payment::gateway::zarinpal::SANDBOX_API } else { crate::domains::payment::gateway::zarinpal::LIVE_API };
        let callback_url = std::env::var("PAYMENT_CALLBACK_URL").unwrap_or_else(|_| "http://localhost:3000/checkout/return".into());
        if prod && !callback_url.starts_with("https://") {
            return Err(ConfigError::Invalid("PAYMENT_CALLBACK_URL", "must be https in production".into()));
        }
        let window_minutes: i64 = parsed("PAYMENT_WINDOW_MINUTES", 20)?;
        if !(5..=60).contains(&window_minutes) {
            return Err(ConfigError::Invalid("PAYMENT_WINDOW_MINUTES", "must be between 5 and 60".into()));
        }
        Ok(Self {
            provider,
            zarinpal_merchant_id: merchant,
            zarinpal_api_base: optional("ZARINPAL_API_BASE").unwrap_or_else(|| default_base.into()),
            zarinpal_startpay_base: optional("ZARINPAL_STARTPAY_BASE"),
            callback_url,
            window_minutes,
            settle_grace_minutes: parsed("PAYMENT_SETTLE_GRACE_MINUTES", 10)?,
            max_attempts_per_order: parsed("PAYMENT_MAX_ATTEMPTS_PER_ORDER", 5)?,
            reconcile_interval: Duration::from_secs(parsed("PAYMENT_RECONCILE_INTERVAL_SECONDS", 15u64)?.max(1)),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

/// Identity configuration. Secrets (signing key, OTP pepper) come from the secret manager via env/files;
/// in development they may be omitted and are then generated per process (with a loud warning).
#[derive(Clone)]
pub struct IdentityConfig {
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub jwt_key_id: String,
    pub jwt_signing_key_pem: Option<String>,
    pub jwt_previous_public_keys: Vec<(String, String)>,
    pub access_token_ttl_secs: i64,
    pub refresh_token_ttl_days: i64,
    pub refresh_reuse_grace_secs: i64,
    pub otp_pepper: Option<Vec<u8>>,
    pub otp_ttl_secs: i64,
    pub otp_max_attempts: i32,
    pub otp_resend_cooldown_secs: i64,
    pub otp_hourly_limit: i64,
    pub sms_provider: String,
    pub webauthn_rp_id: String,
    pub webauthn_rp_origin: String,
    pub webauthn_rp_name: String,
    pub bootstrap_admin_phone: Option<String>,
}

impl std::fmt::Debug for IdentityConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IdentityConfig")
            .field("jwt_issuer", &self.jwt_issuer)
            .field("jwt_audience", &self.jwt_audience)
            .field("jwt_key_id", &self.jwt_key_id)
            .field("jwt_signing_key_pem", &self.jwt_signing_key_pem.as_ref().map(|_| "<redacted>"))
            .field("otp_pepper", &self.otp_pepper.as_ref().map(|_| "<redacted>"))
            .field("webauthn_rp_id", &self.webauthn_rp_id)
            .field("webauthn_rp_origin", &self.webauthn_rp_origin)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("environment variable {0} is required")]
    Missing(&'static str),
    #[error("environment variable {0} is invalid: {1}")]
    Invalid(&'static str, String),
}

fn required(name: &'static str) -> Result<String, ConfigError> {
    std::env::var(name).map_err(|_| ConfigError::Missing(name))
}

fn parsed<T: std::str::FromStr>(name: &'static str, default: T) -> Result<T, ConfigError> {
    match std::env::var(name) {
        Ok(v) => v.parse::<T>().map_err(|_| ConfigError::Invalid(name, v)),
        Err(_) => Ok(default),
    }
}

fn optional(name: &'static str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Reads `NAME` or, if unset, the file at `NAME_FILE` (Kubernetes/secret-manager mounted secrets).
fn secret(name: &'static str, file_var: &'static str) -> Result<Option<String>, ConfigError> {
    if let Some(v) = optional(name) {
        return Ok(Some(v));
    }
    match optional(file_var) {
        Some(path) => std::fs::read_to_string(&path).map(|s| Some(s.trim().to_string())).map_err(|e| ConfigError::Invalid(file_var, e.to_string())),
        None => Ok(None),
    }
}

fn csv(name: &'static str, default: &str) -> Vec<String> {
    std::env::var(name)
        .unwrap_or_else(|_| default.to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

impl IdentityConfig {
    pub fn from_env(env: AppEnv) -> Result<Self, ConfigError> {
        let prod = env == AppEnv::Production;
        let signing = secret("JWT_SIGNING_KEY_PEM", "JWT_SIGNING_KEY_FILE")?;
        if prod && signing.is_none() {
            return Err(ConfigError::Missing("JWT_SIGNING_KEY_PEM (or JWT_SIGNING_KEY_FILE)"));
        }
        let pepper = secret("OTP_PEPPER", "OTP_PEPPER_FILE")?.map(String::into_bytes);
        match &pepper {
            None if prod => return Err(ConfigError::Missing("OTP_PEPPER (or OTP_PEPPER_FILE)")),
            Some(p) if p.len() < 32 => return Err(ConfigError::Invalid("OTP_PEPPER", "must be at least 32 bytes".into())),
            _ => {}
        }
        let mut previous = Vec::new();
        for entry in csv("JWT_PREVIOUS_PUBLIC_KEYS", "") {
            let (kid, x) = entry.split_once(':').ok_or_else(|| ConfigError::Invalid("JWT_PREVIOUS_PUBLIC_KEYS", entry.clone()))?;
            previous.push((kid.to_string(), x.to_string()));
        }
        let access_ttl: i64 = parsed("ACCESS_TOKEN_TTL_SECONDS", 600)?;
        if !(60..=3600).contains(&access_ttl) {
            return Err(ConfigError::Invalid("ACCESS_TOKEN_TTL_SECONDS", "must be between 60 and 3600".into()));
        }
        let sms_provider = std::env::var("SMS_PROVIDER").unwrap_or_else(|_| "log".into());
        if prod && sms_provider == "log" {
            return Err(ConfigError::Invalid("SMS_PROVIDER", "the 'log' adapter is development-only".into()));
        }
        let rp_origin = std::env::var("WEBAUTHN_RP_ORIGIN").unwrap_or_else(|_| "http://localhost:3000".into());
        if prod && !rp_origin.starts_with("https://") {
            return Err(ConfigError::Invalid("WEBAUTHN_RP_ORIGIN", "must be https in production".into()));
        }
        let bootstrap_admin_phone = match optional("BOOTSTRAP_ADMIN_PHONE") {
            Some(p) => Some(
                crate::shared::text::normalize_iran_mobile(&p).ok_or_else(|| ConfigError::Invalid("BOOTSTRAP_ADMIN_PHONE", p))?,
            ),
            None => None,
        };
        Ok(Self {
            jwt_issuer: std::env::var("JWT_ISSUER").unwrap_or_else(|_| "http://localhost:8080".into()),
            jwt_audience: std::env::var("JWT_AUDIENCE").unwrap_or_else(|_| "commerce-api".into()),
            jwt_key_id: std::env::var("JWT_KEY_ID").unwrap_or_else(|_| "primary".into()),
            jwt_signing_key_pem: signing,
            jwt_previous_public_keys: previous,
            access_token_ttl_secs: access_ttl,
            refresh_token_ttl_days: parsed("REFRESH_TOKEN_TTL_DAYS", 30)?,
            refresh_reuse_grace_secs: parsed("REFRESH_REUSE_GRACE_SECONDS", 10)?,
            otp_pepper: pepper,
            otp_ttl_secs: parsed("OTP_TTL_SECONDS", 120)?,
            otp_max_attempts: parsed("OTP_MAX_ATTEMPTS", 5)?,
            otp_resend_cooldown_secs: parsed("OTP_RESEND_COOLDOWN_SECONDS", 60)?,
            otp_hourly_limit: parsed("OTP_HOURLY_LIMIT", 5)?,
            sms_provider,
            webauthn_rp_id: std::env::var("WEBAUTHN_RP_ID").unwrap_or_else(|_| "localhost".into()),
            webauthn_rp_origin: rp_origin,
            webauthn_rp_name: std::env::var("WEBAUTHN_RP_NAME").unwrap_or_else(|_| "Moji Commerce OS".into()),
            bootstrap_admin_phone,
        })
    }
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let app_env = match std::env::var("APP_ENV").unwrap_or_else(|_| "development".into()).as_str() {
            "production" => AppEnv::Production,
            "development" => AppEnv::Development,
            other => return Err(ConfigError::Invalid("APP_ENV", other.to_string())),
        };
        let cors_allowed_origins = csv("CORS_ALLOWED_ORIGINS", "http://localhost:3000");
        if cors_allowed_origins.iter().any(|o| o == "*") {
            return Err(ConfigError::Invalid("CORS_ALLOWED_ORIGINS", "wildcard is not allowed; list explicit origins".into()));
        }
        Ok(Self {
            app_env,
            cors_allowed_origins,
            identity: IdentityConfig::from_env(app_env)?,
            payments: PaymentsConfig::from_env(app_env)?,
            host: std::env::var("APP_HOST").unwrap_or_else(|_| "0.0.0.0".into()),
            port: parsed("APP_PORT", 8080u16)?,
            database_url: required("DATABASE_URL")?,
            database_max_connections: parsed("DATABASE_MAX_CONNECTIONS", 20u32)?,
            nats_url: required("NATS_URL")?,
            events_stream: std::env::var("EVENTS_STREAM").unwrap_or_else(|_| "COMMERCE_EVENTS".into()),
            outbox_poll_interval: Duration::from_millis(parsed("OUTBOX_POLL_INTERVAL_MS", 500u64)?),
            outbox_batch_size: parsed("OUTBOX_BATCH_SIZE", 100i64)?,
            outbox_max_attempts: parsed("OUTBOX_MAX_ATTEMPTS", 12i32)?,
            price_lock_minutes: parsed("PRICE_LOCK_MINUTES", 30i64)?,
            expiry_sweep_interval: Duration::from_secs(parsed("EXPIRY_SWEEP_INTERVAL_SECONDS", 15u64)?.max(1)),
            reservation_backstop_grace_secs: parsed("RESERVATION_BACKSTOP_GRACE_SECONDS", 120i64)?,
        })
    }
}

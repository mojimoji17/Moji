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

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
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
        })
    }
}

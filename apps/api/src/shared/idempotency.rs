use chrono::{Duration, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;

use crate::error::AppError;

pub const IDEMPOTENCY_TTL_HOURS: i64 = 24;

/// Outcome of claiming an idempotency key inside a business transaction.
#[derive(Debug)]
pub enum Claim {
    /// First time this key is seen: proceed with the operation, then call `complete`.
    Fresh,
    /// Same key and same request already completed: return the stored response verbatim.
    Replay { status: u16, body: serde_json::Value },
}

/// Stable SHA-256 fingerprint of the request body; a reused key with a different body is rejected.
pub fn fingerprint<T: Serialize>(request: &T) -> String {
    let bytes = serde_json::to_vec(request).unwrap_or_default();
    hex::encode(Sha256::digest(bytes))
}

pub fn validate_key(key: &str) -> Result<(), AppError> {
    let len = key.len();
    if !(8..=255).contains(&len) || !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err(AppError::BadRequest(
            "هدر Idempotency-Key الزامی است و باید ۸ تا ۲۵۵ کاراکتر ASCII باشد".into(),
        ));
    }
    Ok(())
}

/// Claims (scope, key) within the caller's transaction.
/// Concurrent duplicates block on the primary key until the first transaction commits or rolls back.
pub async fn claim(conn: &mut PgConnection, scope: &str, key: &str, fingerprint: &str) -> Result<Claim, AppError> {
    let inserted = sqlx::query(
        "INSERT INTO platform.idempotency_keys (scope, idempotency_key, request_fingerprint, expires_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (scope, idempotency_key) DO NOTHING",
    )
    .bind(scope)
    .bind(key)
    .bind(fingerprint)
    .bind(Utc::now() + Duration::hours(IDEMPOTENCY_TTL_HOURS))
    .execute(&mut *conn)
    .await?
    .rows_affected();

    if inserted == 1 {
        return Ok(Claim::Fresh);
    }

    let row: Option<(String, Option<i32>, Option<serde_json::Value>)> = sqlx::query_as(
        "SELECT request_fingerprint, response_status, response_body
           FROM platform.idempotency_keys WHERE scope = $1 AND idempotency_key = $2",
    )
    .bind(scope)
    .bind(key)
    .fetch_optional(&mut *conn)
    .await?;

    match row {
        Some((stored_fp, _, _)) if stored_fp != fingerprint => Err(AppError::Unprocessable(
            "این Idempotency-Key قبلاً برای درخواستی با محتوای متفاوت استفاده شده است".into(),
        )),
        Some((_, Some(status), Some(body))) => Ok(Claim::Replay { status: status as u16, body }),
        _ => Err(AppError::Conflict("درخواستی با همین Idempotency-Key در حال پردازش است".into())),
    }
}

/// Stores the final response in the same transaction as the business write.
pub async fn complete(
    conn: &mut PgConnection,
    scope: &str,
    key: &str,
    status: u16,
    body: &serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE platform.idempotency_keys SET response_status = $3, response_body = $4
          WHERE scope = $1 AND idempotency_key = $2",
    )
    .bind(scope)
    .bind(key)
    .bind(status as i32)
    .bind(body)
    .execute(conn)
    .await?;
    Ok(())
}

/// Non-locking lookup of an already completed response (used before acquiring a transaction,
/// so replays never hold a pooled connection while waiting on other domains).
pub async fn find_completed(pool: &sqlx::PgPool, scope: &str, key: &str, fingerprint: &str) -> Result<Option<Claim>, AppError> {
    let row: Option<(String, Option<i32>, Option<serde_json::Value>)> = sqlx::query_as(
        "SELECT request_fingerprint, response_status, response_body
           FROM platform.idempotency_keys WHERE scope = $1 AND idempotency_key = $2",
    )
    .bind(scope)
    .bind(key)
    .fetch_optional(pool)
    .await?;
    match row {
        Some((stored_fp, _, _)) if stored_fp != fingerprint => Err(AppError::Unprocessable(
            "این Idempotency-Key قبلاً برای درخواستی با محتوای متفاوت استفاده شده است".into(),
        )),
        Some((_, Some(status), Some(body))) => Ok(Some(Claim::Replay { status: status as u16, body })),
        _ => Ok(None),
    }
}

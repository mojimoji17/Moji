use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{AttemptRow, AttemptStatus};

/// Owns only the `payments` schema.
#[derive(Clone)]
pub struct PaymentRepository {
    pool: PgPool,
}

const COLUMNS: &str = "id, order_id, provider, authority, amount_rials, status, redirect_url, ref_id, card_pan_masked,
                       window_ends_at, settle_deadline, check_count";

pub struct NewAttempt<'a> {
    pub id: Uuid,
    pub order_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub provider: &'a str,
    pub authority: &'a str,
    pub amount_rials: i64,
    pub redirect_url: &'a str,
    pub window_ends_at: DateTime<Utc>,
    pub settle_deadline: DateTime<Utc>,
}

pub struct Outcome<'a> {
    pub status: AttemptStatus,
    pub reason: &'a str,
    pub provider_code: Option<i32>,
    pub ref_id: Option<&'a str>,
    pub card_pan_masked: Option<&'a str>,
    pub fee_rials: Option<i64>,
}

impl PaymentRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn insert(conn: &mut PgConnection, a: &NewAttempt<'_>, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO payments.attempts (id, order_id, customer_id, provider, authority, amount_rials, status, redirect_url,
                window_ends_at, settle_deadline, next_check_at, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,'PENDING',$7,$8,$9,$8,$10,$10)",
        )
        .bind(a.id)
        .bind(a.order_id)
        .bind(a.customer_id)
        .bind(a.provider)
        .bind(a.authority)
        .bind(a.amount_rials)
        .bind(a.redirect_url)
        .bind(a.window_ends_at)
        .bind(a.settle_deadline)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn count_for_order(conn: &mut PgConnection, order_id: Uuid) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar("SELECT count(*) FROM payments.attempts WHERE order_id = $1").bind(order_id).fetch_one(conn).await
    }

    pub async fn find_by_authority(&self, provider: &str, authority: &str) -> Result<Option<AttemptRow>, sqlx::Error> {
        sqlx::query_as::<_, AttemptRow>(&format!("SELECT {COLUMNS} FROM payments.attempts WHERE provider = $1 AND authority = $2"))
            .bind(provider)
            .bind(authority)
            .fetch_optional(&self.pool)
            .await
    }

    pub async fn lock(conn: &mut PgConnection, id: Uuid) -> Result<Option<AttemptRow>, sqlx::Error> {
        sqlx::query_as::<_, AttemptRow>(&format!("SELECT {COLUMNS} FROM payments.attempts WHERE id = $1 FOR UPDATE"))
            .bind(id)
            .fetch_optional(conn)
            .await
    }

    /// Any other attempt of the order that may still turn into money (keeps the payment window open).
    pub async fn other_active(conn: &mut PgConnection, order_id: Uuid, except: Uuid) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM payments.attempts WHERE order_id = $1 AND id <> $2 AND status IN ('PENDING','VERIFYING'))",
        )
        .bind(order_id)
        .bind(except)
        .fetch_one(conn)
        .await
    }

    pub async fn finish(conn: &mut PgConnection, id: Uuid, o: &Outcome<'_>, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE payments.attempts
                SET status = $2, outcome_reason = $3, provider_code = $4, ref_id = $5, card_pan_masked = $6, fee_rials = $7,
                    completed_at = $8, updated_at = $8, version = version + 1
              WHERE id = $1",
        )
        .bind(id)
        .bind(o.status.as_db())
        .bind(o.reason)
        .bind(o.provider_code)
        .bind(o.ref_id)
        .bind(o.card_pan_masked)
        .bind(o.fee_rials)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn defer(conn: &mut PgConnection, id: Uuid, reason: &str, next_check_at: DateTime<Utc>, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE payments.attempts
                SET status = 'VERIFYING', outcome_reason = $2, next_check_at = $3, check_count = check_count + 1,
                    updated_at = $4, version = version + 1
              WHERE id = $1",
        )
        .bind(id)
        .bind(reason)
        .bind(next_check_at)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn record_reversal(conn: &mut PgConnection, id: Uuid, error: Option<&str>, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE payments.attempts
                SET reversed_at = CASE WHEN $2::text IS NULL THEN $3 ELSE reversed_at END, reversal_error = $2, updated_at = $3
              WHERE id = $1",
        )
        .bind(id)
        .bind(error)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// Leases one due attempt (moves `next_check_at` forward by `lease`) and returns it. Single statement with
    /// `SKIP LOCKED`: any number of replicas can reconcile without picking the same attempt.
    pub async fn lease_due(&self, now: DateTime<Utc>, lease_until: DateTime<Utc>) -> Result<Option<(String, String)>, sqlx::Error> {
        sqlx::query_as(
            "UPDATE payments.attempts SET next_check_at = $2
              WHERE id = (SELECT id FROM payments.attempts
                           WHERE status IN ('PENDING','VERIFYING') AND next_check_at <= $1
                           ORDER BY next_check_at LIMIT 1 FOR UPDATE SKIP LOCKED)
              RETURNING provider, authority",
        )
        .bind(now)
        .bind(lease_until)
        .fetch_optional(&self.pool)
        .await
    }
}

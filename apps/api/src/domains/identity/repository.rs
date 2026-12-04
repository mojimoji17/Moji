//! Persistence for the `identity` schema only. Functions are generic over the executor so the
//! service decides transaction boundaries.
use chrono::{DateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use super::model::Role;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub phone: String,
    pub display_name: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

impl UserRow {
    pub fn is_active(&self) -> bool {
        self.status == "ACTIVE"
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OtpRow {
    pub id: Uuid,
    pub phone: String,
    pub code_hash: Vec<u8>,
    pub attempts: i32,
    pub max_attempts: i32,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RefreshRow {
    pub id: Uuid,
    pub family_id: Uuid,
    pub user_id: Uuid,
    pub amr: Vec<String>,
    pub expires_at: DateTime<Utc>,
    pub replaced_by: Option<Uuid>,
    pub rotated_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PasskeyRow {
    pub id: Uuid,
    pub name: String,
    pub passkey: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

// ---------- OTP ----------

/// Serializes OTP issuance per phone for the rest of the transaction (rate limits are race-free).
pub async fn lock_phone<'e, E: PgExecutor<'e>>(ex: E, phone: &str) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('identity.otp:' || $1, 0))")
        .bind(phone)
        .execute(ex)
        .await
        .map(|_| ())
}

/// (challenges issued in the last hour, most recent issuance time)
pub async fn otp_issuance_stats<'e, E: PgExecutor<'e>>(ex: E, phone: &str) -> sqlx::Result<(i64, Option<DateTime<Utc>>)> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE created_at > now() - interval '1 hour'), max(created_at)
           FROM identity.otp_challenges WHERE phone = $1 AND created_at > now() - interval '1 hour'",
    )
    .bind(phone)
    .fetch_one(ex)
    .await
}

/// A new challenge supersedes every open one for the same phone.
pub async fn supersede_open_challenges<'e, E: PgExecutor<'e>>(ex: E, phone: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE identity.otp_challenges SET consumed_at = now() WHERE phone = $1 AND consumed_at IS NULL")
        .bind(phone)
        .execute(ex)
        .await
        .map(|_| ())
}

pub async fn insert_otp<'e, E: PgExecutor<'e>>(
    ex: E,
    id: Uuid,
    phone: &str,
    code_hash: &[u8],
    max_attempts: i32,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO identity.otp_challenges (id, phone, code_hash, max_attempts, expires_at) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(phone)
    .bind(code_hash)
    .bind(max_attempts)
    .bind(expires_at)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn lock_otp<'e, E: PgExecutor<'e>>(ex: E, id: Uuid) -> sqlx::Result<Option<OtpRow>> {
    sqlx::query_as(
        "SELECT id, phone, code_hash, attempts, max_attempts, expires_at, consumed_at
           FROM identity.otp_challenges WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(ex)
    .await
}

pub async fn record_otp_attempt<'e, E: PgExecutor<'e>>(ex: E, id: Uuid, success: bool) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE identity.otp_challenges
            SET attempts = attempts + 1,
                consumed_at = CASE WHEN $2 OR attempts + 1 >= max_attempts THEN now() ELSE consumed_at END
          WHERE id = $1",
    )
    .bind(id)
    .bind(success)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn delete_challenge<'e, E: PgExecutor<'e>>(ex: E, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM identity.otp_challenges WHERE id = $1").bind(id).execute(ex).await.map(|_| ())
}

// ---------- Users, roles, memberships ----------

/// Returns the user for the phone, creating it on first verification. `bool` = newly created.
pub async fn upsert_user_by_phone<'e, E: PgExecutor<'e>>(ex: E, phone: &str) -> sqlx::Result<(UserRow, bool)> {
    let row: (Uuid, String, Option<String>, String, DateTime<Utc>, bool) = sqlx::query_as(
        "INSERT INTO identity.users (id, phone, phone_verified_at) VALUES ($1, $2, now())
         ON CONFLICT (phone) DO UPDATE SET phone_verified_at = now(), updated_at = now()
         RETURNING id, phone, display_name, status, created_at, (xmax = 0) AS inserted",
    )
    .bind(Uuid::new_v4())
    .bind(phone)
    .fetch_one(ex)
    .await?;
    Ok((UserRow { id: row.0, phone: row.1, display_name: row.2, status: row.3, created_at: row.4 }, row.5))
}

pub async fn find_user<'e, E: PgExecutor<'e>>(ex: E, id: Uuid) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as("SELECT id, phone, display_name, status, created_at FROM identity.users WHERE id = $1")
        .bind(id)
        .fetch_optional(ex)
        .await
}

pub async fn roles_of<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid) -> sqlx::Result<Vec<Role>> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT role FROM identity.user_roles WHERE user_id = $1 ORDER BY role")
        .bind(user_id)
        .fetch_all(ex)
        .await?;
    let mut roles: Vec<Role> = rows.iter().filter_map(|(r,)| Role::parse(r)).collect();
    roles.sort();
    Ok(roles)
}

pub async fn sellers_of<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    let rows: Vec<(Uuid,)> =
        sqlx::query_as("SELECT seller_id FROM identity.seller_memberships WHERE user_id = $1 ORDER BY seller_id")
            .bind(user_id)
            .fetch_all(ex)
            .await?;
    Ok(rows.into_iter().map(|(s,)| s).collect())
}

pub async fn grant_role<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid, role: Role, by: Option<Uuid>) -> sqlx::Result<bool> {
    Ok(sqlx::query(
        "INSERT INTO identity.user_roles (user_id, role, granted_by) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(role.as_str())
    .bind(by)
    .execute(ex)
    .await?
    .rows_affected()
        == 1)
}

pub async fn revoke_role<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid, role: Role) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM identity.user_roles WHERE user_id = $1 AND role = $2")
        .bind(user_id)
        .bind(role.as_str())
        .execute(ex)
        .await?
        .rows_affected()
        == 1)
}

pub async fn add_membership<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid, seller_id: Uuid, by: Uuid) -> sqlx::Result<bool> {
    Ok(sqlx::query(
        "INSERT INTO identity.seller_memberships (user_id, seller_id, granted_by) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(seller_id)
    .bind(by)
    .execute(ex)
    .await?
    .rows_affected()
        == 1)
}

pub async fn remove_memberships<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM identity.seller_memberships WHERE user_id = $1").bind(user_id).execute(ex).await.map(|_| ())
}

pub async fn admin_exists<'e, E: PgExecutor<'e>>(ex: E) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM identity.user_roles WHERE role = 'admin')").fetch_one(ex).await
}

/// Serializes the one-time admin bootstrap.
pub async fn lock_admin_bootstrap<'e, E: PgExecutor<'e>>(ex: E) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('identity.admin_bootstrap', 0))").execute(ex).await.map(|_| ())
}

// ---------- Refresh tokens ----------

pub async fn insert_refresh<'e, E: PgExecutor<'e>>(
    ex: E,
    id: Uuid,
    family_id: Uuid,
    user_id: Uuid,
    token_hash: &[u8],
    amr: &[String],
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO identity.refresh_tokens (id, family_id, user_id, token_hash, amr, expires_at) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(family_id)
    .bind(user_id)
    .bind(token_hash)
    .bind(amr)
    .bind(expires_at)
    .execute(ex)
    .await
    .map(|_| ())
}

pub async fn lock_refresh_by_hash<'e, E: PgExecutor<'e>>(ex: E, hash: &[u8]) -> sqlx::Result<Option<RefreshRow>> {
    sqlx::query_as(
        "SELECT id, family_id, user_id, amr, expires_at, replaced_by, rotated_at, revoked_at
           FROM identity.refresh_tokens WHERE token_hash = $1 FOR UPDATE",
    )
    .bind(hash)
    .fetch_optional(ex)
    .await
}

pub async fn mark_rotated<'e, E: PgExecutor<'e>>(ex: E, id: Uuid, replaced_by: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE identity.refresh_tokens SET replaced_by = $2, rotated_at = now() WHERE id = $1")
        .bind(id)
        .bind(replaced_by)
        .execute(ex)
        .await
        .map(|_| ())
}

pub async fn revoke_family<'e, E: PgExecutor<'e>>(ex: E, family_id: Uuid, reason: &str) -> sqlx::Result<u64> {
    Ok(sqlx::query(
        "UPDATE identity.refresh_tokens SET revoked_at = now(), revoke_reason = $2 WHERE family_id = $1 AND revoked_at IS NULL",
    )
    .bind(family_id)
    .bind(reason)
    .execute(ex)
    .await?
    .rows_affected())
}

pub async fn revoke_all_for_user<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid, reason: &str) -> sqlx::Result<u64> {
    Ok(sqlx::query(
        "UPDATE identity.refresh_tokens SET revoked_at = now(), revoke_reason = $2 WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .bind(reason)
    .execute(ex)
    .await?
    .rows_affected())
}

// ---------- Passkeys & WebAuthn ceremonies ----------

pub async fn passkeys_of<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid) -> sqlx::Result<Vec<PasskeyRow>> {
    sqlx::query_as(
        "SELECT id, name, passkey, created_at, last_used_at FROM identity.passkeys WHERE user_id = $1 ORDER BY created_at",
    )
    .bind(user_id)
    .fetch_all(ex)
    .await
}

pub async fn insert_passkey<'e, E: PgExecutor<'e>>(
    ex: E,
    id: Uuid,
    user_id: Uuid,
    credential_id: &[u8],
    passkey: &serde_json::Value,
    name: &str,
) -> sqlx::Result<bool> {
    Ok(sqlx::query(
        "INSERT INTO identity.passkeys (id, user_id, credential_id, passkey, name) VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT (credential_id) DO NOTHING",
    )
    .bind(id)
    .bind(user_id)
    .bind(credential_id)
    .bind(passkey)
    .bind(name)
    .execute(ex)
    .await?
    .rows_affected()
        == 1)
}

pub async fn update_passkey_usage<'e, E: PgExecutor<'e>>(ex: E, id: Uuid, passkey: &serde_json::Value) -> sqlx::Result<()> {
    sqlx::query("UPDATE identity.passkeys SET passkey = $2, last_used_at = now() WHERE id = $1")
        .bind(id)
        .bind(passkey)
        .execute(ex)
        .await
        .map(|_| ())
}

pub async fn delete_passkey<'e, E: PgExecutor<'e>>(ex: E, user_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM identity.passkeys WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(ex)
        .await?
        .rows_affected()
        == 1)
}

pub async fn insert_ceremony<'e, E: PgExecutor<'e>>(
    ex: E,
    id: Uuid,
    user_id: Option<Uuid>,
    kind: &str,
    state: &serde_json::Value,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO identity.webauthn_ceremonies (id, user_id, kind, state, expires_at) VALUES ($1,$2,$3,$4,$5)")
        .bind(id)
        .bind(user_id)
        .bind(kind)
        .bind(state)
        .bind(expires_at)
        .execute(ex)
        .await
        .map(|_| ())
}

/// Atomically consumes a ceremony (single use). Expired or foreign ceremonies yield None.
pub async fn take_ceremony<'e, E: PgExecutor<'e>>(
    ex: E,
    id: Uuid,
    kind: &str,
    user_id: Option<Uuid>,
) -> sqlx::Result<Option<serde_json::Value>> {
    sqlx::query_scalar(
        "DELETE FROM identity.webauthn_ceremonies
          WHERE id = $1 AND kind = $2 AND user_id IS NOT DISTINCT FROM $3 AND expires_at > now()
         RETURNING state",
    )
    .bind(id)
    .bind(kind)
    .bind(user_id)
    .fetch_optional(ex)
    .await
}

pub async fn purge_expired<'e, E: PgExecutor<'e>>(ex: E) -> sqlx::Result<u64> {
    Ok(sqlx::query(
        "WITH a AS (DELETE FROM identity.webauthn_ceremonies WHERE expires_at < now() - interval '1 hour' RETURNING 1),
              b AS (DELETE FROM identity.otp_challenges WHERE created_at < now() - interval '2 days' RETURNING 1),
              c AS (DELETE FROM identity.refresh_tokens WHERE expires_at < now() - interval '7 days' RETURNING 1)
         SELECT 1",
    )
    .execute(ex)
    .await?
    .rows_affected())
}

//! Identity application service: login (OTP, passkey), session rotation, passkey management, role administration.
use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use webauthn_rs::prelude::{
    CreationChallengeResponse, DiscoverableAuthentication, DiscoverableKey, Passkey, PasskeyRegistration,
    RequestChallengeResponse, Webauthn,
};

use webauthn_rs_proto::ResidentKeyRequirement;

use super::model::*;
use super::otp::{self, SmsSender};
use super::policy;
use super::repository as repo;
use super::tokens::{self, TokenService};
use crate::error::AppError;
use crate::shared::outbox::{self, NewOutboxEvent};
use crate::shared::text::normalize_iran_mobile;

pub const MAX_PASSKEYS_PER_USER: usize = 10;
const CEREMONY_TTL_SECS: i64 = 300;
const KIND_REGISTRATION: &str = "REGISTRATION";
const KIND_AUTHENTICATION: &str = "AUTHENTICATION";

/// Tunables for login and sessions (from configuration).
#[derive(Debug, Clone)]
pub struct IdentitySettings {
    pub refresh_ttl_days: i64,
    /// Concurrent-refresh tolerance: a just-rotated token may be presented again within this window
    /// (parallel browser tabs / BFF requests) without being treated as theft. 0 disables.
    pub refresh_reuse_grace_secs: i64,
    pub otp_pepper: Vec<u8>,
    pub otp_ttl_secs: i64,
    pub otp_max_attempts: i32,
    pub otp_resend_cooldown_secs: i64,
    pub otp_hourly_limit: i64,
    pub bootstrap_admin_phone: Option<String>,
}

pub struct IdentityService {
    pool: PgPool,
    tokens: Arc<TokenService>,
    sms: Arc<dyn SmsSender>,
    webauthn: Arc<Webauthn>,
    settings: IdentitySettings,
}

/// Pure rate-limit decision for OTP issuance; unit-tested.
pub fn otp_rate_limit(
    settings: &IdentitySettings,
    issued_last_hour: i64,
    last_issued_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    if issued_last_hour >= settings.otp_hourly_limit {
        return Err(AppError::TooManyRequests {
            detail: "تعداد درخواست کد برای این شماره بیش از حد مجاز است؛ یک ساعت دیگر تلاش کنید".into(),
            retry_after_secs: 3600,
        });
    }
    if let Some(last) = last_issued_at {
        let wait = settings.otp_resend_cooldown_secs - (now - last).num_seconds();
        if wait > 0 {
            return Err(AppError::TooManyRequests {
                detail: format!("ارسال مجدد کد تا {wait} ثانیه دیگر ممکن است"),
                retry_after_secs: wait as u64,
            });
        }
    }
    Ok(())
}

fn invalid_code() -> AppError {
    // One message for wrong, expired, consumed or unknown challenges: no oracle for attackers.
    AppError::Unauthorized("کد تأیید نادرست یا منقضی است".into())
}

fn invalid_session() -> AppError {
    AppError::Unauthorized("نشست نامعتبر یا منقضی است؛ دوباره وارد شوید".into())
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<serde_json::Value, AppError> {
    serde_json::to_value(v).map_err(|_| AppError::Internal)
}

fn from_json<T: serde::de::DeserializeOwned>(v: serde_json::Value) -> Result<T, AppError> {
    serde_json::from_value(v).map_err(|e| {
        tracing::error!(error = %e, "corrupt identity state");
        AppError::Internal
    })
}

impl IdentityService {
    pub fn new(
        pool: PgPool,
        tokens: Arc<TokenService>,
        sms: Arc<dyn SmsSender>,
        webauthn: Arc<Webauthn>,
        settings: IdentitySettings,
    ) -> Self {
        Self { pool, tokens, sms, webauthn, settings }
    }

    pub fn tokens(&self) -> &Arc<TokenService> {
        &self.tokens
    }

    // ------------------------------------------------------------------ OTP login

    pub async fn start_otp(&self, cmd: StartOtpCommand) -> Result<OtpChallengeResponse, AppError> {
        let phone = normalize_iran_mobile(&cmd.phone)
            .ok_or_else(|| AppError::BadRequest("شماره موبایل معتبر نیست (نمونه: 09123456789)".into()))?;
        let challenge_id = Uuid::new_v4();
        let code = otp::generate_code();
        let now = Utc::now();

        let mut tx = self.pool.begin().await?;
        repo::lock_phone(&mut *tx, &phone).await?;
        let (issued, last) = repo::otp_issuance_stats(&mut *tx, &phone).await?;
        otp_rate_limit(&self.settings, issued, last, now)?;
        repo::supersede_open_challenges(&mut *tx, &phone).await?;
        let hash = otp::hash_code(&self.settings.otp_pepper, challenge_id, &code);
        repo::insert_otp(
            &mut *tx,
            challenge_id,
            &phone,
            &hash,
            self.settings.otp_max_attempts,
            now + Duration::seconds(self.settings.otp_ttl_secs),
        )
        .await?;
        tx.commit().await?;

        // Sent after commit: an SMS is never sent for a challenge that does not exist.
        if let Err(e) = self.sms.send_otp(&phone, &code).await {
            tracing::error!(error = %e, "SMS delivery failed");
            repo::delete_challenge(&self.pool, challenge_id).await?;
            return Err(AppError::ServiceUnavailable("ارسال پیامک ممکن نشد؛ کمی بعد دوباره تلاش کنید".into()));
        }

        Ok(OtpChallengeResponse {
            challenge_id,
            expires_in_seconds: self.settings.otp_ttl_secs,
            resend_after_seconds: self.settings.otp_resend_cooldown_secs,
        })
    }

    pub async fn verify_otp(&self, cmd: VerifyOtpCommand) -> Result<TokenResponse, AppError> {
        let phone = normalize_iran_mobile(&cmd.phone).ok_or_else(invalid_code)?;
        let code = otp::normalize_code(&cmd.code).ok_or_else(invalid_code)?;

        let mut tx = self.pool.begin().await?;
        let challenge = repo::lock_otp(&mut *tx, cmd.challenge_id).await?.ok_or_else(invalid_code)?;
        if challenge.phone != phone
            || challenge.consumed_at.is_some()
            || challenge.expires_at <= Utc::now()
            || challenge.attempts >= challenge.max_attempts
        {
            return Err(invalid_code());
        }
        let ok = otp::verify_code(&self.settings.otp_pepper, challenge.id, &code, &challenge.code_hash);
        repo::record_otp_attempt(&mut *tx, challenge.id, ok).await?;
        if !ok {
            tx.commit().await?; // persist the failed attempt
            return Err(invalid_code());
        }

        let (user, created) = repo::upsert_user_by_phone(&mut *tx, &phone).await?;
        if created {
            repo::grant_role(&mut *tx, user.id, Role::Buyer, None).await?;
            let payload = UserRegisteredV1 { user_id: user.id, registered_at: Utc::now(), method: "otp".into() };
            outbox::enqueue(&mut tx, &NewOutboxEvent::new("identity", user.id, "user_registered", 1, to_json(&payload)?)).await?;
        }
        if !user.is_active() {
            tx.commit().await?;
            return Err(AppError::Forbidden("حساب کاربری مسدود است".into()));
        }
        self.bootstrap_admin_if_configured(&mut tx, user.id, &phone).await?;
        let response = self.open_session(&mut tx, &user, vec![AMR_OTP.into()]).await?;
        tx.commit().await?;
        Ok(response)
    }

    /// Grants `admin` to BOOTSTRAP_ADMIN_PHONE exactly once, only while no admin exists.
    async fn bootstrap_admin_if_configured(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user_id: Uuid,
        phone: &str,
    ) -> Result<(), AppError> {
        if self.settings.bootstrap_admin_phone.as_deref() != Some(phone) {
            return Ok(());
        }
        repo::lock_admin_bootstrap(&mut **tx).await?;
        if !repo::admin_exists(&mut **tx).await? && repo::grant_role(&mut **tx, user_id, Role::Admin, None).await? {
            tracing::warn!(%user_id, "bootstrap admin granted");
            let payload = RoleGrantedV1 { user_id, role: Role::Admin, seller_id: None, granted_by: None, granted_at: Utc::now() };
            outbox::enqueue(tx, &NewOutboxEvent::new("identity", user_id, "role_granted", 1, to_json(&payload)?)).await?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ Sessions

    /// Creates a new refresh-token family and an access token, inside the caller's transaction.
    async fn open_session(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user: &repo::UserRow,
        amr: Vec<String>,
    ) -> Result<TokenResponse, AppError> {
        let family_id = Uuid::new_v4();
        self.issue_in_family(tx, user, family_id, amr).await.map(|(r, _)| r)
    }

    async fn issue_in_family(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user: &repo::UserRow,
        family_id: Uuid,
        amr: Vec<String>,
    ) -> Result<(TokenResponse, Uuid), AppError> {
        let (refresh, hash) = tokens::new_refresh_token();
        let refresh_id = Uuid::new_v4();
        let refresh_ttl = Duration::days(self.settings.refresh_ttl_days);
        repo::insert_refresh(&mut **tx, refresh_id, family_id, user.id, &hash, &amr, Utc::now() + refresh_ttl).await?;
        let roles = repo::roles_of(&mut **tx, user.id).await?;
        let sellers = repo::sellers_of(&mut **tx, user.id).await?;
        let access = self.tokens.issue(user.id, family_id, &roles, &sellers, &amr)?;
        Ok((
            TokenResponse {
                access_token: access,
                token_type: "Bearer".into(),
                expires_in: self.tokens.access_ttl_secs(),
                refresh_token: refresh,
                refresh_expires_in: refresh_ttl.num_seconds(),
                user: UserProfile {
                    id: user.id,
                    phone: user.phone.clone(),
                    display_name: user.display_name.clone(),
                    roles,
                    seller_ids: sellers,
                    created_at: user.created_at,
                },
            },
            refresh_id,
        ))
    }

    /// Rotates the refresh token. Presenting a token that was already rotated or revoked is treated as theft:
    /// the whole family is revoked and a security event is emitted.
    pub async fn refresh(&self, cmd: RefreshCommand) -> Result<TokenResponse, AppError> {
        if !cmd.refresh_token.starts_with(tokens::REFRESH_TOKEN_PREFIX) || cmd.refresh_token.len() > 128 {
            return Err(invalid_session());
        }
        let hash = tokens::hash_refresh_token(&cmd.refresh_token);
        let mut tx = self.pool.begin().await?;
        let current = repo::lock_refresh_by_hash(&mut *tx, &hash).await?.ok_or_else(invalid_session)?;

        let within_grace = current.revoked_at.is_none()
            && current.rotated_at.is_some_and(|t| Utc::now() - t < Duration::seconds(self.settings.refresh_reuse_grace_secs));
        if current.revoked_at.is_some() {
            // Session already ended (logout, admin revoke or earlier reuse): just invalid, not a new theft signal.
            return Err(invalid_session());
        }
        if current.replaced_by.is_some() && !within_grace {
            let revoked = repo::revoke_family(&mut *tx, current.family_id, "reuse_detected").await?;
            {
                tracing::warn!(user_id = %current.user_id, family_id = %current.family_id, revoked, "refresh token reuse detected");
                let payload = RefreshTokenReuseDetectedV1 { user_id: current.user_id, family_id: current.family_id, detected_at: Utc::now() };
                outbox::enqueue(
                    &mut tx,
                    &NewOutboxEvent::new("identity", current.user_id, "refresh_token_reuse_detected", 1, to_json(&payload)?),
                )
                .await?;
            }
            tx.commit().await?;
            return Err(invalid_session());
        }
        if current.expires_at <= Utc::now() {
            return Err(invalid_session());
        }
        let user = repo::find_user(&mut *tx, current.user_id).await?.ok_or_else(invalid_session)?;
        if !user.is_active() {
            repo::revoke_family(&mut *tx, current.family_id, "user_suspended").await?;
            tx.commit().await?;
            return Err(invalid_session());
        }
        let (response, new_id) = self.issue_in_family(&mut tx, &user, current.family_id, current.amr.clone()).await?;
        if current.replaced_by.is_none() {
            repo::mark_rotated(&mut *tx, current.id, new_id).await?;
        }
        tx.commit().await?;
        Ok(response)
    }

    /// Ends the session (whole refresh family). Idempotent: unknown tokens succeed silently.
    pub async fn logout(&self, cmd: RefreshCommand) -> Result<(), AppError> {
        let hash = tokens::hash_refresh_token(&cmd.refresh_token);
        let mut tx = self.pool.begin().await?;
        if let Some(row) = repo::lock_refresh_by_hash(&mut *tx, &hash).await? {
            repo::revoke_family(&mut *tx, row.family_id, "logout").await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn me(&self, actor: &Principal) -> Result<UserProfile, AppError> {
        self.profile(actor.user_id).await
    }

    async fn profile(&self, user_id: Uuid) -> Result<UserProfile, AppError> {
        let user = repo::find_user(&self.pool, user_id).await?.ok_or_else(|| AppError::NotFound("کاربر یافت نشد".into()))?;
        Ok(UserProfile {
            id: user.id,
            phone: user.phone,
            display_name: user.display_name,
            roles: repo::roles_of(&self.pool, user_id).await?,
            seller_ids: repo::sellers_of(&self.pool, user_id).await?,
            created_at: user.created_at,
        })
    }

    // ------------------------------------------------------------------ Passkeys

    pub async fn start_passkey_registration(&self, actor: &Principal) -> Result<CeremonyOptions<CreationChallengeResponse>, AppError> {
        let user = repo::find_user(&self.pool, actor.user_id).await?.ok_or_else(invalid_session)?;
        let existing = repo::passkeys_of(&self.pool, actor.user_id).await?;
        if existing.len() >= MAX_PASSKEYS_PER_USER {
            return Err(AppError::Unprocessable(format!("حداکثر {MAX_PASSKEYS_PER_USER} کلید عبور برای هر حساب مجاز است")));
        }
        let exclude = existing
            .into_iter()
            .map(|row| from_json::<Passkey>(row.passkey).map(|pk| pk.cred_id().clone()))
            .collect::<Result<Vec<_>, _>>()?;
        let display = user.display_name.clone().unwrap_or_else(|| user.phone.clone());
        let (mut options, state): (CreationChallengeResponse, PasskeyRegistration) = self
            .webauthn
            .start_passkey_registration(user.id, &user.phone, &display, Some(exclude))
            .map_err(|e| {
                tracing::error!(error = %e, "webauthn registration start failed");
                AppError::Internal
            })?;
        // Ask for a discoverable credential so the user can later sign in without typing a phone number.
        if let Some(sel) = options.public_key.authenticator_selection.as_mut() {
            sel.resident_key = Some(ResidentKeyRequirement::Required);
            sel.require_resident_key = true;
        }
        let ceremony_id = Uuid::new_v4();
        repo::insert_ceremony(
            &self.pool,
            ceremony_id,
            Some(user.id),
            KIND_REGISTRATION,
            &to_json(&state)?,
            Utc::now() + Duration::seconds(CEREMONY_TTL_SECS),
        )
        .await?;
        Ok(CeremonyOptions { ceremony_id, options })
    }

    pub async fn finish_passkey_registration(&self, actor: &Principal, cmd: FinishPasskeyRegistration) -> Result<PasskeySummary, AppError> {
        let name = cmd.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("کلید عبور").chars().take(64).collect::<String>();
        let mut tx = self.pool.begin().await?;
        let state = repo::take_ceremony(&mut *tx, cmd.ceremony_id, KIND_REGISTRATION, Some(actor.user_id))
            .await?
            .ok_or_else(|| AppError::BadRequest("درخواست ثبت کلید عبور منقضی شده است؛ دوباره تلاش کنید".into()))?;
        let state: PasskeyRegistration = from_json(state)?;
        let passkey = self.webauthn.finish_passkey_registration(&cmd.credential, &state).map_err(|e| {
            tracing::info!(error = %e, "passkey registration rejected");
            AppError::BadRequest("تأیید کلید عبور ناموفق بود".into())
        })?;
        let id = Uuid::new_v4();
        let inserted = repo::insert_passkey(&mut *tx, id, actor.user_id, passkey.cred_id().as_ref(), &to_json(&passkey)?, &name).await?;
        if !inserted {
            return Err(AppError::Conflict("این کلید عبور قبلاً ثبت شده است".into()));
        }
        let now = Utc::now();
        let payload = PasskeyRegisteredV1 { user_id: actor.user_id, passkey_id: id, registered_at: now };
        outbox::enqueue(&mut tx, &NewOutboxEvent::new("identity", actor.user_id, "passkey_registered", 1, to_json(&payload)?)).await?;
        tx.commit().await?;
        Ok(PasskeySummary { id, name, created_at: now, last_used_at: None })
    }

    pub async fn list_passkeys(&self, actor: &Principal) -> Result<Vec<PasskeySummary>, AppError> {
        Ok(repo::passkeys_of(&self.pool, actor.user_id)
            .await?
            .into_iter()
            .map(|r| PasskeySummary { id: r.id, name: r.name, created_at: r.created_at, last_used_at: r.last_used_at })
            .collect())
    }

    pub async fn delete_passkey(&self, actor: &Principal, id: Uuid) -> Result<(), AppError> {
        if repo::delete_passkey(&self.pool, actor.user_id, id).await? {
            Ok(())
        } else {
            Err(AppError::NotFound("کلید عبور یافت نشد".into()))
        }
    }

    pub async fn start_passkey_login(&self) -> Result<CeremonyOptions<RequestChallengeResponse>, AppError> {
        let (options, state): (RequestChallengeResponse, DiscoverableAuthentication) =
            self.webauthn.start_discoverable_authentication().map_err(|e| {
                tracing::error!(error = %e, "webauthn authentication start failed");
                AppError::Internal
            })?;
        let ceremony_id = Uuid::new_v4();
        repo::insert_ceremony(
            &self.pool,
            ceremony_id,
            None,
            KIND_AUTHENTICATION,
            &to_json(&state)?,
            Utc::now() + Duration::seconds(CEREMONY_TTL_SECS),
        )
        .await?;
        Ok(CeremonyOptions { ceremony_id, options })
    }

    pub async fn finish_passkey_login(&self, cmd: FinishPasskeyAuthentication) -> Result<TokenResponse, AppError> {
        let rejected = || AppError::Unauthorized("ورود با کلید عبور ناموفق بود".into());
        let mut tx = self.pool.begin().await?;
        let state = repo::take_ceremony(&mut *tx, cmd.ceremony_id, KIND_AUTHENTICATION, None).await?.ok_or_else(rejected)?;
        let state: DiscoverableAuthentication = from_json(state)?;
        let (user_id, _cred_id) = self.webauthn.identify_discoverable_authentication(&cmd.credential).map_err(|_| rejected())?;

        let rows = repo::passkeys_of(&mut *tx, user_id).await?;
        let mut passkeys: Vec<(Uuid, Passkey)> =
            rows.into_iter().map(|r| from_json::<Passkey>(r.passkey).map(|pk| (r.id, pk))).collect::<Result<_, _>>()?;
        if passkeys.is_empty() {
            return Err(rejected());
        }
        let keys: Vec<DiscoverableKey> = passkeys.iter().map(|(_, pk)| DiscoverableKey::from(pk)).collect();
        let result = self.webauthn.finish_discoverable_authentication(&cmd.credential, state, &keys).map_err(|e| {
            tracing::info!(error = %e, "passkey authentication rejected");
            rejected()
        })?;
        if let Some((id, pk)) = passkeys.iter_mut().find(|(_, pk)| pk.cred_id() == result.cred_id()) {
            pk.update_credential(&result);
            repo::update_passkey_usage(&mut *tx, *id, &to_json(pk)?).await?;
        }
        let user = repo::find_user(&mut *tx, user_id).await?.ok_or_else(rejected)?;
        if !user.is_active() {
            return Err(AppError::Forbidden("حساب کاربری مسدود است".into()));
        }
        let response = self.open_session(&mut tx, &user, vec![AMR_PASSKEY.into()]).await?;
        tx.commit().await?;
        Ok(response)
    }

    // ------------------------------------------------------------------ Administration

    pub async fn grant_role(&self, actor: &Principal, user_id: Uuid, cmd: GrantRoleCommand) -> Result<UserProfile, AppError> {
        policy::require_admin(actor)?;
        if cmd.role == Role::Seller && cmd.seller_id.is_none() {
            return Err(AppError::BadRequest("برای نقش فروشنده، seller_id الزامی است".into()));
        }
        if cmd.role != Role::Seller && cmd.seller_id.is_some() {
            return Err(AppError::BadRequest("seller_id فقط برای نقش فروشنده مجاز است".into()));
        }
        let mut tx = self.pool.begin().await?;
        repo::find_user(&mut *tx, user_id).await?.ok_or_else(|| AppError::NotFound("کاربر یافت نشد".into()))?;
        let mut changed = repo::grant_role(&mut *tx, user_id, cmd.role, Some(actor.user_id)).await?;
        if let Some(seller_id) = cmd.seller_id {
            changed |= repo::add_membership(&mut *tx, user_id, seller_id, actor.user_id).await?;
        }
        if changed {
            let payload = RoleGrantedV1 { user_id, role: cmd.role, seller_id: cmd.seller_id, granted_by: Some(actor.user_id), granted_at: Utc::now() };
            outbox::enqueue(&mut tx, &NewOutboxEvent::new("identity", user_id, "role_granted", 1, to_json(&payload)?)).await?;
        }
        tx.commit().await?;
        self.profile(user_id).await
    }

    pub async fn revoke_role(&self, actor: &Principal, user_id: Uuid, role: Role) -> Result<UserProfile, AppError> {
        policy::require_admin(actor)?;
        if role == Role::Admin && user_id == actor.user_id {
            return Err(AppError::Unprocessable("مدیر نمی‌تواند نقش مدیریت خود را لغو کند".into()));
        }
        let mut tx = self.pool.begin().await?;
        let removed = repo::revoke_role(&mut *tx, user_id, role).await?;
        if role == Role::Seller {
            repo::remove_memberships(&mut *tx, user_id).await?;
        }
        if removed {
            let payload = RoleRevokedV1 { user_id, role, revoked_by: actor.user_id, revoked_at: Utc::now() };
            outbox::enqueue(&mut tx, &NewOutboxEvent::new("identity", user_id, "role_revoked", 1, to_json(&payload)?)).await?;
        }
        tx.commit().await?;
        self.profile(user_id).await
    }

    pub async fn purge_expired(&self) -> Result<(), AppError> {
        repo::purge_expired(&self.pool).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> IdentitySettings {
        IdentitySettings {
            refresh_ttl_days: 30,
            refresh_reuse_grace_secs: 10,
            otp_pepper: vec![7; 32],
            otp_ttl_secs: 120,
            otp_max_attempts: 5,
            otp_resend_cooldown_secs: 60,
            otp_hourly_limit: 5,
            bootstrap_admin_phone: None,
        }
    }

    #[test]
    fn otp_rate_limit_enforces_cooldown_and_hourly_cap() {
        let s = settings();
        let now = Utc::now();
        assert!(otp_rate_limit(&s, 0, None, now).is_ok());
        match otp_rate_limit(&s, 1, Some(now - Duration::seconds(20)), now) {
            Err(AppError::TooManyRequests { retry_after_secs, .. }) => assert_eq!(retry_after_secs, 40),
            other => panic!("expected cooldown, got {other:?}"),
        }
        assert!(otp_rate_limit(&s, 1, Some(now - Duration::seconds(61)), now).is_ok());
        assert!(matches!(otp_rate_limit(&s, 5, Some(now - Duration::minutes(30)), now), Err(AppError::TooManyRequests { .. })));
    }
}

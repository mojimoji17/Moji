use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use std::sync::Arc;
use uuid::Uuid;

use super::auth::AuthUser;
use super::model::*;
use super::service::IdentityService;
use crate::error::{AppError, AppResult};

/// Credentials must never be cached by browsers or intermediaries (RFC 6749 §5.1).
fn no_store<T: serde::Serialize>(status: StatusCode, body: T) -> Response {
    let mut res = (status, Json(body)).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut().insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    res
}

pub async fn start_otp(State(svc): State<Arc<IdentityService>>, Json(cmd): Json<StartOtpCommand>) -> AppResult<Response> {
    Ok(no_store(StatusCode::ACCEPTED, svc.start_otp(cmd).await?))
}

pub async fn verify_otp(State(svc): State<Arc<IdentityService>>, Json(cmd): Json<VerifyOtpCommand>) -> AppResult<Response> {
    Ok(no_store(StatusCode::OK, svc.verify_otp(cmd).await?))
}

pub async fn refresh(State(svc): State<Arc<IdentityService>>, Json(cmd): Json<RefreshCommand>) -> AppResult<Response> {
    Ok(no_store(StatusCode::OK, svc.refresh(cmd).await?))
}

pub async fn logout(State(svc): State<Arc<IdentityService>>, Json(cmd): Json<RefreshCommand>) -> AppResult<StatusCode> {
    svc.logout(cmd).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(State(svc): State<Arc<IdentityService>>, AuthUser(actor): AuthUser) -> AppResult<Json<UserProfile>> {
    Ok(Json(svc.me(&actor).await?))
}

pub async fn list_passkeys(State(svc): State<Arc<IdentityService>>, AuthUser(actor): AuthUser) -> AppResult<Json<Vec<PasskeySummary>>> {
    Ok(Json(svc.list_passkeys(&actor).await?))
}

pub async fn start_passkey_registration(State(svc): State<Arc<IdentityService>>, AuthUser(actor): AuthUser) -> AppResult<Response> {
    Ok(no_store(StatusCode::OK, svc.start_passkey_registration(&actor).await?))
}

pub async fn finish_passkey_registration(
    State(svc): State<Arc<IdentityService>>,
    AuthUser(actor): AuthUser,
    Json(cmd): Json<FinishPasskeyRegistration>,
) -> AppResult<(StatusCode, Json<PasskeySummary>)> {
    Ok((StatusCode::CREATED, Json(svc.finish_passkey_registration(&actor, cmd).await?)))
}

pub async fn delete_passkey(State(svc): State<Arc<IdentityService>>, AuthUser(actor): AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    svc.delete_passkey(&actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn start_passkey_login(State(svc): State<Arc<IdentityService>>) -> AppResult<Response> {
    Ok(no_store(StatusCode::OK, svc.start_passkey_login().await?))
}

pub async fn finish_passkey_login(State(svc): State<Arc<IdentityService>>, Json(cmd): Json<FinishPasskeyAuthentication>) -> AppResult<Response> {
    Ok(no_store(StatusCode::OK, svc.finish_passkey_login(cmd).await?))
}

pub async fn grant_role(
    State(svc): State<Arc<IdentityService>>,
    AuthUser(actor): AuthUser,
    Path(user_id): Path<Uuid>,
    Json(cmd): Json<GrantRoleCommand>,
) -> AppResult<Json<UserProfile>> {
    Ok(Json(svc.grant_role(&actor, user_id, cmd).await?))
}

pub async fn revoke_role(
    State(svc): State<Arc<IdentityService>>,
    AuthUser(actor): AuthUser,
    Path((user_id, role)): Path<(Uuid, String)>,
) -> AppResult<Json<UserProfile>> {
    let role = Role::parse(&role).ok_or_else(|| AppError::BadRequest("نقش نامعتبر است".into()))?;
    Ok(Json(svc.revoke_role(&actor, user_id, role).await?))
}

pub async fn jwks(State(svc): State<Arc<IdentityService>>) -> Response {
    let mut res = Json(svc.tokens().jwks().clone()).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=300"));
    res
}

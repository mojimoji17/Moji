//! HTTP authentication: a layer that verifies `Authorization: Bearer <jwt>` once per request and
//! extractors that hand the resulting `Principal` to handlers.
use axum::{
    async_trait,
    extract::{FromRequestParts, Request},
    http::{header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

use super::model::Principal;
use super::tokens::TokenService;
use crate::error::AppError;

/// Outcome of bearer verification, stored in request extensions by `authenticate`.
#[derive(Clone)]
enum AuthState {
    Anonymous,
    Authenticated(Principal),
    Invalid,
}

/// Router-wide middleware. A missing header is anonymous; a present-but-invalid token is remembered
/// as invalid so protected handlers answer 401 and public handlers still work.
pub async fn authenticate(tokens: Arc<TokenService>, mut req: Request, next: Next) -> Response {
    let state = match req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        None => AuthState::Anonymous,
        Some(value) => match value.strip_prefix("Bearer ").map(str::trim) {
            Some(token) if !token.is_empty() => match tokens.verify(token) {
                Ok(p) => AuthState::Authenticated(p),
                Err(_) => AuthState::Invalid,
            },
            _ => AuthState::Invalid,
        },
    };
    req.extensions_mut().insert(state);
    next.run(req).await
}

/// Extractor for handlers that require an authenticated caller.
pub struct AuthUser(pub Principal);

#[async_trait]
impl<S: Send + Sync> FromRequestParts<S> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        match parts.extensions.get::<AuthState>() {
            Some(AuthState::Authenticated(p)) => Ok(AuthUser(p.clone())),
            Some(AuthState::Invalid) => Err(AppError::Unauthorized("توکن دسترسی نامعتبر یا منقضی است".into())),
            _ => Err(AppError::Unauthorized("برای این عملیات باید وارد شوید".into())),
        }
    }
}

/// Route-group guard for slices whose handlers do not take `AuthUser` themselves.
pub async fn require_authenticated(req: Request, next: Next) -> Response {
    match req.extensions().get::<AuthState>() {
        Some(AuthState::Authenticated(_)) => next.run(req).await,
        Some(AuthState::Invalid) => AppError::Unauthorized("توکن دسترسی نامعتبر یا منقضی است".into()).into_response(),
        _ => AppError::Unauthorized("برای این عملیات باید وارد شوید".into()).into_response(),
    }
}

#![allow(dead_code)]
//! Shared fixtures for integration tests.
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::Router;
use commerce_api::app::{build_router, build_services, IdentityRuntime, Infra, Services};
use commerce_api::domains::identity::model::{Principal, Role};
use commerce_api::domains::identity::otp::RecordingSmsSender;
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

pub struct Harness {
    pub services_app: Router,
    pub sms: Arc<RecordingSmsSender>,
    pub tokens: Arc<commerce_api::domains::identity::tokens::TokenService>,
}

pub fn services(pool: &PgPool) -> Services {
    services_with(pool, Arc::new(RecordingSmsSender::default()), None)
}

pub fn services_with(pool: &PgPool, sms: Arc<RecordingSmsSender>, bootstrap_admin: Option<&str>) -> Services {
    build_services(pool, 30, IdentityRuntime::for_tests(sms, bootstrap_admin))
}

pub fn app(pool: &PgPool, services: Services) -> Router {
    build_router(Infra { pool: pool.clone(), nats: None, allowed_origins: vec!["http://localhost:3000".into()] }, services)
}

pub fn harness(pool: &PgPool, bootstrap_admin: Option<&str>) -> Harness {
    let sms = Arc::new(RecordingSmsSender::default());
    let s = services_with(pool, sms.clone(), bootstrap_admin);
    let tokens = s.tokens.clone();
    Harness { services_app: app(pool, s), sms, tokens }
}

pub fn principal(roles: &[Role], sellers: &[Uuid]) -> Principal {
    Principal { user_id: Uuid::new_v4(), roles: roles.to_vec(), seller_ids: sellers.to_vec(), amr: vec!["otp".into()], session_id: Uuid::new_v4() }
}

pub fn admin() -> Principal {
    principal(&[Role::Admin], &[])
}

pub fn buyer() -> Principal {
    principal(&[Role::Buyer], &[])
}

pub fn bearer_for(tokens: &commerce_api::domains::identity::tokens::TokenService, p: &Principal) -> String {
    format!("Bearer {}", tokens.issue(p.user_id, p.session_id, &p.roles, &p.seller_ids, &p.amr).unwrap())
}

pub async fn call(app: &Router, method: &str, uri: &str, bearer: Option<&str>, body: Option<serde_json::Value>) -> (StatusCode, serde_json::Value) {
    let mut req = Request::builder().method(method).uri(uri).header("content-type", "application/json");
    if let Some(b) = bearer {
        req = req.header("authorization", b);
    }
    let req = req.body(body.map(|b| Body::from(b.to_string())).unwrap_or_else(Body::empty)).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null))
}

/// Full OTP login over HTTP. Returns the token response JSON.
pub async fn login(h: &Harness, phone: &str) -> serde_json::Value {
    let (s, start) = call(&h.services_app, "POST", "/api/v1/identity/otp/start", None, Some(serde_json::json!({ "phone": phone }))).await;
    assert_eq!(s, StatusCode::ACCEPTED, "{start}");
    let normalized = commerce_api::shared::text::normalize_iran_mobile(phone).unwrap();
    let code = h.sms.last_code_for(&normalized).expect("code sent");
    let (s, tokens) = call(
        &h.services_app,
        "POST",
        "/api/v1/identity/otp/verify",
        None,
        Some(serde_json::json!({ "challenge_id": start["challenge_id"], "phone": phone, "code": code })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{tokens}");
    tokens
}

pub fn bearer(tokens: &serde_json::Value) -> String {
    format!("Bearer {}", tokens["access_token"].as_str().unwrap())
}

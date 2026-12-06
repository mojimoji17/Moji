use axum::{
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use std::sync::Arc;
use uuid::Uuid;

use super::model::{GatewayReturn, PaymentResult};
use super::service::PaymentCheckoutService;
use crate::domains::identity::auth::AuthUser;
use crate::error::{AppError, AppResult};

/// `POST /api/v1/orders/{id}/payments` — owner only, Idempotency-Key required.
pub async fn initiate_payment_handler(
    State(service): State<Arc<PaymentCheckoutService>>,
    AuthUser(actor): AuthUser,
    Path(order_id): Path<Uuid>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::BadRequest("هدر Idempotency-Key الزامی است".into()))?;
    let outcome = service.initiate(&actor, key, order_id).await?;
    let mut response = (StatusCode::from_u16(outcome.status).unwrap_or(StatusCode::CREATED), Json(outcome.body)).into_response();
    if outcome.replayed {
        response.headers_mut().insert("Idempotent-Replayed", HeaderValue::from_static("true"));
    }
    Ok(response)
}

/// `POST /api/v1/payments/{provider}/return` — public: the buyer returns from the bank, possibly logged out.
/// Safe because the outcome is decided by server-side verification only, and the call is idempotent.
pub async fn gateway_return_handler(
    State(service): State<Arc<PaymentCheckoutService>>,
    Path(provider): Path<String>,
    Json(body): Json<GatewayReturn>,
) -> AppResult<Json<PaymentResult>> {
    let _ = body.status; // hint only, never trusted
    Ok(Json(service.complete(&provider, &body.authority).await?))
}

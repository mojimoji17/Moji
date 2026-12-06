use axum::{
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use std::sync::Arc;
use uuid::Uuid;

use super::model::{Order, PlaceOrderCommand};
use super::service::OrderService;
use crate::domains::identity::auth::AuthUser;
use crate::error::{AppError, AppResult};

pub async fn place_order_handler(
    State(service): State<Arc<OrderService>>,
    AuthUser(actor): AuthUser,
    headers: HeaderMap,
    Json(cmd): Json<PlaceOrderCommand>,
) -> AppResult<Response> {
    let key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::BadRequest("هدر Idempotency-Key الزامی است".into()))?;

    let outcome = service.place_order(&actor, key, cmd).await?;
    let status = StatusCode::from_u16(outcome.status).unwrap_or(StatusCode::CREATED);
    let mut response = (status, Json(outcome.body)).into_response();
    if outcome.replayed {
        response.headers_mut().insert("Idempotent-Replayed", HeaderValue::from_static("true"));
    }
    Ok(response)
}

pub async fn get_order_handler(
    State(service): State<Arc<OrderService>>,
    AuthUser(actor): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Order>> {
    Ok(Json(service.get_order(&actor, id).await?))
}

/// Cancelling is a state transition, naturally idempotent: repeating it returns the cancelled order.
pub async fn cancel_order_handler(
    State(service): State<Arc<OrderService>>,
    AuthUser(actor): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Order>> {
    Ok(Json(service.cancel_order(&actor, id).await?))
}

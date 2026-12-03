use axum::{extract::State, http::{HeaderMap, StatusCode}, response::IntoResponse, Json};
use std::sync::Arc;
use super::model::CreateOrderCommand;
use super::service::OrderService;

pub async fn place_order_handler(
    State(service): State<Arc<OrderService>>,
    headers: HeaderMap,
    Json(mut payload): Json<CreateOrderCommand>,
) -> impl IntoResponse {
    if let Some(key_header) = headers.get("Idempotency-Key") {
        if let Ok(key_str) = key_header.to_str() {
            payload.idempotency_key = key_str.to_string();
        }
    }

    match service.place_solution_order(&payload) {
        Ok(res) => (StatusCode::CREATED, Json(serde_json::to_value(res).unwrap())).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))).into_response(),
    }
}

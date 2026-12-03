use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use std::sync::Arc;
use crate::domains::decision::model::DecisionCriteria;
use crate::domains::decision::service::DecisionService;

pub async fn evaluate_decision(
    State(service): State<Arc<DecisionService>>,
    Json(payload): Json<DecisionCriteria>,
) -> impl IntoResponse {
    let result = service.evaluate_intent(payload);
    (StatusCode::OK, Json(result))
}

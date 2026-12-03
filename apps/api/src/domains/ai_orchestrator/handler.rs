use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use std::sync::Arc;
use super::model::NaturalIntentRequest;
use super::service::AiOrchestratorService;

pub async fn parse_intent_handler(
    State(service): State<Arc<AiOrchestratorService>>,
    Json(payload): Json<NaturalIntentRequest>,
) -> impl IntoResponse {
    let result = service.parse_intent(&payload);
    (StatusCode::OK, Json(result))
}

use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use std::sync::Arc;
use crate::domains::budget::model::LandedCostCalculationRequest;
use crate::domains::budget::service::BudgetService;

pub async fn calculate_landed_cost(
    State(service): State<Arc<BudgetService>>,
    Json(payload): Json<LandedCostCalculationRequest>,
) -> impl IntoResponse {
    let result = service.calculate_landed_cost(payload);
    (StatusCode::OK, Json(result))
}

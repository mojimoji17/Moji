use axum::{extract::State, Json};
use std::sync::Arc;
use crate::domains::compatibility::model::{CompatibilityCheckRequest, CompatibilityReport};
use crate::domains::compatibility::service::CompatibilityService;
use crate::error::AppError;

pub async fn check_compatibility(
    State(service): State<Arc<CompatibilityService>>,
    Json(payload): Json<CompatibilityCheckRequest>,
) -> Result<Json<CompatibilityReport>, AppError> {
    let report = service.evaluate_compatibility(&payload);
    Ok(Json(report))
}

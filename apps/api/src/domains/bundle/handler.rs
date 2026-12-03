use axum::{extract::State, Json};
use std::sync::Arc;
use crate::domains::bundle::model::{BundleProposal, ComposeBundleRequest};
use crate::domains::bundle::service::BundleService;
use crate::error::AppError;

pub async fn compose_bundle(
    State(service): State<Arc<BundleService>>,
    Json(payload): Json<ComposeBundleRequest>,
) -> Result<Json<BundleProposal>, AppError> {
    let proposal = service.compose_bundle(&payload);
    Ok(Json(proposal))
}

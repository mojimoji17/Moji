use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use std::sync::Arc;
use uuid::Uuid;
use crate::domains::trust::service::TrustService;

pub async fn get_seller_trust(
    State(service): State<Arc<TrustService>>,
    Path(seller_id): Path<Uuid>,
) -> impl IntoResponse {
    let profile = service.get_seller_trust(seller_id);
    (StatusCode::OK, Json(profile))
}

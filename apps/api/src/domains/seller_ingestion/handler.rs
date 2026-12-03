use std::sync::Arc;
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use super::model::*;
use super::service::SellerIngestionService;

pub async fn ingest_seller_feed_handler(
    State(service): State<Arc<SellerIngestionService>>,
    Json(payload): Json<IngestSellerPayload>,
) -> impl IntoResponse {
    let result = service.normalize_feed(payload);
    (StatusCode::OK, Json(result))
}

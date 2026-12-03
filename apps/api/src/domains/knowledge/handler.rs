use axum::{extract::State, Json};
use std::sync::Arc;
use crate::domains::knowledge::model::{GraphTraversalRequest, GraphTraversalResponse};
use crate::domains::knowledge::service::KnowledgeService;
use crate::error::AppError;

pub async fn traverse_knowledge(
    State(service): State<Arc<KnowledgeService>>,
    Json(payload): Json<GraphTraversalRequest>,
) -> Result<Json<GraphTraversalResponse>, AppError> {
    let res = service.traverse(&payload);
    Ok(Json(res))
}

use std::sync::Arc;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use uuid::Uuid;
use super::model::*;
use super::service::ProjectService;

pub async fn list_projects_handler(
    State(service): State<Arc<ProjectService>>,
) -> impl IntoResponse {
    let projects = service.list_projects();
    (StatusCode::OK, Json(projects))
}

pub async fn get_project_handler(
    State(service): State<Arc<ProjectService>>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    match service.get_project(id) {
        Some(p) => Ok((StatusCode::OK, Json(p))),
        None => Err(StatusCode::NOT_FOUND),
    }
}

pub async fn create_project_handler(
    State(service): State<Arc<ProjectService>>,
    Json(cmd): Json<CreateProjectCommand>,
) -> impl IntoResponse {
    let project = service.create_project(cmd);
    (StatusCode::CREATED, Json(project))
}

pub async fn add_stage_handler(
    State(service): State<Arc<ProjectService>>,
    Json(cmd): Json<AddStageCommand>,
) -> Result<impl IntoResponse, StatusCode> {
    match service.add_stage(cmd) {
        Ok(stage) => Ok((StatusCode::CREATED, Json(stage))),
        Err(_) => Err(StatusCode::BAD_REQUEST),
    }
}

pub async fn add_item_handler(
    State(service): State<Arc<ProjectService>>,
    Json(cmd): Json<AddProjectItemCommand>,
) -> Result<impl IntoResponse, StatusCode> {
    match service.add_item(cmd) {
        Ok(item) => Ok((StatusCode::CREATED, Json(item))),
        Err(_) => Err(StatusCode::BAD_REQUEST),
    }
}

pub async fn analyze_inflation_hedging_handler(
    State(service): State<Arc<ProjectService>>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    match service.analyze_inflation_hedging(id) {
        Ok(report) => Ok((StatusCode::OK, Json(report))),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

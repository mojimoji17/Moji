use std::sync::Arc;
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use super::model::*;
use super::service::PaymentService;

pub async fn initiate_escrow_handler(
    State(service): State<Arc<PaymentService>>,
    Json(cmd): Json<InitiateEscrowCommand>,
) -> Result<impl IntoResponse, StatusCode> {
    match service.initiate_escrow(cmd) {
        Ok(escrow) => Ok((StatusCode::CREATED, Json(escrow))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn simulate_installments_handler(
    State(service): State<Arc<PaymentService>>,
    Json(req): Json<InstallmentSimulationRequest>,
) -> impl IntoResponse {
    let result = service.simulate_installments(req);
    (StatusCode::OK, Json(result))
}

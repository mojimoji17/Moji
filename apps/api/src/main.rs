#![allow(dead_code, unused_variables)]
mod config;
mod domains;
mod error;
mod events;
mod shared;
mod telemetry;

use axum::{
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;

use crate::domains::budget::service::BudgetService;
use crate::domains::decision::service::DecisionService;
use crate::domains::trust::service::TrustService;

#[derive(Clone)]
pub struct AppState {
    pub decision_service: Arc<DecisionService>,
    pub trust_service: Arc<TrustService>,
    pub budget_service: Arc<BudgetService>,
    pub event_bus: events::bus::EventBus,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    telemetry::init_telemetry();

    let decision_service = Arc::new(DecisionService::new());
    let trust_service = Arc::new(TrustService::new());
    let budget_service = Arc::new(BudgetService::new());
    let event_bus = events::bus::EventBus::new(1024);

    let state = AppState {
        decision_service: decision_service.clone(),
        trust_service: trust_service.clone(),
        budget_service: budget_service.clone(),
        event_bus,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Assembly of routes
    let api_routes = Router::new()
        .route("/healthz", get(|| async { "OK - Commerce OS Iran Core Engine" }))
        .route("/api/v1/decisions/evaluate", post(domains::decision::handler::evaluate_decision).with_state(decision_service))
        .route("/api/v1/trust/sellers/:id", get(domains::trust::handler::get_seller_trust).with_state(trust_service))
        .route("/api/v1/budget/landed-cost", post(domains::budget::handler::calculate_landed_cost).with_state(budget_service))
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    info!(%addr, "Commerce Intelligence OS backend listening");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, api_routes).await?;

    Ok(())
}

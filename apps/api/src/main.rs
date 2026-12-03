#![allow(dead_code, unused_variables)]
mod config;
mod domains;
mod error;
mod events;
mod shared;
mod telemetry;
mod workers;

use axum::{
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;

use crate::domains::ai_orchestrator::service::AiOrchestratorService;
use crate::domains::budget::service::BudgetService;
use crate::domains::bundle::service::BundleService;
use crate::domains::compatibility::service::CompatibilityService;
use crate::domains::decision::service::DecisionService;
use crate::domains::knowledge::service::KnowledgeService;
use crate::domains::order::service::OrderService;
use crate::domains::payment::service::PaymentService;
use crate::domains::project::service::ProjectService;
use crate::domains::seller_ingestion::service::SellerIngestionService;
use crate::domains::trust::service::TrustService;
use crate::workers::{OutboxWorker, OutboxWorkerConfig};

#[derive(Clone)]
pub struct AppState {
    pub decision_service: Arc<DecisionService>,
    pub trust_service: Arc<TrustService>,
    pub budget_service: Arc<BudgetService>,
    pub bundle_service: Arc<BundleService>,
    pub compatibility_service: Arc<CompatibilityService>,
    pub knowledge_service: Arc<KnowledgeService>,
    pub ai_orchestrator_service: Arc<AiOrchestratorService>,
    pub order_service: Arc<OrderService>,
    pub project_service: Arc<ProjectService>,
    pub seller_ingestion_service: Arc<SellerIngestionService>,
    pub payment_service: Arc<PaymentService>,
    pub event_bus: events::bus::EventBus,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    telemetry::init_telemetry();

    let decision_service = Arc::new(DecisionService::new());
    let trust_service = Arc::new(TrustService::new());
    let budget_service = Arc::new(BudgetService::new());
    let bundle_service = Arc::new(BundleService::new());
    let compatibility_service = Arc::new(CompatibilityService::new());
    let knowledge_service = Arc::new(KnowledgeService::new());
    let ai_orchestrator_service = Arc::new(AiOrchestratorService::new());
    let order_service = Arc::new(OrderService::new());
    let project_service = Arc::new(ProjectService::new());
    let seller_ingestion_service = Arc::new(SellerIngestionService::new());
    let payment_service = Arc::new(PaymentService::new());
    let event_bus = events::bus::EventBus::new(1024);

    let _state = Arc::new(AppState {
        decision_service: decision_service.clone(),
        trust_service: trust_service.clone(),
        budget_service: budget_service.clone(),
        bundle_service: bundle_service.clone(),
        compatibility_service: compatibility_service.clone(),
        knowledge_service: knowledge_service.clone(),
        ai_orchestrator_service: ai_orchestrator_service.clone(),
        order_service: order_service.clone(),
        project_service: project_service.clone(),
        seller_ingestion_service: seller_ingestion_service.clone(),
        payment_service: payment_service.clone(),
        event_bus,
    });

    // Spawn Transactional Outbox Background Worker on Tokio runtime
    let outbox_worker = OutboxWorker::new(OutboxWorkerConfig::default());
    tokio::spawn(async move {
        outbox_worker.run_loop().await;
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Assembly of routes
    let api_routes = Router::new()
        .route("/healthz", get(|| async { "OK - Commerce OS Iran Core Engine" }))
        // Phase 1 - Decision Commerce & Intelligence
        .route("/api/v1/decisions/evaluate", post(domains::decision::handler::evaluate_decision).with_state(decision_service))
        .route("/api/v1/trust/sellers/:id", get(domains::trust::handler::get_seller_trust).with_state(trust_service))
        .route("/api/v1/budget/landed-cost", post(domains::budget::handler::calculate_landed_cost).with_state(budget_service))
        .route("/api/v1/bundles/compose", post(domains::bundle::handler::compose_bundle).with_state(bundle_service))
        .route("/api/v1/compatibility/check", post(domains::compatibility::handler::check_compatibility).with_state(compatibility_service))
        .route("/api/v1/knowledge/traverse", post(domains::knowledge::handler::traverse_knowledge).with_state(knowledge_service))
        .route("/api/v1/ai/parse-intent", post(domains::ai_orchestrator::handler::parse_intent_handler).with_state(ai_orchestrator_service))
        .route("/api/v1/orders", post(domains::order::handler::place_order_handler).with_state(order_service))
        // Phase 2 - Project Commerce & Multi-Stage Budgeting
        .route("/api/v1/projects", get(domains::project::handler::list_projects_handler).post(domains::project::handler::create_project_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/:id", get(domains::project::handler::get_project_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/:id/hedging", get(domains::project::handler::analyze_inflation_hedging_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/stages", post(domains::project::handler::add_stage_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/items", post(domains::project::handler::add_item_handler).with_state(project_service))
        // Phase 2 - Seller Source Normalizer Pipeline
        .route("/api/v1/seller/normalize", post(domains::seller_ingestion::handler::ingest_seller_feed_handler).with_state(seller_ingestion_service))
        // Phase 2 - Escrow Protection & Installment Payments
        .route("/api/v1/payments/escrow/initiate", post(domains::payment::handler::initiate_escrow_handler).with_state(payment_service.clone()))
        .route("/api/v1/payments/installments/simulate", post(domains::payment::handler::simulate_installments_handler).with_state(payment_service))
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    info!(%addr, "Commerce Intelligence OS backend listening");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, api_routes).await?;

    Ok(())
}

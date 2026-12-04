//! Composition root: wires domains, persistence and routes. Shared by `main` and integration tests.
use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
    Json, Router,
};
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::domains;
use crate::domains::ai_orchestrator::service::AiOrchestratorService;
use crate::domains::budget::service::BudgetService;
use crate::domains::bundle::service::BundleService;
use crate::domains::catalog::{repository::CatalogRepository, service::CatalogService};
use crate::domains::compatibility::service::CompatibilityService;
use crate::domains::decision::service::DecisionService;
use crate::domains::knowledge::service::KnowledgeService;
use crate::domains::order::{repository::OrderRepository, service::OrderService};
use crate::domains::payment::service::PaymentService;
use crate::domains::project::service::ProjectService;
use crate::domains::seller_ingestion::service::SellerIngestionService;
use crate::domains::trust::service::TrustService;

#[derive(Clone)]
pub struct Infra {
    pub pool: PgPool,
    pub nats: Option<async_nats::Client>,
}

pub struct Services {
    pub catalog: Arc<CatalogService>,
    pub orders: Arc<OrderService>,
}

pub fn build_services(pool: &PgPool, price_lock_minutes: i64) -> Services {
    let catalog = Arc::new(CatalogService::new(CatalogRepository::new(pool.clone())));
    let orders = Arc::new(OrderService::new(OrderRepository::new(pool.clone()), catalog.clone(), price_lock_minutes));
    Services { catalog, orders }
}

async fn readiness(State(infra): State<Infra>) -> (StatusCode, Json<serde_json::Value>) {
    let db_ok = sqlx::query("SELECT 1").execute(&infra.pool).await.is_ok();
    let nats_ok = infra
        .nats
        .as_ref()
        .map(|c| c.connection_state() == async_nats::connection::State::Connected)
        .unwrap_or(false);
    let ready = db_ok && nats_ok;
    let status = if ready { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (status, Json(serde_json::json!({ "ready": ready, "postgres": db_ok, "nats": nats_ok })))
}

pub fn build_router(infra: Infra, services: Services) -> Router {
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);

    Router::new()
        .route("/healthz", get(|| async { "OK" }))
        .route("/readyz", get(readiness).with_state(infra))
        // Catalog (persistent)
        .route("/api/v1/catalog/products", post(domains::catalog::handler::create_product).with_state(services.catalog.clone()))
        .route(
            "/api/v1/catalog/products/:product_id/offers/:seller_id",
            put(domains::catalog::handler::upsert_offer).with_state(services.catalog.clone()),
        )
        .route("/api/v1/catalog/offers", get(domains::catalog::handler::list_offers).with_state(services.catalog.clone()))
        .route("/api/v1/catalog/offers/:id", get(domains::catalog::handler::get_offer).with_state(services.catalog))
        // Ordering (persistent, idempotent, outbox)
        .route("/api/v1/orders", post(domains::order::handler::place_order_handler).with_state(services.orders.clone()))
        .route("/api/v1/orders/:id", get(domains::order::handler::get_order_handler).with_state(services.orders))
        // Decision & intelligence engines (stateless computation)
        .route("/api/v1/decisions/evaluate", post(domains::decision::handler::evaluate_decision).with_state(Arc::new(DecisionService::new())))
        .route("/api/v1/trust/sellers/:id", get(domains::trust::handler::get_seller_trust).with_state(Arc::new(TrustService::new())))
        .route("/api/v1/budget/landed-cost", post(domains::budget::handler::calculate_landed_cost).with_state(Arc::new(BudgetService::new())))
        .route("/api/v1/bundles/compose", post(domains::bundle::handler::compose_bundle).with_state(Arc::new(BundleService::new())))
        .route("/api/v1/compatibility/check", post(domains::compatibility::handler::check_compatibility).with_state(Arc::new(CompatibilityService::new())))
        .route("/api/v1/knowledge/traverse", post(domains::knowledge::handler::traverse_knowledge).with_state(Arc::new(KnowledgeService::new())))
        .route("/api/v1/ai/parse-intent", post(domains::ai_orchestrator::handler::parse_intent_handler).with_state(Arc::new(AiOrchestratorService::new())))
        // Phase 2 slices (still in-memory; migrated to Postgres in the next slices)
        .merge(phase2_routes())
        .layer(cors)
        .layer(TraceLayer::new_for_http())
}

fn phase2_routes() -> Router {
    let project_service = Arc::new(ProjectService::new());
    let payment_service = Arc::new(PaymentService::new());
    Router::new()
        .route("/api/v1/projects", get(domains::project::handler::list_projects_handler).post(domains::project::handler::create_project_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/:id", get(domains::project::handler::get_project_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/:id/hedging", get(domains::project::handler::analyze_inflation_hedging_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/stages", post(domains::project::handler::add_stage_handler).with_state(project_service.clone()))
        .route("/api/v1/projects/items", post(domains::project::handler::add_item_handler).with_state(project_service))
        .route("/api/v1/seller/normalize", post(domains::seller_ingestion::handler::ingest_seller_feed_handler).with_state(Arc::new(SellerIngestionService::new())))
        .route("/api/v1/payments/escrow/initiate", post(domains::payment::handler::initiate_escrow_handler).with_state(payment_service.clone()))
        .route("/api/v1/payments/installments/simulate", post(domains::payment::handler::simulate_installments_handler).with_state(payment_service))
}

//! Composition root: wires domains, persistence and routes. Shared by `main` and integration tests.
use axum::{
    extract::State,
    http::{header, HeaderValue, Method, StatusCode},
    middleware,
    routing::{delete, get, post, put},
    Json, Router,
};
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use crate::domains;
use crate::domains::ai_orchestrator::service::AiOrchestratorService;
use crate::domains::budget::service::BudgetService;
use crate::domains::bundle::service::BundleService;
use crate::domains::catalog::{repository::CatalogRepository, service::CatalogService};
use crate::domains::compatibility::service::CompatibilityService;
use crate::domains::inventory::{repository::InventoryRepository, service::InventoryService};
use crate::domains::decision::service::DecisionService;
use crate::domains::knowledge::service::KnowledgeService;
use crate::domains::order::{repository::OrderRepository, service::OrderService};
use crate::domains::payment::checkout::{repository::PaymentRepository, service::{PaymentCheckoutService, PaymentSettings}};
use crate::domains::payment::gateway::zarinpal::{ZarinpalConfig, ZarinpalGateway};
use crate::domains::payment::gateway::PaymentGateway;
use crate::domains::payment::service::PaymentService;
use crate::domains::project::service::ProjectService;
use crate::domains::seller_ingestion::service::SellerIngestionService;
use crate::domains::identity::otp::{LogSmsSender, SmsSender};
use crate::domains::identity::service::{IdentityService, IdentitySettings};
use crate::domains::identity::tokens::{SigningKey, TokenService};
use crate::domains::identity::{auth, handler as identity_handler};
use crate::domains::trust::service::TrustService;
use webauthn_rs::prelude::{Url, Webauthn, WebauthnBuilder};

#[derive(Clone)]
pub struct Infra {
    pub pool: PgPool,
    pub nats: Option<async_nats::Client>,
    /// Browser origins allowed by CORS (explicit list; never a wildcard).
    pub allowed_origins: Vec<String>,
}

/// Identity building blocks resolved from configuration (keys, WebAuthn relying party, SMS adapter).
pub struct IdentityRuntime {
    pub tokens: Arc<TokenService>,
    pub webauthn: Arc<Webauthn>,
    pub sms: Arc<dyn SmsSender>,
    pub settings: IdentitySettings,
}

#[derive(Debug, thiserror::Error)]
pub enum IdentitySetupError {
    #[error(transparent)]
    Key(#[from] crate::domains::identity::tokens::KeyError),
    #[error("invalid WebAuthn relying party configuration: {0}")]
    WebAuthn(String),
    #[error("unsupported SMS_PROVIDER '{0}'")]
    Sms(String),
}

impl IdentityRuntime {
    pub fn from_config(cfg: &crate::config::IdentityConfig) -> Result<Self, IdentitySetupError> {
        let key = match &cfg.jwt_signing_key_pem {
            Some(pem) => SigningKey::from_pkcs8_pem(&cfg.jwt_key_id, pem)?,
            None => {
                tracing::warn!("JWT_SIGNING_KEY_PEM not set: using an ephemeral development key (sessions end on restart)");
                SigningKey::generate(&cfg.jwt_key_id)
            }
        };
        let tokens = TokenService::new(&cfg.jwt_issuer, &cfg.jwt_audience, cfg.access_token_ttl_secs, &key, &cfg.jwt_previous_public_keys)?;
        let origin = Url::parse(&cfg.webauthn_rp_origin).map_err(|e| IdentitySetupError::WebAuthn(e.to_string()))?;
        let webauthn = WebauthnBuilder::new(&cfg.webauthn_rp_id, &origin)
            .and_then(|b| b.rp_name(&cfg.webauthn_rp_name).build())
            .map_err(|e| IdentitySetupError::WebAuthn(e.to_string()))?;
        let sms: Arc<dyn SmsSender> = match cfg.sms_provider.as_str() {
            "log" => Arc::new(LogSmsSender),
            other => return Err(IdentitySetupError::Sms(other.to_string())),
        };
        let pepper = cfg.otp_pepper.clone().unwrap_or_else(|| {
            tracing::warn!("OTP_PEPPER not set: using an ephemeral development pepper");
            let mut p = vec![0u8; 32];
            rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut p);
            p
        });
        Ok(Self {
            tokens: Arc::new(tokens),
            webauthn: Arc::new(webauthn),
            sms,
            settings: IdentitySettings {
                refresh_ttl_days: cfg.refresh_token_ttl_days,
                refresh_reuse_grace_secs: cfg.refresh_reuse_grace_secs,
                otp_pepper: pepper,
                otp_ttl_secs: cfg.otp_ttl_secs,
                otp_max_attempts: cfg.otp_max_attempts,
                otp_resend_cooldown_secs: cfg.otp_resend_cooldown_secs,
                otp_hourly_limit: cfg.otp_hourly_limit,
                bootstrap_admin_phone: cfg.bootstrap_admin_phone.clone(),
            },
        })
    }

    /// Deterministic runtime for tests: fresh key, localhost relying party, the given SMS adapter.
    pub fn for_tests(sms: Arc<dyn SmsSender>, bootstrap_admin_phone: Option<&str>) -> Self {
        let key = SigningKey::generate("test");
        let origin = Url::parse("http://localhost:3000").unwrap();
        Self {
            tokens: Arc::new(TokenService::new("http://localhost:8080", "commerce-api", 600, &key, &[]).unwrap()),
            webauthn: Arc::new(WebauthnBuilder::new("localhost", &origin).unwrap().rp_name("test").build().unwrap()),
            sms,
            settings: IdentitySettings {
                refresh_ttl_days: 30,
                refresh_reuse_grace_secs: 10,
                otp_pepper: vec![42; 32],
                otp_ttl_secs: 120,
                otp_max_attempts: 5,
                otp_resend_cooldown_secs: 60,
                otp_hourly_limit: 5,
                bootstrap_admin_phone: bootstrap_admin_phone.map(String::from),
            },
        }
    }
}

/// Payment building blocks resolved from configuration.
#[derive(Clone)]
pub struct PaymentRuntime {
    pub gateway: Option<Arc<dyn PaymentGateway>>,
    pub settings: PaymentSettings,
}

impl PaymentRuntime {
    pub fn disabled() -> Self {
        Self { gateway: None, settings: PaymentSettings::default() }
    }

    pub fn from_config(cfg: &crate::config::PaymentsConfig) -> Result<Self, String> {
        let settings = PaymentSettings {
            callback_url: cfg.callback_url.clone(),
            window: chrono::Duration::minutes(cfg.window_minutes),
            settle_grace: chrono::Duration::minutes(cfg.settle_grace_minutes),
            max_attempts_per_order: cfg.max_attempts_per_order,
        };
        let gateway: Option<Arc<dyn PaymentGateway>> = match (cfg.provider.as_str(), &cfg.zarinpal_merchant_id) {
            ("zarinpal", Some(merchant_id)) => Some(Arc::new(
                ZarinpalGateway::new(ZarinpalConfig {
                    merchant_id: merchant_id.clone(),
                    api_base: cfg.zarinpal_api_base.clone(),
                    startpay_base: cfg.zarinpal_startpay_base.clone(),
                })
                .map_err(|e| e.to_string())?,
            )),
            _ => {
                tracing::warn!("card payments disabled (PAYMENT_PROVIDER=disabled or no merchant id)");
                None
            }
        };
        Ok(Self { gateway, settings })
    }
}

pub struct Services {
    pub inventory: Arc<InventoryService>,
    pub catalog: Arc<CatalogService>,
    pub orders: Arc<OrderService>,
    pub payments: Arc<PaymentCheckoutService>,
    pub identity: Arc<IdentityService>,
    pub tokens: Arc<TokenService>,
}

pub fn build_services(pool: &PgPool, price_lock_minutes: i64, identity: IdentityRuntime) -> Services {
    build_services_with(pool, price_lock_minutes, identity, PaymentRuntime::disabled())
}

pub fn build_services_with(pool: &PgPool, price_lock_minutes: i64, identity: IdentityRuntime, payment: PaymentRuntime) -> Services {
    let inventory = Arc::new(InventoryService::new(InventoryRepository::new(pool.clone())));
    let catalog = Arc::new(CatalogService::new(CatalogRepository::new(pool.clone()), inventory.clone()));
    let orders = Arc::new(OrderService::new(OrderRepository::new(pool.clone()), catalog.clone(), inventory.clone(), price_lock_minutes));
    let identity_service = Arc::new(IdentityService::new(
        pool.clone(),
        identity.tokens.clone(),
        identity.sms,
        identity.webauthn,
        identity.settings,
    ));
    let payments = Arc::new(PaymentCheckoutService::new(PaymentRepository::new(pool.clone()), orders.clone(), payment.gateway, payment.settings));
    Services { inventory, catalog, orders, payments, identity: identity_service, tokens: identity.tokens }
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

fn identity_routes(svc: Arc<IdentityService>) -> Router {
    use identity_handler as h;
    Router::new()
        .route("/.well-known/jwks.json", get(h::jwks))
        .route("/api/v1/identity/otp/start", post(h::start_otp))
        .route("/api/v1/identity/otp/verify", post(h::verify_otp))
        .route("/api/v1/identity/token/refresh", post(h::refresh))
        .route("/api/v1/identity/logout", post(h::logout))
        .route("/api/v1/identity/me", get(h::me))
        .route("/api/v1/identity/passkeys", get(h::list_passkeys))
        .route("/api/v1/identity/passkeys/:id", delete(h::delete_passkey))
        .route("/api/v1/identity/passkeys/registration/options", post(h::start_passkey_registration))
        .route("/api/v1/identity/passkeys/registration/verify", post(h::finish_passkey_registration))
        .route("/api/v1/identity/passkeys/authentication/options", post(h::start_passkey_login))
        .route("/api/v1/identity/passkeys/authentication/verify", post(h::finish_passkey_login))
        .route("/api/v1/identity/users/:id/roles", post(h::grant_role))
        .route("/api/v1/identity/users/:id/roles/:role", delete(h::revoke_role))
        .with_state(svc)
}

pub fn build_router(infra: Infra, services: Services) -> Router {
    let origins: Vec<HeaderValue> = infra.allowed_origins.iter().filter_map(|o| HeaderValue::from_str(o).ok()).collect();
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::HeaderName::from_static("idempotency-key")])
        .expose_headers([header::HeaderName::from_static("idempotent-replayed"), header::RETRY_AFTER]);
    let tokens = services.tokens.clone();

    Router::new()
        .route("/healthz", get(|| async { "OK" }))
        .route("/readyz", get(readiness).with_state(infra))
        .merge(identity_routes(services.identity))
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
        .route("/api/v1/orders/:id", get(domains::order::handler::get_order_handler).with_state(services.orders.clone()))
        .route("/api/v1/orders/:id/cancel", post(domains::order::handler::cancel_order_handler).with_state(services.orders))
        // Payments (persistent, idempotent, verify-before-capture; ADR-0006)
        .route("/api/v1/orders/:id/payments", post(domains::payment::checkout::handler::initiate_payment_handler).with_state(services.payments.clone()))
        .route("/api/v1/payments/:provider/return", post(domains::payment::checkout::handler::gateway_return_handler).with_state(services.payments))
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
        .layer(middleware::from_fn(move |req, next| auth::authenticate(tokens.clone(), req, next)))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
}

/// Phase 2 slices are still in-memory; until they are user-scoped they are closed to anonymous callers.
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
        .route_layer(middleware::from_fn(auth::require_authenticated))
}

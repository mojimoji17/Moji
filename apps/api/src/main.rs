use std::net::SocketAddr;
use tokio::sync::watch;
use tracing::info;

use commerce_api::app::{build_router, build_services_with, IdentityRuntime, Infra, PaymentRuntime};
use commerce_api::config::AppConfig;
use commerce_api::infra::{db, messaging};
use commerce_api::telemetry;
use commerce_api::workers::{ExpirySweeper, OutboxRelay, OutboxRelayConfig, PaymentReconciler};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // `commerce-api gen-signing-key [kid]`: prints a new Ed25519 PKCS#8 key and its public JWK `x` for rotation.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("gen-signing-key") {
        let kid = args.get(2).cloned().unwrap_or_else(|| chrono::Utc::now().format("%Y-%m").to_string());
        let key = commerce_api::domains::identity::tokens::SigningKey::generate(&kid);
        eprintln!("# JWT_KEY_ID={kid}\n# public x (for JWT_PREVIOUS_PUBLIC_KEYS after rotation): {kid}:{}", key.public_x());
        print!("{}", key.to_pkcs8_pem());
        return Ok(());
    }

    telemetry::init_telemetry();
    let config = AppConfig::from_env()?;
    let identity = IdentityRuntime::from_config(&config.identity)?;
    let payment = PaymentRuntime::from_config(&config.payments)?;

    let pool = db::connect(&config.database_url, config.database_max_connections).await?;
    db::migrate(&pool).await?;
    info!("database connected and migrations applied");

    let (nats, js) = messaging::connect_jetstream(&config.nats_url, &config.events_stream).await?;
    info!(stream = %config.events_stream, "jetstream connected");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let relay = OutboxRelay::new(
        pool.clone(),
        js,
        OutboxRelayConfig {
            poll_interval: config.outbox_poll_interval,
            batch_size: config.outbox_batch_size,
            max_attempts: config.outbox_max_attempts,
        },
    );
    let relay_handle = tokio::spawn(relay.run(shutdown_rx.clone()));

    let services = build_services_with(&pool, config.price_lock_minutes, identity, payment);

    // Housekeeping: expired OTP challenges, WebAuthn ceremonies and refresh tokens.
    let identity_service = services.identity.clone();
    let mut purge_shutdown = shutdown_rx.clone();
    let purge_handle = tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if let Err(e) = identity_service.purge_expired().await {
                        tracing::warn!(error = %e, "identity purge failed");
                    }
                }
                _ = purge_shutdown.changed() => break,
            }
        }
    });

    // Price-lock expiry: closes elapsed orders and returns their reserved stock.
    let sweeper = ExpirySweeper {
        orders: services.orders.clone(),
        inventory: services.inventory.clone(),
        interval: config.expiry_sweep_interval,
        batch: 200,
        backstop_grace: chrono::Duration::seconds(config.reservation_backstop_grace_secs),
    };
    let sweeper_handle = tokio::spawn(sweeper.run(shutdown_rx.clone()));

    // Payment reconciliation: settles buyers who never returned from the bank and retries uncertain verifications.
    let reconciler = PaymentReconciler { payments: services.payments.clone(), interval: config.payments.reconcile_interval, batch: 100 };
    let reconciler_handle = tokio::spawn(reconciler.run(shutdown_rx.clone()));

    let app = build_router(
        Infra { pool: pool.clone(), nats: Some(nats), allowed_origins: config.cors_allowed_origins.clone() },
        services,
    );

    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!(%addr, "Commerce Intelligence OS API listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    let _ = shutdown_tx.send(true);
    let _ = relay_handle.await;
    let _ = purge_handle.await;
    let _ = sweeper_handle.await;
    let _ = reconciler_handle.await;
    pool.close().await;
    Ok(())
}

/// Resolves on SIGINT or SIGTERM (Kubernetes pod termination) so in-flight requests and the relay drain cleanly.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
    info!("shutdown signal received");
}

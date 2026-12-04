use std::net::SocketAddr;
use tokio::sync::watch;
use tracing::info;

use commerce_api::app::{build_router, build_services, Infra};
use commerce_api::config::AppConfig;
use commerce_api::infra::{db, messaging};
use commerce_api::telemetry;
use commerce_api::workers::{OutboxRelay, OutboxRelayConfig};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    telemetry::init_telemetry();
    let config = AppConfig::from_env()?;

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
    let relay_handle = tokio::spawn(relay.run(shutdown_rx));

    let services = build_services(&pool, config.price_lock_minutes);
    let app = build_router(Infra { pool: pool.clone(), nats: Some(nats) }, services);

    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!(%addr, "Commerce Intelligence OS API listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    let _ = shutdown_tx.send(true);
    let _ = relay_handle.await;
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

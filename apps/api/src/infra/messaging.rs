use async_nats::jetstream::{self, stream};
use std::time::Duration;

/// Connects to NATS and ensures the durable JetStream stream for domain events exists.
/// Duplicate window enables broker-side de-duplication via the `Nats-Msg-Id` header (= outbox event id).
pub async fn connect_jetstream(
    nats_url: &str,
    stream_name: &str,
) -> Result<(async_nats::Client, jetstream::Context), Box<dyn std::error::Error + Send + Sync>> {
    let client = async_nats::ConnectOptions::new()
        .name("commerce-os-api")
        .connection_timeout(Duration::from_secs(5))
        .connect(nats_url)
        .await?;
    let js = jetstream::new(client.clone());
    js.get_or_create_stream(stream::Config {
        name: stream_name.to_string(),
        subjects: vec!["commerce.>".to_string()],
        storage: stream::StorageType::File,
        retention: stream::RetentionPolicy::Limits,
        duplicate_window: Duration::from_secs(120),
        max_age: Duration::from_secs(60 * 60 * 24 * 30),
        ..Default::default()
    })
    .await?;
    Ok((client, js))
}

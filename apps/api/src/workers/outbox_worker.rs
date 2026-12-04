use async_nats::jetstream;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use std::time::Duration;
use tokio::sync::watch;
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::shared::outbox::EventEnvelope;

#[derive(Debug, Clone)]
pub struct OutboxRelayConfig {
    pub poll_interval: Duration,
    pub batch_size: i64,
    pub max_attempts: i32,
}

impl Default for OutboxRelayConfig {
    fn default() -> Self {
        Self { poll_interval: Duration::from_millis(500), batch_size: 100, max_attempts: 12 }
    }
}

#[derive(sqlx::FromRow)]
struct PendingEvent {
    id: Uuid,
    aggregate_id: Uuid,
    event_type: String,
    schema_version: i32,
    subject: String,
    payload: serde_json::Value,
    attempts: i32,
    created_at: DateTime<Utc>,
}

/// Relays committed outbox rows to NATS JetStream (at-least-once delivery).
/// - `FOR UPDATE SKIP LOCKED` lets several API replicas relay concurrently without double work.
/// - `Nats-Msg-Id` = event id gives broker-side de-duplication inside the stream's duplicate window.
/// - Failures back off exponentially; after `max_attempts` the row moves to DEAD_LETTER.
pub struct OutboxRelay {
    pool: PgPool,
    js: jetstream::Context,
    config: OutboxRelayConfig,
}

/// Exponential backoff in seconds, capped at 5 minutes: 1, 2, 4, ... 300.
pub fn backoff_seconds(attempts: i32) -> i64 {
    let exp = attempts.clamp(0, 9) as u32;
    (1i64 << exp).min(300)
}

impl OutboxRelay {
    pub fn new(pool: PgPool, js: jetstream::Context, config: OutboxRelayConfig) -> Self {
        Self { pool, js, config }
    }

    pub async fn run(self, mut shutdown: watch::Receiver<bool>) {
        info!(interval = ?self.config.poll_interval, "outbox relay started");
        loop {
            match self.relay_batch().await {
                Ok(n) if n as i64 >= self.config.batch_size => continue, // backlog: drain without sleeping
                Ok(_) => {}
                Err(e) => error!(error = %e, "outbox relay cycle failed"),
            }
            tokio::select! {
                _ = tokio::time::sleep(self.config.poll_interval) => {}
                _ = shutdown.changed() => { info!("outbox relay stopping"); return; }
            }
        }
    }

    /// Publishes one batch. Returns how many rows were processed.
    pub async fn relay_batch(&self) -> Result<usize, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        let batch: Vec<PendingEvent> = sqlx::query_as(
            "SELECT id, aggregate_id, event_type, schema_version, subject, payload, attempts, created_at
               FROM platform.outbox_events
              WHERE status = 'PENDING' AND next_attempt_at <= now()
              ORDER BY created_at
              LIMIT $1
              FOR UPDATE SKIP LOCKED",
        )
        .bind(self.config.batch_size)
        .fetch_all(&mut *tx)
        .await?;

        for ev in &batch {
            match self.publish(ev).await {
                Ok(()) => {
                    sqlx::query("UPDATE platform.outbox_events SET status = 'PUBLISHED', published_at = now(), last_error = NULL WHERE id = $1")
                        .bind(ev.id)
                        .execute(&mut *tx)
                        .await?;
                }
                Err(reason) => {
                    let attempts = ev.attempts + 1;
                    let dead = attempts >= self.config.max_attempts;
                    warn!(event_id = %ev.id, attempts, dead, error = %reason, "outbox publish failed");
                    sqlx::query(
                        "UPDATE platform.outbox_events
                            SET attempts = $2, last_error = $3,
                                status = CASE WHEN $4 THEN 'DEAD_LETTER' ELSE 'PENDING' END,
                                next_attempt_at = now() + make_interval(secs => $5)
                          WHERE id = $1",
                    )
                    .bind(ev.id)
                    .bind(attempts)
                    .bind(reason.chars().take(1000).collect::<String>())
                    .bind(dead)
                    .bind(backoff_seconds(attempts) as f64)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(batch.len())
    }

    async fn publish(&self, ev: &PendingEvent) -> Result<(), String> {
        let envelope = EventEnvelope {
            id: ev.id,
            event_type: ev.event_type.clone(),
            source: "commerce-os-api".into(),
            subject: ev.subject.clone(),
            schema_version: ev.schema_version,
            aggregate_id: ev.aggregate_id,
            time: ev.created_at,
            data: ev.payload.clone(),
        };
        let body = serde_json::to_vec(&envelope).map_err(|e| e.to_string())?;
        let mut headers = async_nats::HeaderMap::new();
        headers.insert("Nats-Msg-Id", ev.id.to_string().as_str());
        headers.insert("Content-Type", "application/json");
        let ack = self
            .js
            .publish_with_headers(ev.subject.clone(), headers, body.into())
            .await
            .map_err(|e| e.to_string())?;
        tokio::time::timeout(Duration::from_secs(5), ack)
            .await
            .map_err(|_| "jetstream ack timeout".to_string())?
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::backoff_seconds;

    #[test]
    fn backoff_is_exponential_and_capped() {
        assert_eq!(backoff_seconds(0), 1);
        assert_eq!(backoff_seconds(3), 8);
        assert_eq!(backoff_seconds(20), 300);
    }
}

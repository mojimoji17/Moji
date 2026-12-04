use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

/// A versioned domain event to be written to the transactional outbox.
/// Subject convention: `commerce.<context>.<event>.v<version>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewOutboxEvent {
    pub id: Uuid,
    pub aggregate_type: &'static str,
    pub aggregate_id: Uuid,
    pub event_type: &'static str,
    pub schema_version: i32,
    pub payload: serde_json::Value,
}

impl NewOutboxEvent {
    pub fn new(
        aggregate_type: &'static str,
        aggregate_id: Uuid,
        event_type: &'static str,
        schema_version: i32,
        payload: serde_json::Value,
    ) -> Self {
        Self { id: Uuid::new_v4(), aggregate_type, aggregate_id, event_type, schema_version, payload }
    }

    pub fn subject(&self) -> String {
        format!("commerce.{}.{}.v{}", self.aggregate_type, self.event_type, self.schema_version)
    }
}

/// Envelope published to the broker (CloudEvents-compatible field names).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub event_type: String,
    pub source: String,
    pub subject: String,
    pub schema_version: i32,
    pub aggregate_id: Uuid,
    pub time: DateTime<Utc>,
    pub data: serde_json::Value,
}

/// Inserts the event using the caller's transaction connection.
/// MUST be called inside the same transaction as the state change it describes.
pub async fn enqueue(conn: &mut PgConnection, event: &NewOutboxEvent) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO platform.outbox_events
            (id, aggregate_type, aggregate_id, event_type, schema_version, subject, payload)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(event.id)
    .bind(event.aggregate_type)
    .bind(event.aggregate_id)
    .bind(event.event_type)
    .bind(event.schema_version)
    .bind(event.subject())
    .bind(&event.payload)
    .execute(conn)
    .await?;
    Ok(())
}

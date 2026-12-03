use std::time::Duration;
use tokio::time::sleep;
use tracing::{info, debug};

pub struct OutboxWorkerConfig {
    pub poll_interval: Duration,
    pub batch_size: usize,
}

impl Default for OutboxWorkerConfig {
    fn default() -> Self {
        Self {
            poll_interval: Duration::from_secs(5),
            batch_size: 50,
        }
    }
}

pub struct OutboxWorker {
    config: OutboxWorkerConfig,
}

impl OutboxWorker {
    pub fn new(config: OutboxWorkerConfig) -> Self {
        Self { config }
    }

    pub async fn run_loop(self) {
        info!("Transactional Outbox Worker started. Polling every {:?}", self.config.poll_interval);

        loop {
            // In production with SQLx, this queries:
            // SELECT * FROM outbox_events WHERE status = 'PENDING' ORDER BY created_at ASC LIMIT $1 FOR UPDATE SKIP LOCKED
            // And publishes to NATS JetStream stream 'COMMERCE_EVENTS'
            debug!("Outbox Worker cycle: checking pending events queue...");
            
            sleep(self.config.poll_interval).await;
        }
    }
}

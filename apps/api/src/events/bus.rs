use std::sync::Arc;
use tokio::sync::broadcast;
use tracing::info;
use crate::shared::domain::BaseEvent;

#[derive(Clone)]
pub struct EventBus {
    sender: Arc<broadcast::Sender<BaseEvent>>,
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity);
        Self {
            sender: Arc::new(sender),
        }
    }

    pub fn publish(&self, event: BaseEvent) -> Result<(), &'static str> {
        info!(
            event_type = %event.event_type,
            aggregate_id = %event.aggregate_id,
            "Publishing domain event to bus"
        );
        let _ = self.sender.send(event);
        Ok(())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<BaseEvent> {
        self.sender.subscribe()
    }
}

use chrono::Duration as ChronoDuration;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tracing::{info, warn};

use crate::domains::inventory::service::InventoryService;
use crate::domains::order::service::OrderService;

/// Closes elapsed price locks and returns their stock.
/// 1. Ordering expires its own orders and releases each hold in the same transaction (normal path).
/// 2. Inventory then sweeps any hold still HELD `backstop_grace` after its deadline (defence in depth:
///    a hold can never strand stock, whoever owns it).
pub struct ExpirySweeper {
    pub orders: Arc<OrderService>,
    pub inventory: Arc<InventoryService>,
    pub interval: Duration,
    pub batch: usize,
    pub backstop_grace: ChronoDuration,
}

impl ExpirySweeper {
    pub async fn sweep_once(&self) -> (usize, usize) {
        let orders = self.orders.expire_due(self.batch).await.unwrap_or_else(|e| {
            warn!(error = %e, "order expiry sweep failed");
            0
        });
        let holds = self.inventory.expire_overdue(self.backstop_grace, self.batch).await.unwrap_or_else(|e| {
            warn!(error = %e, "reservation backstop sweep failed");
            0
        });
        if orders > 0 || holds > 0 {
            info!(orders, holds, "expired price locks and released stock");
        }
        (orders, holds)
    }

    pub async fn run(self, mut shutdown: watch::Receiver<bool>) {
        info!(interval = ?self.interval, "expiry sweeper started");
        let mut tick = tokio::time::interval(self.interval);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = tick.tick() => { self.sweep_once().await; }
                _ = shutdown.changed() => { info!("expiry sweeper stopping"); return; }
            }
        }
    }
}

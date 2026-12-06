use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tracing::{info, warn};

use crate::domains::payment::checkout::service::PaymentCheckoutService;

/// Drives every open payment attempt to a terminal state: buyers who paid but never came back from the bank,
/// and verifications deferred because the gateway did not answer. Leases make it safe on several replicas.
pub struct PaymentReconciler {
    pub payments: Arc<PaymentCheckoutService>,
    pub interval: Duration,
    pub batch: usize,
}

impl PaymentReconciler {
    pub async fn run(self, mut shutdown: watch::Receiver<bool>) {
        info!(interval = ?self.interval, "payment reconciler started");
        let mut tick = tokio::time::interval(self.interval);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = tick.tick() => {
                    match self.payments.reconcile_due(self.batch).await {
                        Ok(0) => {}
                        Ok(n) => info!(attempts = n, "payment attempts reconciled"),
                        Err(e) => warn!(error = %e, "payment reconciliation failed"),
                    }
                }
                _ = shutdown.changed() => { info!("payment reconciler stopping"); return; }
            }
        }
    }
}

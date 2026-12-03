use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehavioralSignals {
    pub fulfillment_rate: f64,       // e.g. 98.5%
    pub on_time_delivery_rate: f64,  // e.g. 96.0%
    pub customer_response_hours: f64,// e.g. 0.8 hours
    pub verified_return_rate: f64,   // e.g. 1.1%
    pub price_stability_index: f64,  // e.g. 94.0
    pub dispute_resolution_rate: f64,// e.g. 97.2%
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SellerTrustProfile {
    pub seller_id: Uuid,
    pub business_name: String,
    pub province: String,
    pub verified_since: DateTime<Utc>,
    pub signals: BehavioralSignals,
    pub overall_trust_score: f64,
    pub trust_tier: String,
}

impl SellerTrustProfile {
    pub fn compute_score(signals: &BehavioralSignals) -> f64 {
        let return_penalty = (signals.verified_return_rate * 5.0).min(30.0);
        let base = (signals.fulfillment_rate * 0.25)
            + (signals.on_time_delivery_rate * 0.25)
            + (signals.price_stability_index * 0.20)
            + (signals.dispute_resolution_rate * 0.20)
            + ((10.0 - signals.customer_response_hours.min(10.0)) * 1.0);
        
        let score = (base - return_penalty).clamp(0.0, 100.0);
        (score * 10.0).round() / 10.0
    }
}

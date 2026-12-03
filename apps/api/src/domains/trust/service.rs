use chrono::Utc;
use uuid::Uuid;
use crate::domains::trust::model::*;

pub struct TrustService;

impl TrustService {
    pub fn new() -> Self {
        Self
    }

    pub fn get_seller_trust(&self, seller_id: Uuid) -> SellerTrustProfile {
        let signals = BehavioralSignals {
            fulfillment_rate: 98.4,
            on_time_delivery_rate: 96.2,
            customer_response_hours: 0.5,
            verified_return_rate: 1.1,
            price_stability_index: 93.8,
            dispute_resolution_rate: 98.0,
        };
        let overall_score = SellerTrustProfile::compute_score(&signals);
        let tier = if overall_score >= 90.0 {
            "فروشنده برتر تأییدشده (Tier A)".to_string()
        } else if overall_score >= 75.0 {
            "فروشنده استاندارد (Tier B)".to_string()
        } else {
            "فروشنده تحت نظارت (Tier C)".to_string()
        };

        SellerTrustProfile {
            seller_id,
            business_name: "فروشگاه نمونه بازار امین".to_string(),
            province: "تهران".to_string(),
            verified_since: Utc::now(),
            signals,
            overall_trust_score: overall_score,
            trust_tier: tier,
        }
    }
}

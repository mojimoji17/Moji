use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::shared::types::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NeedCategory {
    StudentStudy,
    DowryPreparation,
    ShopSetup,
    BirthdayGift,
    BabyArrival,
    FreelancerWorkstation,
    HomeOffice,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionCriteria {
    pub max_budget: Money,
    pub primary_need: NeedCategory,
    pub user_context: String,
    pub battery_critical: bool,
    pub camera_critical: bool,
    pub performance_critical: bool,
    pub warranty_preferred: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValueScoreBreakdown {
    pub quality_score: f64,
    pub price_stability_score: f64,
    pub warranty_score: f64,
    pub trust_score: f64,
    pub availability_score: f64,
    pub delivery_time_score: f64,
    pub composite_value_score: f64,
}

impl ValueScoreBreakdown {
    pub fn calculate(
        quality: f64,
        price_stability: f64,
        warranty: f64,
        trust: f64,
        availability: f64,
        delivery: f64,
    ) -> Self {
        // Weighted composite formula for Iranian market conditions
        let composite = (quality * 0.20)
            + (price_stability * 0.20)
            + (warranty * 0.15)
            + (trust * 0.25)
            + (availability * 0.10)
            + (delivery * 0.10);

        Self {
            quality_score: quality,
            price_stability_score: price_stability,
            warranty_score: warranty,
            trust_score: trust,
            availability_score: availability,
            delivery_time_score: delivery,
            composite_value_score: (composite * 10.0).round() / 10.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleItem {
    pub product_id: Uuid,
    pub name: String,
    pub seller_id: Uuid,
    pub seller_name: String,
    pub seller_trust_score: f64,
    pub price: Money,
    pub warranty_info: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolutionBundle {
    pub bundle_id: Uuid,
    pub title: String,
    pub description: String,
    pub total_price: Money,
    pub value_breakdown: ValueScoreBreakdown,
    pub items: Vec<BundleItem>,
    pub decision_rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionEvaluationResult {
    pub evaluation_id: Uuid,
    pub evaluated_at: DateTime<Utc>,
    pub recommended_bundles: Vec<SolutionBundle>,
    pub economic_alternative: Option<SolutionBundle>,
}

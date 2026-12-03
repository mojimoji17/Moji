use serde::{Deserialize, Serialize};
use crate::shared::types::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandedCostCalculationRequest {
    pub item_price: Money,
    pub estimated_shipping: Money,
    pub estimated_delivery_days: u32,
    pub seller_trust_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandedCostBreakdown {
    pub base_price: Money,
    pub shipping_cost: Money,
    pub trust_risk_adjustment: Money,
    pub total_landed_cost: Money,
    pub inflation_trend_30d_pct: f64,
    pub price_surge_risk: String,
}

use crate::domains::budget::model::*;
use crate::shared::types::Money;

pub struct BudgetService;

impl BudgetService {
    pub fn new() -> Self {
        Self
    }

    pub fn calculate_landed_cost(&self, req: LandedCostCalculationRequest) -> LandedCostBreakdown {
        let base = req.item_price.amount_in_tomans;
        let shipping = req.estimated_shipping.amount_in_tomans;
        
        // Lower trust = higher risk buffer for potential delays / return hassle
        let risk_multiplier = if req.seller_trust_score < 80.0 { 0.05 } else { 0.0 };
        let risk_adj = (base as f64 * risk_multiplier) as i64;
        let total = base + shipping + risk_adj;

        LandedCostBreakdown {
            base_price: req.item_price,
            shipping_cost: req.estimated_shipping,
            trust_risk_adjustment: Money::from_tomans(risk_adj),
            total_landed_cost: Money::from_tomans(total),
            inflation_trend_30d_pct: 3.2,
            price_surge_risk: "متوسط (احتمال افزایش قیمت در صورت تعویق خرید)".to_string(),
        }
    }
}

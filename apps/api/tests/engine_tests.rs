#![allow(unused_imports)]
use commerce_api::domains::budget::model::LandedCostCalculationRequest;
use commerce_api::domains::budget::service::BudgetService;
use commerce_api::domains::decision::model::{DecisionCriteria, NeedCategory, ValueScoreBreakdown};
use commerce_api::domains::decision::service::DecisionService;
use commerce_api::domains::trust::model::{BehavioralSignals, SellerTrustProfile};
use commerce_api::domains::trust::service::TrustService;
use commerce_api::shared::types::Money;
use uuid::Uuid;

#[test]
fn test_value_score_weighting() {
    let breakdown = ValueScoreBreakdown::calculate(90.0, 95.0, 85.0, 92.0, 88.0, 90.0);
    assert!(breakdown.composite_value_score >= 85.0);
    assert!(breakdown.composite_value_score <= 95.0);
}

#[test]
fn test_trust_score_penalizes_high_returns() {
    let good_signals = BehavioralSignals {
        fulfillment_rate: 99.0,
        on_time_delivery_rate: 98.0,
        customer_response_hours: 0.5,
        verified_return_rate: 0.8,
        price_stability_index: 95.0,
        dispute_resolution_rate: 99.0,
    };
    let bad_signals = BehavioralSignals {
        fulfillment_rate: 90.0,
        on_time_delivery_rate: 85.0,
        customer_response_hours: 4.0,
        verified_return_rate: 6.5,
        price_stability_index: 70.0,
        dispute_resolution_rate: 80.0,
    };

    let good_score = SellerTrustProfile::compute_score(&good_signals);
    let bad_score = SellerTrustProfile::compute_score(&bad_signals);

    assert!(good_score > 90.0);
    assert!(bad_score < 75.0);
}

#[test]
fn test_decision_service_generates_solution_within_budget() {
    let service = DecisionService::new();
    let criteria = DecisionCriteria {
        max_budget: Money::from_tomans(25_000_000),
        primary_need: NeedCategory::StudentStudy,
        user_context: "دانشجوی نرم‌افزار، باتری مهم، دوربین غیرضروری".to_string(),
        battery_critical: true,
        camera_critical: false,
        performance_critical: true,
        warranty_preferred: true,
    };

    let result = service.evaluate_intent(criteria);
    assert!(!result.recommended_bundles.is_empty());
    let bundle = &result.recommended_bundles[0];
    assert!(bundle.total_price.amount_in_tomans <= 25_000_000);
    assert!(bundle.value_breakdown.composite_value_score > 80.0);
}

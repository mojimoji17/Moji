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

use commerce_api::domains::compatibility::model::{CompatibilityCheckRequest, CompatibilityStatus};
use commerce_api::domains::compatibility::service::CompatibilityService;
use commerce_api::domains::bundle::model::ComposeBundleRequest;
use commerce_api::domains::bundle::service::BundleService;
use commerce_api::domains::knowledge::model::GraphTraversalRequest;
use commerce_api::domains::knowledge::service::KnowledgeService;

#[test]
fn test_compatibility_evaluation() {
    let service = CompatibilityService::new();
    let req = CompatibilityCheckRequest {
        item_ids: vec![Uuid::new_v4(), Uuid::new_v4()],
        item_categories: vec!["Laptop".to_string(), "ChargerGaN".to_string()],
        context_constraints: Some("USB-C 65W PD".to_string()),
    };

    let report = service.evaluate_compatibility(&req);
    assert_eq!(report.overall_status, CompatibilityStatus::FullyCompatible);
    assert!(report.compatibility_score >= 95.0);
    assert_eq!(report.audit_points.len(), 3);
}

#[test]
fn test_bundle_composition_synergy_and_savings() {
    let service = BundleService::new();
    let req = ComposeBundleRequest {
        need_category: NeedCategory::StudentStudy,
        budget_tomans: 28_000_000,
        user_context: "دانشجو با اولویت باتری و جابجایی".to_string(),
    };

    let proposal = service.compose_bundle(&req);
    assert!(!proposal.items.is_empty());
    assert!(proposal.synergy.net_savings.amount_in_tomans > 0);
    assert!(proposal.net_landed_price.amount_in_tomans < proposal.gross_price.amount_in_tomans);
    assert!(proposal.compatibility_score >= 90.0);
}

#[test]
fn test_knowledge_graph_traversal() {
    let service = KnowledgeService::new();
    let req = GraphTraversalRequest {
        need_key: "StudentStudy".to_string(),
        context_tags: vec!["mobility".to_string(), "long_battery".to_string()],
    };

    let res = service.traverse(&req);
    assert!(!res.detected_paths.is_empty());
    assert_eq!(res.detected_paths[0].required_attributes.len(), 3);
}

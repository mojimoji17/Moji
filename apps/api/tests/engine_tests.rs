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

use commerce_api::domains::ai_orchestrator::model::{NaturalIntentRequest, PriorityLevel};
use commerce_api::domains::ai_orchestrator::service::AiOrchestratorService;
use commerce_api::domains::order::model::CreateOrderCommand;
use commerce_api::domains::order::service::OrderService;

#[test]
fn test_ai_orchestrator_scenario_intent_extraction() {
    let service = AiOrchestratorService::new();
    let prompt = "دانشجو هستم. بودجه ۲۰ میلیون. دوربین مهم نیست. باتری مهم است.";
    let req = NaturalIntentRequest {
        raw_prompt: prompt.to_string(),
        user_hint_category: None,
    };

    let structured = service.parse_intent(&req);

    assert_eq!(structured.recognized_persona.as_deref(), Some("دانشجو / پژوهشگر دانشگاهی"));
    assert_eq!(structured.extracted_budget.map(|b| b.amount_in_tomans), Some(20_000_000));
    
    // Check positive priority for battery
    let battery_priority = structured.positive_priorities.iter().find(|p| p.attribute.contains("باتری"));
    assert!(battery_priority.is_some());
    assert_eq!(battery_priority.unwrap().importance, PriorityLevel::Critical);

    // Check negative priority for camera
    let camera_priority = structured.negative_priorities.iter().find(|p| p.attribute.contains("دوربین"));
    assert!(camera_priority.is_some());
    assert_eq!(camera_priority.unwrap().importance, PriorityLevel::Unimportant);
    assert!(camera_priority.unwrap().negated);
}

#[test]
fn test_order_creation_with_price_lock_and_idempotency() {
    let service = OrderService::new();
    let idempotency_key = format!("IDEM-TEST-{}", Uuid::new_v4());

    let cmd = CreateOrderCommand {
        solution_bundle_id: Uuid::new_v4(),
        customer_phone: "09121112233".to_string(),
        customer_province: "تهران".to_string(),
        customer_city: "تهران".to_string(),
        delivery_address: "خیابان ولیعصر، پلاک ۱".to_string(),
        idempotency_key: idempotency_key.clone(),
    };

    // First call: order created
    let res1 = service.place_solution_order(&cmd).expect("Should succeed");
    assert_eq!(res1.order.idempotency_key, idempotency_key);
    assert_eq!(res1.outbox_status, "QUEUED_FOR_NATS_JETSTREAM");
    assert!(res1.order.price_lock.guaranteed_total_tomans > 0);

    // Second call with same idempotency key: returns identical order
    let res2 = service.place_solution_order(&cmd).expect("Should succeed on replay");
    assert_eq!(res1.order.id, res2.order.id);
    assert_eq!(res1.outbox_event_id, res2.outbox_event_id);
}

use commerce_api::domains::project::model::{CreateProjectCommand, AddStageCommand, AddProjectItemCommand, ProjectCategory, ItemPriority, InflationRisk};
use commerce_api::domains::project::service::ProjectService;
use commerce_api::domains::seller_ingestion::model::{IngestSellerPayload, IngestionSourceType};
use commerce_api::domains::seller_ingestion::service::SellerIngestionService;
use commerce_api::domains::payment::model::{InitiateEscrowCommand, InstallmentSimulationRequest, EscrowStatus};
use commerce_api::domains::payment::service::PaymentService;

#[test]
fn test_project_commerce_creation_and_inflation_hedging() {
    let service = ProjectService::new();
    let cmd = CreateProjectCommand {
        title: "پروژه راه‌اندازی کافه کتاب دانشجویی".to_string(),
        description: "تأمین دستگاه اسپرسو صنعتی، آسیاب قهوه، دکوراسیون و سیستم مدیریت فروش".to_string(),
        category: ProjectCategory::ShopEquipment,
        total_budget_tomans: 150_000_000,
    };

    let project = service.create_project(cmd);
    assert_eq!(project.stages.len(), 1);

    // Add high inflation risk item (imported espresso machine)
    let item_cmd = AddProjectItemCommand {
        project_id: project.id,
        stage_id: project.stages[0].id,
        name: "دستگاه اسپرسوساز دوگروپ صنعتی ایتالیایی".to_string(),
        description: "دستگاه نیمه‌اتوماتیک وارداتی حساس به نرخ درهم".to_string(),
        estimated_cost_tomans: 85_000_000,
        priority: ItemPriority::Essential,
        inflation_risk: InflationRisk::High,
    };

    let item = service.add_item(item_cmd).expect("Should add item");
    assert_eq!(item.inflation_risk, InflationRisk::High);

    // Analyze inflation hedging
    let report = service.analyze_inflation_hedging(project.id).expect("Should analyze");
    assert_eq!(report.high_risk_items_count, 1);
    assert!(report.projected_monthly_inflation_impact_tomans > 0);
    assert!(report.strategic_advice.contains("خرید یا قفل قیمت"));
}

#[test]
fn test_seller_ingestion_normalization_pipeline() {
    let service = SellerIngestionService::new();
    let raw_feed = r#"
گوشی سامسونگ گلکسی A54 5G، ۲۲،۵۰۰،۰۰۰ تومان، موجود ۵ عدد، گارانتی ۱۸ ماهه داریا همراه
ماشین لباسشویی پاکشوما ۹ کیلویی - 38 میلیون - موجود 2 عدد - گارانتی ۲۴ ماهه انتخاب
لپ‌تاپ لنوو ThinkPad E14 | 450,000,000 ریال | 1 | گارانتی سازگار ارقام
"#;

    let payload = IngestSellerPayload {
        seller_id: Uuid::new_v4(),
        source_type: IngestionSourceType::TelegramCatalogText,
        raw_content: raw_feed.to_string(),
    };

    let summary = service.normalize_feed(payload);
    assert_eq!(summary.successfully_normalized, 3);

    // Item 1: Persian currency string "۲۲،۵۰۰،۰۰۰ تومان"
    let item1 = &summary.items[0];
    assert_eq!(item1.standardized_price_tomans, 22_500_000);
    assert!(item1.detected_warranty.contains("گارانتی ۱۸ ماهه"));
    assert!(item1.confidence_score >= 0.85);

    // Item 2: "38 میلیون" -> 38,000,000 Tomans
    let item2 = &summary.items[1];
    assert_eq!(item2.standardized_price_tomans, 38_000_000);

    // Item 3: "450,000,000 ریال" -> 45,000,000 Tomans
    let item3 = &summary.items[2];
    assert_eq!(item3.standardized_price_tomans, 45_000_000);
}

#[test]
fn test_escrow_initiation_and_idempotency() {
    let service = PaymentService::new();
    let idemp_key = format!("ESCROW-KEY-{}", Uuid::new_v4());

    let cmd = InitiateEscrowCommand {
        order_id: Uuid::new_v4(),
        buyer_phone: "09351234567".to_string(),
        seller_id: Uuid::new_v4(),
        amount_tomans: 42_000_000,
        idempotency_key: idemp_key.clone(),
    };

    let escrow1 = service.initiate_escrow(cmd.clone()).expect("Should succeed");
    assert_eq!(escrow1.status, EscrowStatus::FundsHeldInEscrow);
    assert_eq!(escrow1.inspection_deadline_hours, 48);

    // Replay idempotency
    let escrow2 = service.initiate_escrow(cmd).expect("Should return existing");
    assert_eq!(escrow1.id, escrow2.id);
}

#[test]
fn test_installment_plan_simulation() {
    let service = PaymentService::new();
    let req = InstallmentSimulationRequest {
        principal_amount_tomans: 60_000_000,
    };

    let simulation = service.simulate_installments(req);
    assert_eq!(simulation.tiers.len(), 4);

    // Check 12-month tier
    let tier12 = simulation.tiers.iter().find(|t| t.tenure_months == 12).unwrap();
    assert_eq!(tier12.down_payment_percentage, 30.0);
    assert_eq!(tier12.down_payment_amount.amount_in_tomans, 18_000_000);
    assert!(tier12.monthly_installment_amount.amount_in_tomans > 0);
    assert!(tier12.collateral_type.contains("چک صیادی"));
}

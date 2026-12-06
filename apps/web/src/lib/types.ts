import { z } from "zod";

export const MoneySchema = z.object({
  amount_in_tomans: z.number(),
});
export type Money = z.infer<typeof MoneySchema>;

export const NeedCategorySchema = z.enum([
  "StudentStudy",
  "DowryPreparation",
  "ShopSetup",
  "BirthdayGift",
  "BabyArrival",
  "FreelancerWorkstation",
  "HomeOffice",
]);
export type NeedCategory = z.infer<typeof NeedCategorySchema>;

export const ValueScoreBreakdownSchema = z.object({
  quality_score: z.number(),
  price_stability_score: z.number(),
  warranty_score: z.number(),
  trust_score: z.number(),
  availability_score: z.number(),
  delivery_time_score: z.number(),
  composite_value_score: z.number(),
});
export type ValueScoreBreakdown = z.infer<typeof ValueScoreBreakdownSchema>;

export const BundleItemSchema = z.object({
  product_id: z.string(),
  name: z.string(),
  seller_id: z.string(),
  seller_name: z.string(),
  seller_trust_score: z.number(),
  price: MoneySchema,
  warranty_info: z.string(),
});
export type BundleItem = z.infer<typeof BundleItemSchema>;

export const SolutionBundleSchema = z.object({
  bundle_id: z.string(),
  title: z.string(),
  description: z.string(),
  total_price: MoneySchema,
  value_breakdown: ValueScoreBreakdownSchema,
  items: z.array(BundleItemSchema),
  decision_rationale: z.string(),
});
export type SolutionBundle = z.infer<typeof SolutionBundleSchema>;

export const DecisionEvaluationResultSchema = z.object({
  evaluation_id: z.string(),
  evaluated_at: z.string(),
  recommended_bundles: z.array(SolutionBundleSchema),
  economic_alternative: SolutionBundleSchema.optional(),
});
export type DecisionEvaluationResult = z.infer<typeof DecisionEvaluationResultSchema>;

export const SellerTrustProfileSchema = z.object({
  seller_id: z.string(),
  business_name: z.string(),
  province: z.string(),
  verified_since: z.string(),
  signals: z.object({
    fulfillment_rate: z.number(),
    on_time_delivery_rate: z.number(),
    customer_response_hours: z.number(),
    verified_return_rate: z.number(),
    price_stability_index: z.number(),
    dispute_resolution_rate: z.number(),
  }),
  overall_trust_score: z.number(),
  trust_tier: z.string(),
});
export type SellerTrustProfile = z.infer<typeof SellerTrustProfileSchema>;

export const CompatibilityAuditPointSchema = z.object({
  aspect: z.string(),
  passed: z.boolean(),
  description: z.string(),
});
export type CompatibilityAuditPoint = z.infer<typeof CompatibilityAuditPointSchema>;

export const CompatibilityReportSchema = z.object({
  overall_status: z.enum(["FullyCompatible", "RequiresAdapter", "PotentialConflict", "Incompatible"]),
  compatibility_score: z.number(),
  audit_points: z.array(CompatibilityAuditPointSchema),
  synergy_notes: z.array(z.string()),
});
export type CompatibilityReport = z.infer<typeof CompatibilityReportSchema>;

export const BundleSynergySchema = z.object({
  combined_shipping_savings: MoneySchema,
  bundle_discount: MoneySchema,
  net_savings: MoneySchema,
});
export type BundleSynergy = z.infer<typeof BundleSynergySchema>;

export const BundleProposalSchema = z.object({
  bundle_id: z.string(),
  title: z.string(),
  need_category: NeedCategorySchema,
  items: z.array(
    z.object({
      item_id: z.string(),
      title: z.string(),
      role: z.enum(["AnchorProduct", "EssentialAccessory", "ExtendedWarranty", "SetupService"]),
      seller_id: z.string(),
      seller_name: z.string(),
      unit_price: MoneySchema,
      warranty_provider: z.string(),
    })
  ),
  gross_price: MoneySchema,
  synergy: BundleSynergySchema,
  net_landed_price: MoneySchema,
  composite_value_score: z.number(),
  compatibility_score: z.number(),
});
export type BundleProposal = z.infer<typeof BundleProposalSchema>;

// AI Orchestrator Types
export const ExtractedPrioritySchema = z.object({
  attribute: z.string(),
  importance: z.enum(["CRITICAL", "HIGH", "MEDIUM", "LOW", "UNIMPORTANT"]),
  negated: z.boolean(),
  rationale: z.string(),
});
export type ExtractedPriority = z.infer<typeof ExtractedPrioritySchema>;

export const StructuredIntentSchema = z.object({
  session_id: z.string(),
  recognized_persona: z.string().nullable(),
  primary_need_category: z.string(),
  extracted_budget: MoneySchema.nullable(),
  positive_priorities: z.array(ExtractedPrioritySchema),
  negative_priorities: z.array(ExtractedPrioritySchema),
  key_context_tags: z.array(z.string()),
  recommended_search_strategy: z.string(),
});
export type StructuredIntent = z.infer<typeof StructuredIntentSchema>;

// Order & Price Lock Types (persistent ordering API, v1)
export const PriceLockSchema = z.object({
  locked_at: z.string(),
  expires_at: z.string(),
  policy: z.string(),
});
export type PriceLock = z.infer<typeof PriceLockSchema>;

export const OrderLineSchema = z.object({
  line_no: z.number(),
  offer_id: z.string().uuid(),
  product_id: z.string().uuid(),
  seller_id: z.string().uuid(),
  title: z.string(),
  unit_price_tomans: z.number(),
  quantity: z.number(),
  line_total_tomans: z.number(),
});
export type OrderLine = z.infer<typeof OrderLineSchema>;

export const OrderSchema = z.object({
  id: z.string().uuid(),
  status: z.string(),
  customer_phone: z.string(),
  shipping: z.object({ province: z.string(), city: z.string(), address: z.string() }),
  lines: z.array(OrderLineSchema),
  subtotal_tomans: z.number(),
  total_tomans: z.number(),
  price_lock: PriceLockSchema,
  reservation_id: z.string().uuid().nullable().optional(),
  created_at: z.string(),
});
export type Order = z.infer<typeof OrderSchema>;

export const OrderCreationResultSchema = z.object({
  order: OrderSchema,
  event_id: z.string().uuid(),
});
export type OrderCreationResult = z.infer<typeof OrderCreationResultSchema>;

// Card payments (redirect gateway, server-verified; ADR-0006)
export const PaymentInitiatedSchema = z.object({
  attempt_id: z.string().uuid(),
  order_id: z.string().uuid(),
  provider: z.string(),
  redirect_url: z.string().url(),
  amount_tomans: z.number(),
  window_ends_at: z.string(),
});
export type PaymentInitiated = z.infer<typeof PaymentInitiatedSchema>;

export const PaymentStatusSchema = z.enum([
  "PENDING",
  "VERIFYING",
  "CAPTURED",
  "REFUND_REQUIRED",
  "NOT_VERIFIED",
  "FAILED",
  "EXPIRED",
]);
export type PaymentStatus = z.infer<typeof PaymentStatusSchema>;

export const PaymentResultSchema = z.object({
  attempt_id: z.string().uuid(),
  order_id: z.string().uuid(),
  status: PaymentStatusSchema,
  amount_tomans: z.number(),
  ref_id: z.string().nullable().optional(),
  card_pan_masked: z.string().nullable().optional(),
  message: z.string(),
});
export type PaymentResult = z.infer<typeof PaymentResultSchema>;

export const ProblemDetailsSchema = z.object({
  type: z.string().optional(),
  status: z.number(),
  title: z.string(),
  detail: z.string(),
});
export type ProblemDetails = z.infer<typeof ProblemDetailsSchema>;

// Project Commerce Types (Phase 2)
export const ProjectCategorySchema = z.enum([
  "DOWRY_PREPARATION",
  "OFFICE_SETUP",
  "SHOP_EQUIPMENT",
  "BABY_NURSERY",
  "TECH_WORKSTATION",
  "GENERAL_PROJECT",
]);
export type ProjectCategory = z.infer<typeof ProjectCategorySchema>;

export const ProjectItemSchema = z.object({
  id: z.string(),
  stage_id: z.string(),
  name: z.string(),
  description: z.string(),
  estimated_cost: MoneySchema,
  priority: z.enum(["ESSENTIAL", "RECOMMENDED", "OPTIONAL"]),
  is_purchased: z.boolean(),
  inflation_risk: z.enum(["HIGH", "MEDIUM", "LOW"]),
  purchase_priority_reason: z.string(),
});
export type ProjectItem = z.infer<typeof ProjectItemSchema>;

export const ProjectStageSchema = z.object({
  id: z.string(),
  project_id: z.string(),
  stage_order: z.number(),
  title: z.string(),
  target_completion_days: z.number(),
  allocated_budget: MoneySchema,
  items: z.array(ProjectItemSchema),
});
export type ProjectStage = z.infer<typeof ProjectStageSchema>;

export const CommerceProjectSchema = z.object({
  id: z.string(),
  title: z.string(),
  description: z.string(),
  category: ProjectCategorySchema,
  customer_id: z.string().nullable().optional(),
  total_target_budget: MoneySchema,
  spent_budget: MoneySchema,
  status: z.enum(["PLANNING", "ACTIVE", "PARTIALLY_FULFILLED", "COMPLETED", "ARCHIVED"]),
  stages: z.array(ProjectStageSchema),
  completion_percentage: z.number(),
  created_at: z.string(),
  updated_at: z.string(),
});
export type CommerceProject = z.infer<typeof CommerceProjectSchema>;

export const InflationHedgingReportSchema = z.object({
  project_id: z.string(),
  total_items_count: z.number(),
  high_risk_items_count: z.number(),
  projected_monthly_inflation_impact_tomans: z.number(),
  recommended_urgent_acquisitions: z.array(z.string()),
  strategic_advice: z.string(),
});
export type InflationHedgingReport = z.infer<typeof InflationHedgingReportSchema>;

// Seller Ingestion Types (Phase 2)
export const NormalizedProductItemSchema = z.object({
  id: z.string(),
  raw_line: z.string(),
  title: z.string(),
  recognized_category: z.string(),
  standardized_price_tomans: z.number(),
  recognized_currency: z.string(),
  available_quantity: z.number(),
  detected_warranty: z.string(),
  confidence_score: z.number(),
  validation_warnings: z.array(z.string()),
});
export type NormalizedProductItem = z.infer<typeof NormalizedProductItemSchema>;

export const IngestionBatchSummarySchema = z.object({
  batch_id: z.string(),
  seller_id: z.string(),
  source_type: z.string(),
  total_raw_lines_detected: z.number(),
  successfully_normalized: z.number(),
  items: z.array(NormalizedProductItemSchema),
  trust_impact_note: z.string(),
  processed_at: z.string(),
});
export type IngestionBatchSummary = z.infer<typeof IngestionBatchSummarySchema>;

// Payment & Installment Simulation Types (Phase 2)
export const InstallmentTenureTierSchema = z.object({
  tenure_months: z.number(),
  down_payment_percentage: z.number(),
  down_payment_amount: MoneySchema,
  monthly_installment_amount: MoneySchema,
  platform_service_fee_pct: z.number(),
  total_repayable_amount: MoneySchema,
  collateral_type: z.string(),
  approval_time_minutes: z.number(),
});
export type InstallmentTenureTier = z.infer<typeof InstallmentTenureTierSchema>;

export const InstallmentSimulationResponseSchema = z.object({
  principal_amount: MoneySchema,
  tiers: z.array(InstallmentTenureTierSchema),
  anti_usury_guarantee: z.string(),
  decentralized_credit_provider: z.string(),
});
export type InstallmentSimulationResponse = z.infer<typeof InstallmentSimulationResponseSchema>;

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

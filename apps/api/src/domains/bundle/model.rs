use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::domains::decision::model::NeedCategory;
use crate::shared::types::Money;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BundleItemRole {
    AnchorProduct,      // کالا و پایه اصلی راه‌حل
    EssentialAccessory, // اکسسوری حیاتی بدون نیاز به خرید مجدد
    ExtendedWarranty,   // پوشش گارانتی و ضمانت اصالت
    SetupService,       // خدمات نصب، کانفیگ اولیه یا آموزش
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleItemDetail {
    pub item_id: Uuid,
    pub title: String,
    pub role: BundleItemRole,
    pub seller_id: Uuid,
    pub seller_name: String,
    pub unit_price: Money,
    pub warranty_provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleSynergy {
    pub combined_shipping_savings: Money,
    pub bundle_discount: Money,
    pub net_savings: Money,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleProposal {
    pub bundle_id: Uuid,
    pub title: String,
    pub need_category: NeedCategory,
    pub items: Vec<BundleItemDetail>,
    pub gross_price: Money,
    pub synergy: BundleSynergy,
    pub net_landed_price: Money,
    pub composite_value_score: f64,
    pub compatibility_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComposeBundleRequest {
    pub need_category: NeedCategory,
    pub budget_tomans: i64,
    pub user_context: String,
}

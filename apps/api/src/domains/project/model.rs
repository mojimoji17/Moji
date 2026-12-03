use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::shared::types::Money;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectCategory {
    DowryPreparation,      // جهیزیه
    OfficeSetup,           // تجهیز دفتر کار / استارتاپ
    ShopEquipment,         // تجهیز مغازه و فروشگاه
    BabyNursery,           // سیسمونی نوزاد
    TechWorkstation,       // سیستم تخصصی و تولید محتوا
    GeneralProject,        // سایر پروژه‌های چندمرحله‌ای
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectStatus {
    Planning,
    Active,
    PartiallyFulfilled,
    Completed,
    Archived,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ItemPriority {
    Essential,
    Recommended,
    Optional,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InflationRisk {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectItem {
    pub id: Uuid,
    pub stage_id: Uuid,
    pub name: String,
    pub description: String,
    pub estimated_cost: Money,
    pub priority: ItemPriority,
    pub is_purchased: bool,
    pub inflation_risk: InflationRisk,
    pub purchase_priority_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectStage {
    pub id: Uuid,
    pub project_id: Uuid,
    pub stage_order: u32,
    pub title: String,
    pub target_completion_days: u32,
    pub allocated_budget: Money,
    pub items: Vec<ProjectItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommerceProject {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub category: ProjectCategory,
    pub customer_id: Option<Uuid>,
    pub total_target_budget: Money,
    pub spent_budget: Money,
    pub status: ProjectStatus,
    pub stages: Vec<ProjectStage>,
    pub completion_percentage: f32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectCommand {
    pub title: String,
    pub description: String,
    pub category: ProjectCategory,
    pub total_budget_tomans: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddStageCommand {
    pub project_id: Uuid,
    pub title: String,
    pub stage_order: u32,
    pub target_completion_days: u32,
    pub allocated_budget_tomans: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddProjectItemCommand {
    pub project_id: Uuid,
    pub stage_id: Uuid,
    pub name: String,
    pub description: String,
    pub estimated_cost_tomans: i64,
    pub priority: ItemPriority,
    pub inflation_risk: InflationRisk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InflationHedgingReport {
    pub project_id: Uuid,
    pub total_items_count: usize,
    pub high_risk_items_count: usize,
    pub projected_monthly_inflation_impact_tomans: i64,
    pub recommended_urgent_acquisitions: Vec<String>,
    pub strategic_advice: String,
}

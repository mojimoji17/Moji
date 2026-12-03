use std::collections::HashMap;
use std::sync::RwLock;
use chrono::Utc;
use uuid::Uuid;
use crate::error::AppError;
use crate::shared::types::Money;
use super::model::*;

pub struct ProjectService {
    projects: RwLock<HashMap<Uuid, CommerceProject>>,
}

impl ProjectService {
    pub fn new() -> Self {
        let service = Self {
            projects: RwLock::new(HashMap::new()),
        };
        service.seed_defaults();
        service
    }

    fn seed_defaults(&self) {
        let dowry_id = Uuid::parse_str("d0000000-0000-0000-0000-000000000001").unwrap();
        let stage1_id = Uuid::parse_str("d0000000-0000-0000-0001-000000000001").unwrap();
        let stage2_id = Uuid::parse_str("d0000000-0000-0000-0001-000000000002").unwrap();

        let dowry_project = CommerceProject {
            id: dowry_id,
            title: "پروژه جهیزیه کامل و هوشمند عروس".to_string(),
            description: "برنامه خرید چندمرحله‌ای لوازم خانگی اساسی و خرد با مدیریت ریسک تورم و تست اصالت کالا".to_string(),
            category: ProjectCategory::DowryPreparation,
            customer_id: None,
            total_target_budget: Money::from_tomans(350_000_000),
            spent_budget: Money::from_tomans(120_000_000),
            status: ProjectStatus::Active,
            completion_percentage: 34.2,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            stages: vec![
                ProjectStage {
                    id: stage1_id,
                    project_id: dowry_id,
                    stage_order: 1,
                    title: "فاز ۱: لوازم برقی سنگین (ارزبر و حساس به نوسان دلار)".to_string(),
                    target_completion_days: 15,
                    allocated_budget: Money::from_tomans(220_000_000),
                    items: vec![
                        ProjectItem {
                            id: Uuid::new_v4(),
                            stage_id: stage1_id,
                            name: "یخچال فریزر دوقلو ایرانی با موتور اینورتر".to_string(),
                            description: "موتور کم‌مصرف، گارانتی ۲۴ ماهه انتخاب سرویس".to_string(),
                            estimated_cost: Money::from_tomans(65_000_000),
                            priority: ItemPriority::Essential,
                            is_purchased: true,
                            inflation_risk: InflationRisk::High,
                            purchase_priority_reason: "خریداری شده با تثبیت قیمت قبلی".to_string(),
                        },
                        ProjectItem {
                            id: Uuid::new_v4(),
                            stage_id: stage1_id,
                            name: "ماشین لباسشویی ۹ کیلویی بخارشوردار".to_string(),
                            description: "رتبه مصرف A+++، برنامه ضدچروک".to_string(),
                            estimated_cost: Money::from_tomans(38_000_000),
                            priority: ItemPriority::Essential,
                            is_purchased: false,
                            inflation_risk: InflationRisk::High,
                            purchase_priority_reason: "پیش‌بینی رشد ۵ تا ۸ درصدی در ماه آینده بر پایه داده تاریخی نرخ ارز".to_string(),
                        },
                    ],
                },
                ProjectStage {
                    id: stage2_id,
                    project_id: dowry_id,
                    stage_order: 2,
                    title: "فاز ۲: خردریز و ملزومات آشپزخانه و پذیرایی".to_string(),
                    target_completion_days: 45,
                    allocated_budget: Money::from_tomans(130_000_000),
                    items: vec![
                        ProjectItem {
                            id: Uuid::new_v4(),
                            stage_id: stage2_id,
                            name: "سرویس چینی زرین ۹۸ پارچه صادراتی".to_string(),
                            description: "قالب شهرزاد، طلادار درجه عالی".to_string(),
                            estimated_cost: Money::from_tomans(18_500_000),
                            priority: ItemPriority::Recommended,
                            is_purchased: false,
                            inflation_risk: InflationRisk::Medium,
                            purchase_priority_reason: "تولید داخلی با ثبات قیمتی نسبی در بازه فصلی".to_string(),
                        },
                    ],
                },
            ],
        };

        let office_id = Uuid::parse_str("d0000000-0000-0000-0000-000000000002").unwrap();
        let office_stage1 = Uuid::parse_str("d0000000-0000-0000-0002-000000000001").unwrap();
        let office_project = CommerceProject {
            id: office_id,
            title: "تجهیز زیرساخت دفتر کار استارتاپ ۳ نفره".to_string(),
            description: "تأمین سیستم‌های برنامه‌نویسی، صندلی ارگونومیک، مانیتور و شبکه در بازه ۴۰ روزه".to_string(),
            category: ProjectCategory::OfficeSetup,
            customer_id: None,
            total_target_budget: Money::from_tomans(180_000_000),
            spent_budget: Money::from_tomans(0),
            status: ProjectStatus::Planning,
            completion_percentage: 0.0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            stages: vec![
                ProjectStage {
                    id: office_stage1,
                    project_id: office_id,
                    stage_order: 1,
                    title: "زیرساخت ایستگاه کاری و سرور لبه".to_string(),
                    target_completion_days: 20,
                    allocated_budget: Money::from_tomans(120_000_000),
                    items: vec![
                        ProjectItem {
                            id: Uuid::new_v4(),
                            stage_id: office_stage1,
                            name: "۳ دستگاه کیس مهندسی Core i7 با رم ۳۲ گیگابایت".to_string(),
                            description: "سازگار با پردازش داده محلی و کامپایل کد سنگین".to_string(),
                            estimated_cost: Money::from_tomans(105_000_000),
                            priority: ItemPriority::Essential,
                            is_purchased: false,
                            inflation_risk: InflationRisk::High,
                            purchase_priority_reason: "قطعات وارداتی آی‌تی؛ ریسک افزایش قیمت بالا در صورت تاخیر بیش از ۱۵ روز".to_string(),
                        },
                    ],
                },
            ],
        };

        let mut lock = self.projects.write().unwrap();
        lock.insert(dowry_id, dowry_project);
        lock.insert(office_id, office_project);
    }

    pub fn list_projects(&self) -> Vec<CommerceProject> {
        let lock = self.projects.read().unwrap();
        let mut list: Vec<CommerceProject> = lock.values().cloned().collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    pub fn get_project(&self, id: Uuid) -> Option<CommerceProject> {
        let lock = self.projects.read().unwrap();
        lock.get(&id).cloned()
    }

    pub fn create_project(&self, cmd: CreateProjectCommand) -> CommerceProject {
        let new_id = Uuid::new_v4();
        let default_stage_id = Uuid::new_v4();

        let initial_stage = ProjectStage {
            id: default_stage_id,
            project_id: new_id,
            stage_order: 1,
            title: "فاز ۱: اقلام زیربنایی و اساسی".to_string(),
            target_completion_days: 30,
            allocated_budget: Money::from_tomans(cmd.total_budget_tomans),
            items: Vec::new(),
        };

        let project = CommerceProject {
            id: new_id,
            title: cmd.title,
            description: cmd.description,
            category: cmd.category,
            customer_id: None,
            total_target_budget: Money::from_tomans(cmd.total_budget_tomans),
            spent_budget: Money::from_tomans(0),
            status: ProjectStatus::Planning,
            stages: vec![initial_stage],
            completion_percentage: 0.0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let mut lock = self.projects.write().unwrap();
        lock.insert(new_id, project.clone());
        project
    }

    pub fn add_stage(&self, cmd: AddStageCommand) -> Result<ProjectStage, AppError> {
        let mut lock = self.projects.write().unwrap();
        let project = lock.get_mut(&cmd.project_id).ok_or_else(|| {
            AppError::NotFound(format!("Project {} not found", cmd.project_id))
        })?;

        let stage_id = Uuid::new_v4();
        let stage = ProjectStage {
            id: stage_id,
            project_id: cmd.project_id,
            stage_order: cmd.stage_order,
            title: cmd.title,
            target_completion_days: cmd.target_completion_days,
            allocated_budget: Money::from_tomans(cmd.allocated_budget_tomans),
            items: Vec::new(),
        };

        project.stages.push(stage.clone());
        project.updated_at = Utc::now();
        Ok(stage)
    }

    pub fn add_item(&self, cmd: AddProjectItemCommand) -> Result<ProjectItem, AppError> {
        let mut lock = self.projects.write().unwrap();
        let project = lock.get_mut(&cmd.project_id).ok_or_else(|| {
            AppError::NotFound(format!("Project {} not found", cmd.project_id))
        })?;

        let stage = project.stages.iter_mut().find(|s| s.id == cmd.stage_id).ok_or_else(|| {
            AppError::NotFound(format!("Stage {} not found in project", cmd.stage_id))
        })?;

        let reason = match cmd.inflation_risk {
            InflationRisk::High => "کالای متأثر از تغییرات لحظه‌ای ارز؛ اولویت خرید بالا قبل از تعدیل هفتگی قیمت".to_string(),
            InflationRisk::Medium => "کالای با شیب تورمی متعادل؛ برنامه‌ریزی خرید در مهلت ۳۰ روزه".to_string(),
            InflationRisk::Low => "کالای با ثبات قیمتی پایدار و ساختار توزیع رسمی بدون نوسان ناگهانی".to_string(),
        };

        let item = ProjectItem {
            id: Uuid::new_v4(),
            stage_id: cmd.stage_id,
            name: cmd.name,
            description: cmd.description,
            estimated_cost: Money::from_tomans(cmd.estimated_cost_tomans),
            priority: cmd.priority,
            is_purchased: false,
            inflation_risk: cmd.inflation_risk,
            purchase_priority_reason: reason,
        };

        stage.items.push(item.clone());
        project.updated_at = Utc::now();
        Ok(item)
    }

    pub fn analyze_inflation_hedging(&self, project_id: Uuid) -> Result<InflationHedgingReport, AppError> {
        let lock = self.projects.read().unwrap();
        let project = lock.get(&project_id).ok_or_else(|| {
            AppError::NotFound(format!("Project {} not found", project_id))
        })?;

        let mut total_items = 0;
        let mut high_risk_items = 0;
        let mut unpurchased_high_risk_tomans: i64 = 0;
        let mut urgent_acquisitions = Vec::new();

        for stage in &project.stages {
            for item in &stage.items {
                total_items += 1;
                if !item.is_purchased && item.inflation_risk == InflationRisk::High {
                    high_risk_items += 1;
                    unpurchased_high_risk_tomans += item.estimated_cost.amount_in_tomans;
                    urgent_acquisitions.push(format!("{} (ارزش تخمینی: {} تومان)", item.name, item.estimated_cost.amount_in_tomans));
                }
            }
        }

        // Expected 6% monthly drift in high risk import/tech baskets
        let projected_impact = (unpurchased_high_risk_tomans as f64 * 0.065) as i64;

        let advice = if high_risk_items > 0 {
            format!(
                "در سبد پروژه شما، {} قلم کالای ارزبَر شناسایی شد. با خرید یا قفل قیمت این اقلام در ۱۵ روز آینده، از افزایش احتمالی حدود {} تومان جلوگیری می‌شود.",
                high_risk_items, projected_impact
            )
        } else {
            "اقلام باقیمانده پروژه دارای ثبات قیمت پایدار هستند و نیازی به شتابزدگی در خرید نیست.".to_string()
        };

        Ok(InflationHedgingReport {
            project_id,
            total_items_count: total_items,
            high_risk_items_count: high_risk_items,
            projected_monthly_inflation_impact_tomans: projected_impact,
            recommended_urgent_acquisitions: urgent_acquisitions,
            strategic_advice: advice,
        })
    }
}

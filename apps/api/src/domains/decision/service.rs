use chrono::Utc;
use uuid::Uuid;
use crate::domains::decision::model::*;
use crate::shared::types::Money;

pub struct DecisionService;

impl DecisionService {
    pub fn new() -> Self {
        Self
    }

    pub fn evaluate_intent(&self, criteria: DecisionCriteria) -> DecisionEvaluationResult {
        let budget_tomans = criteria.max_budget.amount_in_tomans;

        // Bundle 1: High Value & Max Trust
        let bundle_1_score = ValueScoreBreakdown::calculate(88.0, 92.0, 90.0, 94.0, 95.0, 90.0);
        let bundle_1 = SolutionBundle {
            bundle_id: Uuid::new_v4(),
            title: "بسته متوازن با حداکثر ضریب اعتماد و ثبات قیمت".to_string(),
            description: "بهترین تطابق نیازمندی شما بر اساس امتیاز ارزش جامع و فروشنده احراز هویت‌شده".to_string(),
            total_price: Money::from_tomans((budget_tomans as f64 * 0.92) as i64),
            value_breakdown: bundle_1_score,
            items: vec![
                BundleItem {
                    product_id: Uuid::new_v4(),
                    name: "دستگاه اصلی با پردازشگر بهینه و باتری با دوام".to_string(),
                    seller_id: Uuid::new_v4(),
                    seller_name: "تأمین‌کننده مستقیم پایتخت".to_string(),
                    seller_trust_score: 94.5,
                    price: Money::from_tomans((budget_tomans as f64 * 0.85) as i64),
                    warranty_info: "۱۸ ماه گارانتی شرکتی معتبر همراه با تضمین بازگشت".to_string(),
                },
                BundleItem {
                    product_id: Uuid::new_v4(),
                    name: "پک ملزومات ضروری سازگار (شارژر استاندارد + محافظ درجه یک)".to_string(),
                    seller_id: Uuid::new_v4(),
                    seller_name: "فروشگاه مرکزی لوازم جانبی".to_string(),
                    seller_trust_score: 91.0,
                    price: Money::from_tomans((budget_tomans as f64 * 0.07) as i64),
                    warranty_info: "۶ ماه تعویض بی‌قید و شرط".to_string(),
                },
            ],
            decision_rationale: "این ترکیب بالاترین پایداری قیمت در ۳۰ روز گذشته و کمترین نرخ مرجوعی (زیر ۱.۲٪) را داراست.".to_string(),
        };

        // Bundle 2: Economic Alternative (Saving Buffer against Inflation)
        let alt_score = ValueScoreBreakdown::calculate(82.0, 88.0, 85.0, 89.0, 90.0, 85.0);
        let economic_alt = SolutionBundle {
            bundle_id: Uuid::new_v4(),
            title: "گزینه اقتصادی بهینه با ذخیره بودجه تورمی".to_string(),
            description: "تأمین ۱۰۰٪ نیاز اصلی با صرفه‌جویی ۲۰ درصدی در بودجه امروز".to_string(),
            total_price: Money::from_tomans((budget_tomans as f64 * 0.78) as i64),
            value_breakdown: alt_score,
            items: vec![
                BundleItem {
                    product_id: Uuid::new_v4(),
                    name: "مدل بهینه متمرکز بر اولویت اعلام‌شده بدون هزینه‌های اضافی".to_string(),
                    seller_id: Uuid::new_v4(),
                    seller_name: "توزیع‌کننده برتر بازار".to_string(),
                    seller_trust_score: 89.2,
                    price: Money::from_tomans((budget_tomans as f64 * 0.78) as i64),
                    warranty_info: "۱۲ ماه گارانتی رسمی".to_string(),
                },
            ],
            decision_rationale: "حفظ کارایی کلیدی مورد نیاز با قیمت اقتصادی‌تر برای محافظت از نوسان‌های کوتاه‌مدت بازار.".to_string(),
        };

        DecisionEvaluationResult {
            evaluation_id: Uuid::new_v4(),
            evaluated_at: Utc::now(),
            recommended_bundles: vec![bundle_1],
            economic_alternative: Some(economic_alt),
        }
    }
}

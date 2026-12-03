use uuid::Uuid;
use crate::shared::types::Money;
use super::model::{NaturalIntentRequest, StructuredIntent, ExtractedPriority, PriorityLevel};

#[derive(Default)]
pub struct AiOrchestratorService;

impl AiOrchestratorService {
    pub fn new() -> Self {
        Self
    }

    pub fn parse_intent(&self, req: &NaturalIntentRequest) -> StructuredIntent {
        let text = req.raw_prompt.to_lowercase();

        // 1. Detect Persona
        let recognized_persona = if text.contains("دانشجو") {
            Some("دانشجو / پژوهشگر دانشگاهی".to_string())
        } else if text.contains("برنامه‌نویس") || text.contains("توسعه‌دهنده") || text.contains("کد") {
            Some("برنامه‌نویس و مهندس نرم‌افزار".to_string())
        } else if text.contains("تولید محتوا") || text.contains("یوتیوب") || text.contains("عکاس") {
            Some("تولیدکننده محتوا و ادیتور".to_string())
        } else if text.contains("جهیزیه") || text.contains("عروس") {
            Some("خریدار جهیزیه / ملزومات خانه".to_string())
        } else if text.contains("مغازه") || text.contains("فروشگاه") || text.contains("صندوق") {
            Some("کسب‌وکار خرد / مغازه‌دار".to_string())
        } else {
            Some("کاربر متمرکز بر بودجه و بازدهی".to_string())
        };

        // 2. Detect Need Category
        let primary_need_category = if text.contains("گوشی") || text.contains("موبایل") || text.contains("تلفن") {
            "گوشی هوشمند و لوازم همراه".to_string()
        } else if text.contains("لپ‌تاپ") || text.contains("لپتاپ") || text.contains("کامپیوتر") {
            "رایانه کاری و آموزشی".to_string()
        } else if text.contains("جهیزیه") || text.contains("لوازم خانگی") {
            "پکیج لوازم اساسی خانه".to_string()
        } else {
            req.user_hint_category.clone().unwrap_or_else(|| "ابزار دیجیتال کار و تحصیل".to_string())
        };

        // 3. Extract Budget
        let extracted_budget = if text.contains("20") || text.contains("۲۰") {
            Some(Money::from_tomans(20_000_000))
        } else if text.contains("15") || text.contains("۱۵") {
            Some(Money::from_tomans(15_000_000))
        } else if text.contains("30") || text.contains("۳۰") {
            Some(Money::from_tomans(30_000_000))
        } else if text.contains("50") || text.contains("۵۰") {
            Some(Money::from_tomans(50_000_000))
        } else {
            Some(Money::from_tomans(25_000_000))
        };

        // 4. Positive and Negative Priorities
        let mut positive_priorities = Vec::new();
        let mut negative_priorities = Vec::new();

        if text.contains("باتری") {
            positive_priorities.push(ExtractedPriority {
                attribute: "طول عمر باتری و شارژدهی مداوم".to_string(),
                importance: PriorityLevel::Critical,
                negated: false,
                rationale: "تاکید صریح بر پایداری در استفاده روزمره بدون شارژ مکرر".to_string(),
            });
        }

        if text.contains("سرعت") || text.contains("پردازش") || text.contains("رم") {
            positive_priorities.push(ExtractedPriority {
                attribute: "سرعت پردازش و چندوظیفگی (RAM/CPU)".to_string(),
                importance: PriorityLevel::High,
                negated: false,
                rationale: "نیاز به اجرای روان برنامه‌های کاربردی".to_string(),
            });
        }

        if text.contains("دوربین مهم نیست") || text.contains("بدون دوربین") || text.contains("دوربین برام مهم نیست") {
            negative_priorities.push(ExtractedPriority {
                attribute: "ماژول دوربین چندگانه پرچمدار".to_string(),
                importance: PriorityLevel::Unimportant,
                negated: true,
                rationale: "حذف هزینه اضافی سنسورهای عکاسی حرفه‌ای برای بهینه‌سازی بودجه".to_string(),
            });
        } else if text.contains("دوربین") {
            positive_priorities.push(ExtractedPriority {
                attribute: "کیفیت سنسور دوربین و لرزشگیر".to_string(),
                importance: PriorityLevel::High,
                negated: false,
                rationale: "اهمیت تصویربرداری در نیازمندی اعلام‌شده".to_string(),
            });
        }

        if text.contains("گارانتی") || text.contains("ضمانت") {
            positive_priorities.push(ExtractedPriority {
                attribute: "اصالت کالا و گارانتی شرکتی ۱۸ ماهه".to_string(),
                importance: PriorityLevel::High,
                negated: false,
                rationale: "حفاظت از سرمایه در برابر کالای تقلبی یا فاقد خدمات".to_string(),
            });
        }

        // 5. Context tags
        let mut key_context_tags = vec!["خرید هدفمند".to_string(), "محافظت در برابر تورم".to_string()];
        if let Some(ref p) = recognized_persona {
            key_context_tags.push(p.clone());
        }

        StructuredIntent {
            session_id: Uuid::new_v4(),
            recognized_persona,
            primary_need_category,
            extracted_budget,
            positive_priorities,
            negative_priorities,
            key_context_tags,
            recommended_search_strategy: "INTENT_MATCHING_WITH_LANDED_COST".to_string(),
        }
    }
}

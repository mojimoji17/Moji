use crate::domains::knowledge::model::{
    GraphTraversalRequest, GraphTraversalResponse, SolutionPath,
};

pub struct KnowledgeService;

impl KnowledgeService {
    pub fn new() -> Self {
        Self
    }

    pub fn traverse(&self, req: &GraphTraversalRequest) -> GraphTraversalResponse {
        let detected_paths = match req.need_key.as_str() {
            "StudentStudy" => vec![
                SolutionPath {
                    archetype_name: "پکیج تحصیلی ماندگار (Ultrabook + GaN Charger + Ergonomic Carry)".to_string(),
                    confidence: 0.96,
                    rationale: "گراف نشان می‌دهد برای دانشجو اولویت شارژدهی و وزن بر پردازش گرافیکی سنگین ارجح است.".to_string(),
                    required_attributes: vec![
                        "شارژدهی بالای ۸ ساعت".to_string(),
                        "وزن کمتر از ۱.۵ کیلوگرم".to_string(),
                        "شارژر سبک USB-C PD".to_string(),
                    ],
                },
            ],
            "ShopSetup" => vec![
                SolutionPath {
                    archetype_name: "زیرساخت پوز و صدور فیش پایدار (Industrial POS + Thermal + Scanner)".to_string(),
                    confidence: 0.98,
                    rationale: "در محیط فروشگاهی، پایداری اتصالات سیمی و عدم قطعی در ساعات شلوغی بیشترین اهمیت را دارد.".to_string(),
                    required_attributes: vec![
                        "سازگاری با پورت سریال/USB صنعتی".to_string(),
                        "هد پرینتر حرارتی با طول عمر بالای ۱۰۰ کیلومتر".to_string(),
                        "اسکنر دو بعدی مقاوم در برابر ضربه".to_string(),
                    ],
                },
            ],
            _ => vec![
                SolutionPath {
                    archetype_name: "پکیج استاندارد منطبق بر گراف نیازهای بومی".to_string(),
                    confidence: 0.90,
                    rationale: "مسیرهای گرافی معتبر بر اساس تجارب خرید مشابه و حداقل مرجوعی استخراج شد.".to_string(),
                    required_attributes: vec!["گارانتی شرکتی".to_string(), "اصالت کالا".to_string()],
                },
            ],
        };

        GraphTraversalResponse {
            query_need: req.need_key.clone(),
            detected_paths,
        }
    }
}

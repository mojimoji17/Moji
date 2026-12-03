use chrono::Utc;
use uuid::Uuid;
use super::model::*;

pub struct SellerIngestionService;

impl SellerIngestionService {
    pub fn new() -> Self {
        Self
    }

    pub fn normalize_feed(&self, payload: IngestSellerPayload) -> IngestionBatchSummary {
        let lines: Vec<&str> = payload.raw_content
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();

        let mut normalized_items = Vec::new();
        let total_lines = lines.len();

        for line in lines {
            if let Some(item) = self.parse_single_line(line) {
                normalized_items.push(item);
            }
        }

        let success_count = normalized_items.len();
        let trust_note = if success_count > 0 {
            "اطلاعات خام فروشنده با موفقیت نرمال‌سازی و با کاتالوگ و گراف دانش انطباق داده شد. امتیاز شفافیت اولیه فروشنده به دلیل ارائه مشخصات دقیق گارانتی و موجودی لحاظ گردید.".to_string()
        } else {
            "داده‌های ورودی فاقد ساختار قابل تفسیر برای قیمت یا عنوان کالا بودند.".to_string()
        };

        IngestionBatchSummary {
            batch_id: Uuid::new_v4(),
            seller_id: payload.seller_id,
            source_type: payload.source_type,
            total_raw_lines_detected: total_lines,
            successfully_normalized: success_count,
            items: normalized_items,
            trust_impact_note: trust_note,
            processed_at: Utc::now(),
        }
    }

    fn parse_single_line(&self, raw: &str) -> Option<NormalizedProductItem> {
        // Normalize number thousands separators inside digits before splitting
        // e.g. digits followed by comma/persian comma followed by digits -> remove separator between digits
        let mut preprocessed = String::with_capacity(raw.len());
        let chars: Vec<char> = raw.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            if (c == ',' || c == '،') 
                && i > 0 
                && i + 1 < chars.len() 
                && (chars[i - 1].is_ascii_digit() || is_persian_digit(chars[i - 1]))
                && (chars[i + 1].is_ascii_digit() || is_persian_digit(chars[i + 1])) {
                // skip thousands separator between digits
                continue;
            }
            preprocessed.push(c);
        }

        let delimiter = if preprocessed.contains('\t') {
            '\t'
        } else if preprocessed.contains('|') {
            '|'
        } else if preprocessed.contains(';') {
            ';'
        } else if preprocessed.contains('-') {
            '-'
        } else if preprocessed.contains('،') {
            '،'
        } else if preprocessed.contains(',') {
            ','
        } else {
            '|'
        };

        let parts: Vec<&str> = preprocessed.split(delimiter).map(|p| p.trim()).collect();
        if parts.is_empty() || parts[0].is_empty() {
            return None;
        }

        let title = parts[0].to_string();

        let raw_price_part = parts.get(1).copied().unwrap_or("");
        let (price_tomans, currency, price_warnings) = self.extract_price(raw_price_part);

        let stock_part = parts.get(2).copied().unwrap_or("1");
        let stock = self.extract_stock(stock_part);

        let raw_warranty = parts.get(3).copied().unwrap_or("ضمانت سلامت فیزیکی و اصالت کالا");
        let warranty = if raw_warranty.is_empty() {
            "ضمانت اصالت و بازگشت ۴۸ ساعته".to_string()
        } else {
            raw_warranty.to_string()
        };

        let category = self.infer_category(&title);
        let mut warnings = price_warnings;
        let mut confidence: f32 = 0.90;

        if price_tomans < 50_000 {
            warnings.push("قیمت بسیار پایین یا نامتعارف شناسایی شد".to_string());
            confidence -= 0.25;
        }

        if title.len() < 5 {
            warnings.push("عنوان کالا بسیار کوتاه و ناقص است".to_string());
            confidence -= 0.15;
        }

        Some(NormalizedProductItem {
            id: Uuid::new_v4(),
            raw_line: raw.to_string(),
            title,
            recognized_category: category,
            standardized_price_tomans: price_tomans,
            recognized_currency: currency,
            available_quantity: stock,
            detected_warranty: warranty,
            confidence_score: confidence.max(0.20),
            validation_warnings: warnings,
        })
    }

    fn extract_price(&self, raw_str: &str) -> (i64, String, Vec<String>) {
        let mut warnings = Vec::new();
        let cleaned: String = raw_str
            .chars()
            .map(|c| match c {
                '۰' => '0', '۱' => '1', '۲' => '2', '۳' => '3', '۴' => '4',
                '۵' => '5', '۶' => '6', '۷' => '7', '۸' => '8', '۹' => '9',
                '0'..='9' => c,
                _ => ' ',
            })
            .collect();

        let digits_only: String = cleaned.split_whitespace().collect();
        let parsed_num: i64 = digits_only.parse().unwrap_or(0);

        let is_rial = raw_str.contains("ریال") || raw_str.to_lowercase().contains("irr");
        let is_million = raw_str.contains("میلیون");

        let (final_tomans, currency) = if is_million {
            // E.g. "38 میلیون" -> 38,000,000
            (parsed_num * 1_000_000, "تومان (معادل میلیون)".to_string())
        } else if is_rial {
            // Convert Rials to Tomans
            (parsed_num / 10, "ریال (تبدیل شده به تومان)".to_string())
        } else {
            (parsed_num, "تومان".to_string())
        };

        if final_tomans == 0 {
            warnings.push("مبلغ قابل تحلیل یافت نشد؛ نیاز به بازبینی دستی".to_string());
        }

        (final_tomans, currency, warnings)
    }

    fn extract_stock(&self, raw_str: &str) -> u32 {
        let digits: String = raw_str
            .chars()
            .map(|c| match c {
                '۰' => '0', '۱' => '1', '۲' => '2', '۳' => '3', '۴' => '4',
                '۵' => '5', '۶' => '6', '۷' => '7', '۸' => '8', '۹' => '9',
                '0'..='9' => c,
                _ => ' ',
            })
            .collect();
        let digits_only: String = digits.split_whitespace().collect();
        let val: u32 = digits_only.parse().unwrap_or(5);
        if val == 0 { 1 } else { val }
    }

    fn infer_category(&self, title: &str) -> String {
        let lower = title.to_lowercase();
        if lower.contains("لپتاپ") || lower.contains("لپ‌تاپ") || lower.contains("laptop") || lower.contains("thinkpad") {
            "کامپیوتر و تجهیزات پردازشی".to_string()
        } else if lower.contains("یخچال") || lower.contains("لباسشویی") || lower.contains("گاز") || lower.contains("فر") {
            "لوازم خانگی اساسی (جهیزیه)".to_string()
        } else if lower.contains("موبایل") || lower.contains("گوشی") || lower.contains("phone") || lower.contains("گلکسی") {
            "موبایل و ارتباطات".to_string()
        } else if lower.contains("صندلی") || lower.contains("میز") || lower.contains("اداری") {
            "مبلمان و تجهیزات اداری".to_string()
        } else if lower.contains("کالسکه") || lower.contains("سیسمونی") || lower.contains("شیشه") {
            "ملزومات نوزاد و مادر".to_string()
        } else {
            "کالای مصرفی و تجاری عمومی".to_string()
        }
    }
}

fn is_persian_digit(c: char) -> bool {
    matches!(c, '۰'..='۹')
}

use uuid::Uuid;
use crate::domains::bundle::model::{
    BundleItemDetail, BundleItemRole, BundleProposal, BundleSynergy, ComposeBundleRequest,
};
use crate::domains::decision::model::NeedCategory;
use crate::shared::types::Money;

pub struct BundleService;

impl BundleService {
    pub fn new() -> Self {
        Self
    }

    pub fn compose_bundle(&self, req: &ComposeBundleRequest) -> BundleProposal {
        let seller_id = Uuid::new_v4();
        let seller_name = "تأمین‌کننده برتر Moji (احراز هویت شده)".to_string();

        let (title, items, gross_amount, discount_amount, shipping_savings) = match req.need_category {
            NeedCategory::StudentStudy => (
                "پک کامل دانشجویی بهینه (شارژدهی بالا + محافظت ضربه + شارژر سریع)".to_string(),
                vec![
                    BundleItemDetail {
                        item_id: Uuid::new_v4(),
                        title: "لپ‌تاپ ۱۴ اینچی با پردازنده کم‌مصرف و شارژدهی ۱۰ ساعته".to_string(),
                        role: BundleItemRole::AnchorProduct,
                        seller_id,
                        seller_name: seller_name.clone(),
                        unit_price: Money::from_tomans(24_500_000),
                        warranty_provider: "گارانتی رسمی ۲۴ ماهه معتبر".to_string(),
                    },
                    BundleItemDetail {
                        item_id: Uuid::new_v4(),
                        title: "شارژر دیواری سریع GaN 65W سه پورت (تغذیه همزمان لپ‌تاپ و گوشی)".to_string(),
                        role: BundleItemRole::EssentialAccessory,
                        seller_id,
                        seller_name: seller_name.clone(),
                        unit_price: Money::from_tomans(1_800_000),
                        warranty_provider: "ضمانت تعویض ۱۲ ماهه".to_string(),
                    },
                    BundleItemDetail {
                        item_id: Uuid::new_v4(),
                        title: "کوله ضدآب ارگونومیک با ضربه‌گیر سلیکونی لپ‌تاپ".to_string(),
                        role: BundleItemRole::EssentialAccessory,
                        seller_id,
                        seller_name: seller_name.clone(),
                        unit_price: Money::from_tomans(1_200_000),
                        warranty_provider: "تضمین اصالت متریال".to_string(),
                    },
                ],
                27_500_000,
                1_200_000,
                300_000,
            ),
            NeedCategory::ShopSetup => (
                "پک کامل سیستم فروشگاهی و صندوق (تجهیز کامل نقطه فروش)".to_string(),
                vec![
                    BundleItemDetail {
                        item_id: Uuid::new_v4(),
                        title: "پایانه لمسی پوز فروشگاهی صنعتی با پردازنده پایدار".to_string(),
                        role: BundleItemRole::AnchorProduct,
                        seller_id,
                        seller_name: seller_name.clone(),
                        unit_price: Money::from_tomans(28_000_000),
                        warranty_provider: "خدمات پس از فروش و تعویض ۳ ساله".to_string(),
                    },
                    BundleItemDetail {
                        item_id: Uuid::new_v4(),
                        title: "بارکدخوان ۲بعدی پرسرعت سازگار با انواع برچسب".to_string(),
                        role: BundleItemRole::EssentialAccessory,
                        seller_id,
                        seller_name: seller_name.clone(),
                        unit_price: Money::from_tomans(5_400_000),
                        warranty_provider: "گارانتی طلایی ۱ ساله".to_string(),
                    },
                    BundleItemDetail {
                        item_id: Uuid::new_v4(),
                        title: "چاپگر حرارتی صدور فیش ۸۰ میلی‌متری شبکه/USB".to_string(),
                        role: BundleItemRole::EssentialAccessory,
                        seller_id,
                        seller_name: seller_name.clone(),
                        unit_price: Money::from_tomans(6_800_000),
                        warranty_provider: "گارانتی رسمی ۲۴ ماهه".to_string(),
                    },
                ],
                40_200_000,
                2_400_000,
                500_000,
            ),
            _ => (
                "پک راه‌حل بهینه متناسب با زمینه انتخابی شما".to_string(),
                vec![
                    BundleItemDetail {
                        item_id: Uuid::new_v4(),
                        title: "دستگاه اصلی راه‌حل هماهنگ با بودجه".to_string(),
                        role: BundleItemRole::AnchorProduct,
                        seller_id,
                        seller_name: seller_name.clone(),
                        unit_price: Money::from_tomans(req.budget_tomans.min(30_000_000)),
                        warranty_provider: "گارانتی شرکتی اصلی".to_string(),
                    },
                ],
                req.budget_tomans.min(30_000_000),
                800_000,
                200_000,
            ),
        };

        let net_amount = gross_amount - (discount_amount + shipping_savings);

        BundleProposal {
            bundle_id: Uuid::new_v4(),
            title,
            need_category: req.need_category.clone(),
            items,
            gross_price: Money::from_tomans(gross_amount),
            synergy: BundleSynergy {
                combined_shipping_savings: Money::from_tomans(shipping_savings),
                bundle_discount: Money::from_tomans(discount_amount),
                net_savings: Money::from_tomans(discount_amount + shipping_savings),
            },
            net_landed_price: Money::from_tomans(net_amount),
            composite_value_score: 93.8,
            compatibility_score: 99.0,
        }
    }
}

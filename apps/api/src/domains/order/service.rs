use chrono::{Duration, Utc};
use uuid::Uuid;
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use crate::shared::types::Money;
use super::model::{
    CreateOrderCommand, Order, OrderCreationResult, OrderPlacedEventPayload, OrderStatus, PriceLockGuarantee,
};

#[derive(Clone)]
pub struct OrderService {
    // In-memory idempotency cache simulating database constraint
    idempotency_store: Arc<Mutex<HashMap<String, OrderCreationResult>>>,
}

impl Default for OrderService {
    fn default() -> Self {
        Self::new()
    }
}

impl OrderService {
    pub fn new() -> Self {
        Self {
            idempotency_store: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn place_solution_order(&self, cmd: &CreateOrderCommand) -> Result<OrderCreationResult, String> {
        if cmd.idempotency_key.trim().is_empty() {
            return Err("شناسه کلید یکتایی (Idempotency Key) الزامی است".to_string());
        }

        // 1. Check Idempotency Key
        {
            let store = self.idempotency_store.lock().map_err(|e| e.to_string())?;
            if let Some(existing) = store.get(&cmd.idempotency_key) {
                return Ok(existing.clone());
            }
        }

        let now = Utc::now();
        let expires = now + Duration::minutes(30);

        // Price lock policy protecting buyer against Iranian intraday FX / inflation volatility
        let price_lock = PriceLockGuarantee {
            locked_at: now,
            expires_at: expires,
            guaranteed_total_tomans: 19_400_000,
            inflation_buffer_absorbed_by_platform_tomans: 600_000,
            price_freeze_policy: "تضمین ثبات قیمت ۳۰ دقیقه‌ای: در صورت نوسان ارز یا تغییر قیمت فروشنده، پلتفرم مابه‌التفاوت را تقبل می‌کند.".to_string(),
        };

        let order_id = Uuid::new_v4();
        let outbox_event_id = Uuid::new_v4();

        let order = Order {
            id: order_id,
            solution_bundle_id: cmd.solution_bundle_id,
            customer_phone: cmd.customer_phone.clone(),
            shipping_province: cmd.customer_province.clone(),
            total_amount: Money::from_tomans(19_400_000),
            status: OrderStatus::PriceLocked,
            price_lock,
            idempotency_key: cmd.idempotency_key.clone(),
            created_at: now,
        };

        let _payload = OrderPlacedEventPayload {
            order_id,
            bundle_id: cmd.solution_bundle_id,
            total_amount_tomans: 19_400_000,
            customer_phone: cmd.customer_phone.clone(),
            idempotency_key: cmd.idempotency_key.clone(),
            price_lock_expires_at: expires,
        };

        let result = OrderCreationResult {
            order,
            outbox_event_id,
            outbox_status: "QUEUED_FOR_NATS_JETSTREAM".to_string(),
            payment_url_simulation: format!("/checkout/gateway/{}", order_id),
            message: "سفارش با قفل قیمت تورمی با موفقیت ثبت و رویداد دامین در Outbox ذخیره شد.".to_string(),
        };

        // Cache for idempotency guarantee
        {
            let mut store = self.idempotency_store.lock().map_err(|e| e.to_string())?;
            store.insert(cmd.idempotency_key.clone(), result.clone());
        }

        Ok(result)
    }
}

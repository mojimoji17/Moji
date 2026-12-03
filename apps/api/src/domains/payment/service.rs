use std::collections::HashMap;
use std::sync::RwLock;
use chrono::{Duration, Utc};
use uuid::Uuid;
use crate::error::AppError;
use crate::shared::types::Money;
use super::model::*;

pub struct PaymentService {
    escrows: RwLock<HashMap<Uuid, EscrowAccount>>,
    idempotency_registry: RwLock<HashMap<String, EscrowAccount>>,
}

impl PaymentService {
    pub fn new() -> Self {
        Self {
            escrows: RwLock::new(HashMap::new()),
            idempotency_registry: RwLock::new(HashMap::new()),
        }
    }

    pub fn initiate_escrow(&self, cmd: InitiateEscrowCommand) -> Result<EscrowAccount, AppError> {
        // Idempotency check
        {
            let idemp_lock = self.idempotency_registry.read().unwrap();
            if let Some(existing) = idemp_lock.get(&cmd.idempotency_key) {
                return Ok(existing.clone());
            }
        }

        let escrow_id = Uuid::new_v4();
        let inspection_window_hours = 48; // 48-hour buyer protection
        let inspection_deadline = Utc::now() + Duration::hours(inspection_window_hours as i64);

        let escrow = EscrowAccount {
            id: escrow_id,
            order_id: cmd.order_id,
            buyer_phone: cmd.buyer_phone,
            seller_id: cmd.seller_id,
            locked_amount: Money::from_tomans(cmd.amount_tomans),
            status: EscrowStatus::FundsHeldInEscrow,
            inspection_deadline_hours: inspection_window_hours,
            inspection_expires_at: inspection_deadline,
            idempotency_key: cmd.idempotency_key.clone(),
            created_at: Utc::now(),
        };

        {
            let mut escrows_lock = self.escrows.write().unwrap();
            let mut idemp_lock = self.idempotency_registry.write().unwrap();

            escrows_lock.insert(escrow_id, escrow.clone());
            idemp_lock.insert(cmd.idempotency_key, escrow.clone());
        }

        Ok(escrow)
    }

    pub fn simulate_installments(&self, req: InstallmentSimulationRequest) -> InstallmentSimulationResponse {
        let principal = req.principal_amount_tomans;

        let tenures = vec![
            (3, 0.20, 0.02, "ضمانت امضای دیجیتال و اعتبار سنجی بانکی (بدون ضامن)", 10),
            (6, 0.25, 0.04, "یک فقره چک صیادی بنفش یا سفته الکترونیک", 15),
            (12, 0.30, 0.07, "یک فقره چک صیادی بنفش با استعلام سفید", 25),
            (18, 0.35, 0.10, "چک صیادی بنفش با اعتبارسنجی اعتباری پلتفرم", 30),
        ];

        let mut tiers = Vec::new();
        for (months, down_pct, fee_pct, collateral, approval_mins) in tenures {
            let down_amount = (principal as f64 * down_pct) as i64;
            let remaining_principal = principal - down_amount;
            let service_fee = (remaining_principal as f64 * fee_pct) as i64;
            let total_financed = remaining_principal + service_fee;
            let monthly = total_financed / (months as i64);
            let total_repay = down_amount + total_financed;

            tiers.push(InstallmentTenureTier {
                tenure_months: months,
                down_payment_percentage: (down_pct * 100.0) as f32,
                down_payment_amount: Money::from_tomans(down_amount),
                monthly_installment_amount: Money::from_tomans(monthly),
                platform_service_fee_pct: (fee_pct * 100.0) as f32,
                total_repayable_amount: Money::from_tomans(total_repay),
                collateral_type: collateral.to_string(),
                approval_time_minutes: approval_mins,
            });
        }

        InstallmentSimulationResponse {
            principal_amount: Money::from_tomans(principal),
            tiers,
            anti_usury_guarantee: "سیستم اقساط غیرانحصاری بدون سود پنهان، کارمزد شفاف خدمات فناوری و مبتنی بر قرارداد وکالت و خرید مستقیم پلتفرم".to_string(),
            decentralized_credit_provider: "شبکه تأمین مالی متکثر بانکی و زیرساخت توثیق الکترونیک (سامانه سفته الکترونیک و چک صیادی)".to_string(),
        }
    }
}

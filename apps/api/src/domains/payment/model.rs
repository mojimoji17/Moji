use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::shared::types::Money;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EscrowStatus {
    FundsHeldInEscrow,
    BuyerInspectionPeriod,
    ReleasedToSeller,
    DisputeOpened,
    RefundedToBuyer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscrowAccount {
    pub id: Uuid,
    pub order_id: Uuid,
    pub buyer_phone: String,
    pub seller_id: Uuid,
    pub locked_amount: Money,
    pub status: EscrowStatus,
    pub inspection_deadline_hours: u32,
    pub inspection_expires_at: DateTime<Utc>,
    pub idempotency_key: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitiateEscrowCommand {
    pub order_id: Uuid,
    pub buyer_phone: String,
    pub seller_id: Uuid,
    pub amount_tomans: i64,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallmentTenureTier {
    pub tenure_months: u32,
    pub down_payment_percentage: f32,
    pub down_payment_amount: Money,
    pub monthly_installment_amount: Money,
    pub platform_service_fee_pct: f32,
    pub total_repayable_amount: Money,
    pub collateral_type: String,
    pub approval_time_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallmentSimulationRequest {
    pub principal_amount_tomans: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallmentSimulationResponse {
    pub principal_amount: Money,
    pub tiers: Vec<InstallmentTenureTier>,
    pub anti_usury_guarantee: String,
    pub decentralized_credit_provider: String,
}

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompatibilityStatus {
    FullyCompatible,
    RequiresAdapter,
    PotentialConflict,
    Incompatible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityAuditPoint {
    pub aspect: String,           // e.g. "ولتاژ و توان مصرفی", "درگاه ارتباطی", "ابعاد و فضای نصب"
    pub passed: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityReport {
    pub overall_status: CompatibilityStatus,
    pub compatibility_score: f64, // 0.0 to 100.0
    pub audit_points: Vec<CompatibilityAuditPoint>,
    pub synergy_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityCheckRequest {
    pub item_ids: Vec<Uuid>,
    pub item_categories: Vec<String>,
    pub context_constraints: Option<String>,
}

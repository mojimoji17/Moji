use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::shared::types::Money;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NaturalIntentRequest {
    pub raw_prompt: String,
    pub user_hint_category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedPriority {
    pub attribute: String,
    pub importance: PriorityLevel,
    pub negated: bool,
    pub rationale: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PriorityLevel {
    Critical,
    High,
    Medium,
    Low,
    Unimportant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredIntent {
    pub session_id: Uuid,
    pub recognized_persona: Option<String>,
    pub primary_need_category: String,
    pub extracted_budget: Option<Money>,
    pub positive_priorities: Vec<ExtractedPriority>,
    pub negative_priorities: Vec<ExtractedPriority>,
    pub key_context_tags: Vec<String>,
    pub recommended_search_strategy: String,
}

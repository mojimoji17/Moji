use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnowledgeNodeType {
    Need,
    ContextConstraint,
    SolutionArchetype,
    TechnicalAttribute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnowledgeEdgeType {
    Satisfies,
    Requires,
    CompatibleWith,
    SynergizesWith,
    IncompatibleWith,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeNode {
    pub id: Uuid,
    pub name: String,
    pub node_type: KnowledgeNodeType,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeEdge {
    pub source: Uuid,
    pub target: Uuid,
    pub edge_type: KnowledgeEdgeType,
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphTraversalRequest {
    pub need_key: String,
    pub context_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolutionPath {
    pub archetype_name: String,
    pub confidence: f64,
    pub rationale: String,
    pub required_attributes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphTraversalResponse {
    pub query_need: String,
    pub detected_paths: Vec<SolutionPath>,
}

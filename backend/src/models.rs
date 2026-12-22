use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    pub secret_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentPublic {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    pub secret_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatedAgent {
    #[serde(flatten)]
    pub agent: AgentPublic,
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct UpsertAgentRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// `null` keeps an existing secret on update. A string sets or replaces it.
    #[serde(default)]
    pub secrets: BTreeMap<String, Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretMeta {
    pub key: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct SecretValue {
    pub key: String,
    pub value: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct SecretWriteRequest {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
pub struct SecretUpdateRequest {
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OperationLog {
    pub id: String,
    pub agent_id: Option<String>,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct AgentTokenValue {
    pub token: String,
}

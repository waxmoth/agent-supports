use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::auth::{new_session_token, password_matches, AdminAuth, AgentAuth};
use crate::error::AppError;
use crate::models::{
    AgentPublic, AgentSummary, AgentTokenValue, CreatedAgent, LoginRequest, LoginResponse,
    OperationLog, SecretMeta, SecretUpdateRequest, SecretValue, SecretWriteRequest,
    UpsertAgentRequest,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/api/admin/login", post(login))
        .route("/api/admin/logout", post(logout))
        .route("/api/admin/agents", get(admin_list).post(admin_create))
        .route(
            "/api/admin/agents/{id}",
            get(admin_get).put(admin_update).delete(admin_delete),
        )
        .route("/api/admin/agents/{id}/token", get(admin_get_token))
        .route(
            "/api/admin/agents/{id}/secrets/{key}",
            get(admin_get_secret),
        )
        .route("/api/admin/logs", get(admin_logs))
        .route("/api/v1/me", get(agent_me))
        .route("/api/v1/secrets", get(agent_list_secrets).post(agent_create_secret))
        .route(
            "/api/v1/secrets/{key}",
            get(agent_get_secret)
                .put(agent_update_secret)
                .delete(agent_delete_secret),
        )
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true }))
}

async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    if !password_matches(&state.admin_password, &body.password) {
        return Err(AppError::Unauthorized);
    }
    let token = new_session_token();
    state
        .sessions
        .lock()
        .map_err(|_| AppError::Internal)?
        .insert(token.clone());
    Ok(Json(LoginResponse { token }))
}

async fn logout(
    State(state): State<AppState>,
    _admin: AdminAuth,
    headers: axum::http::HeaderMap,
) -> Result<StatusCode, AppError> {
    if let Some(value) = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(token) = value.strip_prefix("Bearer ") {
            state
                .sessions
                .lock()
                .map_err(|_| AppError::Internal)?
                .remove(token);
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn admin_list(
    State(state): State<AppState>,
    _admin: AdminAuth,
) -> Result<Json<Vec<AgentSummary>>, AppError> {
    Ok(Json(state.db.list_agents()?))
}

async fn admin_get(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(id): Path<String>,
) -> Result<Json<AgentPublic>, AppError> {
    Ok(Json(state.db.get_public(&id)?))
}

async fn admin_get_token(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(id): Path<String>,
) -> Result<Json<AgentTokenValue>, AppError> {
    Ok(Json(AgentTokenValue {
        token: state.db.get_agent_token(&state.crypto, &id)?,
    }))
}

async fn admin_get_secret(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path((id, key)): Path<(String, String)>,
) -> Result<Json<SecretValue>, AppError> {
    let secret = state.db.get_secret(&state.crypto, &id, &key)?;
    state
        .db
        .append_log(Some(&id), "admin", "secret.read", &key)?;
    Ok(Json(secret))
}

async fn admin_create(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Json(body): Json<UpsertAgentRequest>,
) -> Result<(StatusCode, Json<CreatedAgent>), AppError> {
    let secrets = require_secret_values(&body.secrets)?;
    let created = state
        .db
        .create_agent(&state.crypto, &body.name, &body.description, &secrets)?;
    state.db.append_log(
        Some(&created.agent.id),
        "admin",
        "agent.create",
        &created.agent.name,
    )?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn admin_update(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(id): Path<String>,
    Json(body): Json<UpsertAgentRequest>,
) -> Result<Json<AgentPublic>, AppError> {
    let agent = state.db.update_agent(
        &state.crypto,
        &id,
        &body.name,
        &body.description,
        &body.secrets,
    )?;
    state
        .db
        .append_log(Some(&id), "admin", "agent.update", &agent.name)?;
    Ok(Json(agent))
}

fn require_secret_values(
    secrets: &std::collections::BTreeMap<String, Option<String>>,
) -> Result<std::collections::BTreeMap<String, String>, AppError> {
    let mut out = std::collections::BTreeMap::new();
    for (key, value) in secrets {
        let Some(value) = value else {
            return Err(AppError::BadRequest(
                "new secrets must include a value".into(),
            ));
        };
        out.insert(key.clone(), value.clone());
    }
    Ok(out)
}

async fn admin_delete(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let agent = state.db.get_public(&id)?;
    state.db.delete_agent(&id)?;
    state
        .db
        .append_log(Some(&id), "admin", "agent.delete", &agent.name)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
struct LogQuery {
    agent_id: Option<String>,
}

async fn admin_logs(
    State(state): State<AppState>,
    _admin: AdminAuth,
    Query(query): Query<LogQuery>,
) -> Result<Json<Vec<OperationLog>>, AppError> {
    Ok(Json(state.db.list_logs(query.agent_id.as_deref())?))
}

async fn agent_me(
    State(state): State<AppState>,
    agent: AgentAuth,
) -> Result<Json<AgentPublic>, AppError> {
    Ok(Json(state.db.get_public(&agent.agent_id)?))
}

async fn agent_list_secrets(
    State(state): State<AppState>,
    agent: AgentAuth,
) -> Result<Json<Vec<SecretMeta>>, AppError> {
    Ok(Json(state.db.list_secret_meta(&agent.agent_id)?))
}

async fn agent_get_secret(
    State(state): State<AppState>,
    agent: AgentAuth,
    Path(key): Path<String>,
) -> Result<Json<SecretValue>, AppError> {
    let secret = state.db.get_secret(&state.crypto, &agent.agent_id, &key)?;
    state
        .db
        .append_log(Some(&agent.agent_id), "agent", "secret.read", &key)?;
    Ok(Json(secret))
}

async fn agent_create_secret(
    State(state): State<AppState>,
    agent: AgentAuth,
    Json(body): Json<SecretWriteRequest>,
) -> Result<(StatusCode, Json<SecretMeta>), AppError> {
    let meta = state
        .db
        .create_secret(&state.crypto, &agent.agent_id, body.key.trim(), &body.value)?;
    state.db.append_log(
        Some(&agent.agent_id),
        "agent",
        "secret.create",
        &meta.key,
    )?;
    Ok((StatusCode::CREATED, Json(meta)))
}

async fn agent_update_secret(
    State(state): State<AppState>,
    agent: AgentAuth,
    Path(key): Path<String>,
    Json(body): Json<SecretUpdateRequest>,
) -> Result<Json<SecretMeta>, AppError> {
    let meta = state
        .db
        .update_secret(&state.crypto, &agent.agent_id, &key, &body.value)?;
    state
        .db
        .append_log(Some(&agent.agent_id), "agent", "secret.update", &key)?;
    Ok(Json(meta))
}

async fn agent_delete_secret(
    State(state): State<AppState>,
    agent: AgentAuth,
    Path(key): Path<String>,
) -> Result<StatusCode, AppError> {
    state.db.delete_secret(&agent.agent_id, &key)?;
    state
        .db
        .append_log(Some(&agent.agent_id), "agent", "secret.delete", &key)?;
    Ok(StatusCode::NO_CONTENT)
}

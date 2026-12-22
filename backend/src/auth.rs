use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use subtle::ConstantTimeEq;

use crate::error::AppError;
use crate::state::AppState;

pub struct AdminAuth;

#[derive(Clone)]
pub struct AgentAuth {
    pub agent_id: String,
}

fn bearer_token(parts: &Parts) -> Option<&str> {
    let value = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    extract_bearer(value)
}

fn extract_bearer(value: &str) -> Option<&str> {
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?;
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn tokens_equal(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

pub fn password_matches(expected: &str, provided: &str) -> bool {
    tokens_equal(expected, provided)
}

impl FromRequestParts<AppState> for AdminAuth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts).ok_or(AppError::Unauthorized)?;
        let sessions = state.sessions.lock().map_err(|_| AppError::Internal)?;
        if sessions.contains(token) {
            Ok(AdminAuth)
        } else {
            Err(AppError::Unauthorized)
        }
    }
}

impl FromRequestParts<AppState> for AgentAuth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts).ok_or(AppError::Unauthorized)?;
        authorize_agent_token(state, token)
    }
}

pub fn authorize_agent_header(state: &AppState, header: Option<&str>) -> Result<AgentAuth, AppError> {
    let Some(value) = header else {
        return Err(AppError::Unauthorized);
    };
    let token = extract_bearer(value).ok_or(AppError::Unauthorized)?;
    authorize_agent_token(state, token)
}

fn authorize_agent_token(state: &AppState, token: &str) -> Result<AgentAuth, AppError> {
    match state.db.agent_id_for_token(token)? {
        Some(agent_id) => Ok(AgentAuth { agent_id }),
        None => Err(AppError::Unauthorized),
    }
}

pub fn new_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::Rng::fill_bytes(&mut rand::rng(), &mut bytes);
    hex::encode(bytes)
}

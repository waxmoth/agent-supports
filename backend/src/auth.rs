use std::time::{Duration, Instant};

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::AppError;
use crate::state::AppState;

pub struct AdminAuth;

#[derive(Clone)]
pub struct AgentAuth {
    pub agent_id: String,
}

#[derive(Clone, Debug)]
pub struct AuthSettings {
    pub session_ttl: Duration,
    pub login_max_failures: u32,
    pub login_lockout: Duration,
}

impl Default for AuthSettings {
    fn default() -> Self {
        Self {
            session_ttl: Duration::from_secs(8 * 60 * 60),
            login_max_failures: 5,
            login_lockout: Duration::from_secs(15 * 60),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct LoginGuard {
    failures: u32,
    locked_until: Option<Instant>,
}

impl LoginGuard {
    pub(crate) fn is_locked(&mut self, now: Instant) -> bool {
        match self.locked_until {
            Some(until) if now < until => true,
            Some(_) => {
                self.failures = 0;
                self.locked_until = None;
                false
            }
            None => false,
        }
    }

    pub(crate) fn record_failure(&mut self, now: Instant, max_failures: u32, lockout: Duration) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= max_failures {
            self.locked_until = Some(now + lockout);
        }
    }

    pub(crate) fn record_success(&mut self) {
        self.failures = 0;
        self.locked_until = None;
    }
}

fn bearer_token(parts: &Parts) -> Option<&str> {
    let value = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    extract_bearer(value)
}

pub(crate) fn extract_bearer(value: &str) -> Option<&str> {
    let value = value.trim();
    let (scheme, token) = value.split_once(char::is_whitespace)?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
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

pub(crate) fn hash_session_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

impl FromRequestParts<AppState> for AdminAuth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts).ok_or(AppError::Unauthorized)?;
        if state.session_is_valid(token)? {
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

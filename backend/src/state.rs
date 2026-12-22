use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::auth::{hash_session_token, AuthSettings, LoginGuard};
use crate::crypto::Crypto;
use crate::db::Database;
use crate::error::AppError;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub crypto: Crypto,
    pub admin_password: String,
    pub auth: AuthSettings,
    pub(crate) sessions: Arc<Mutex<HashMap<String, Instant>>>,
    pub(crate) login_guard: Arc<Mutex<LoginGuard>>,
}

impl AppState {
    pub fn new(db: Database, crypto: Crypto, admin_password: String) -> Self {
        Self::with_auth(db, crypto, admin_password, AuthSettings::default())
    }

    pub fn with_auth(
        db: Database,
        crypto: Crypto,
        admin_password: String,
        auth: AuthSettings,
    ) -> Self {
        Self {
            db: Arc::new(db),
            crypto,
            admin_password,
            auth,
            sessions: Arc::new(Mutex::new(HashMap::new())),
            login_guard: Arc::new(Mutex::new(LoginGuard::default())),
        }
    }

    pub fn login_is_locked(&self) -> Result<bool, AppError> {
        let mut guard = self.login_guard.lock().map_err(|_| AppError::Internal)?;
        Ok(guard.is_locked(Instant::now()))
    }

    pub fn record_login_failure(&self) -> Result<(), AppError> {
        let mut guard = self.login_guard.lock().map_err(|_| AppError::Internal)?;
        guard.record_failure(
            Instant::now(),
            self.auth.login_max_failures,
            self.auth.login_lockout,
        );
        Ok(())
    }

    pub fn record_login_success(&self) -> Result<(), AppError> {
        let mut guard = self.login_guard.lock().map_err(|_| AppError::Internal)?;
        guard.record_success();
        Ok(())
    }

    pub fn insert_session(&self, token: &str) -> Result<(), AppError> {
        let mut sessions = self.sessions.lock().map_err(|_| AppError::Internal)?;
        let now = Instant::now();
        sessions.retain(|_, expires_at| *expires_at > now);
        sessions.insert(hash_session_token(token), now + self.auth.session_ttl);
        Ok(())
    }

    pub fn session_is_valid(&self, token: &str) -> Result<bool, AppError> {
        let mut sessions = self.sessions.lock().map_err(|_| AppError::Internal)?;
        let now = Instant::now();
        sessions.retain(|_, expires_at| *expires_at > now);
        Ok(sessions.contains_key(&hash_session_token(token)))
    }

    pub fn revoke_session(&self, token: &str) -> Result<(), AppError> {
        let mut sessions = self.sessions.lock().map_err(|_| AppError::Internal)?;
        sessions.remove(&hash_session_token(token));
        Ok(())
    }
}

use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::crypto::{Crypto, CryptoError};

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub db_path: PathBuf,
    pub crypto: Crypto,
    pub admin_password: String,
    pub cors_origins: Vec<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let bind_raw = env::var("AGENT_SUPPORTS_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
        let bind: SocketAddr = bind_raw
            .parse()
            .map_err(|_| format!("invalid AGENT_SUPPORTS_BIND: {bind_raw}"))?;

        let db_path = env::var("AGENT_SUPPORTS_DB_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./data/agent-supports.db"));

        let key = env::var("AGENT_SUPPORTS_ENCRYPTION_KEY")
            .map_err(|_| "AGENT_SUPPORTS_ENCRYPTION_KEY is required".to_string())?;
        let crypto = Crypto::from_env_value(&key).map_err(|e| match e {
            CryptoError::InvalidKey => {
                "AGENT_SUPPORTS_ENCRYPTION_KEY must be 32 bytes as 64 hex chars or base64"
                    .to_string()
            }
            _ => "invalid encryption key".to_string(),
        })?;

        let admin_password = env::var("AGENT_SUPPORTS_ADMIN_PASSWORD")
            .map_err(|_| "AGENT_SUPPORTS_ADMIN_PASSWORD is required".to_string())?;
        if admin_password.is_empty() {
            return Err("AGENT_SUPPORTS_ADMIN_PASSWORD must not be empty".into());
        }

        let cors_origins = env::var("AGENT_SUPPORTS_CORS_ORIGINS")
            .unwrap_or_else(|_| "http://127.0.0.1:5173,http://localhost:5173".into())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        Ok(Self {
            bind,
            db_path,
            crypto,
            admin_password,
            cors_origins,
        })
    }
}

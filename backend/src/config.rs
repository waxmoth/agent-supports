use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use crate::auth::AuthSettings;
use crate::crypto::{Crypto, CryptoError};

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub db_path: PathBuf,
    pub crypto: Crypto,
    pub admin_password: String,
    pub cors_origins: Vec<String>,
    pub auth: AuthSettings,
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

        let defaults = AuthSettings::default();
        let auth = AuthSettings {
            session_ttl: Duration::from_secs(parse_positive_u64(
                "AGENT_SUPPORTS_SESSION_TTL_SECS",
                defaults.session_ttl.as_secs(),
            )?),
            login_max_failures: parse_positive_u32(
                "AGENT_SUPPORTS_LOGIN_MAX_FAILURES",
                defaults.login_max_failures,
            )?,
            login_lockout: Duration::from_secs(parse_positive_u64(
                "AGENT_SUPPORTS_LOGIN_LOCKOUT_SECS",
                defaults.login_lockout.as_secs(),
            )?),
        };

        Ok(Self {
            bind,
            db_path,
            crypto,
            admin_password,
            cors_origins,
            auth,
        })
    }
}

fn parse_positive_u64(name: &str, default: u64) -> Result<u64, String> {
    match env::var(name) {
        Ok(raw) => {
            let value: u64 = raw
                .trim()
                .parse()
                .map_err(|_| format!("invalid {name}: {raw}"))?;
            if value == 0 {
                return Err(format!("{name} must be greater than 0"));
            }
            Ok(value)
        }
        Err(_) => Ok(default),
    }
}

fn parse_positive_u32(name: &str, default: u32) -> Result<u32, String> {
    match env::var(name) {
        Ok(raw) => {
            let value: u32 = raw
                .trim()
                .parse()
                .map_err(|_| format!("invalid {name}: {raw}"))?;
            if value == 0 {
                return Err(format!("{name} must be greater than 0"));
            }
            Ok(value)
        }
        Err(_) => Ok(default),
    }
}

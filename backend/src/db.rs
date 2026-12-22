use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::crypto::Crypto;
use crate::error::AppError;
use crate::models::{
    AgentPublic, AgentSummary, CreatedAgent, OperationLog, SecretMeta, SecretValue,
};

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|err| {
                tracing::error!("failed to create db directory: {err}");
                AppError::Internal
            })?;
        }
        let conn = Connection::open(path)?;
        init_schema(&conn)?;
        conn.execute_batch("PRAGMA journal_mode = WAL;")?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()?;
        init_schema(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, AppError> {
        self.conn.lock().map_err(|_| {
            tracing::error!("database mutex poisoned");
            AppError::Internal
        })
    }

    pub fn ensure_agent_tokens(&self, crypto: &Crypto) -> Result<(), AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id FROM agents WHERE token_hash IS NULL OR token_hash = '' OR token_ciphertext IS NULL OR token_ciphertext = ''",
        )?;
        let ids = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        for id in ids {
            let token = new_agent_token();
            conn.execute(
                "UPDATE agents SET token_hash = ?1, token_ciphertext = ?2 WHERE id = ?3",
                params![hash_token(&token), crypto.encrypt(&token)?, id],
            )?;
        }
        Ok(())
    }

    pub fn list_agents(&self) -> Result<Vec<AgentSummary>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, created_at, updated_at FROM agents ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;

        let mut agents = Vec::new();
        for row in rows {
            let (id, name, description, created_at, updated_at) = row?;
            let secret_keys = secret_keys_for(&conn, &id)?;
            agents.push(AgentSummary {
                id,
                name,
                description,
                created_at,
                updated_at,
                secret_keys,
            });
        }
        Ok(agents)
    }

    pub fn get_public(&self, id: &str) -> Result<AgentPublic, AppError> {
        let conn = self.lock()?;
        load_public(&conn, id)
    }

    pub fn agent_id_for_token(&self, token: &str) -> Result<Option<String>, AppError> {
        let conn = self.lock()?;
        let id = conn
            .query_row(
                "SELECT id FROM agents WHERE token_hash = ?1",
                params![hash_token(token)],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(id)
    }

    pub fn get_agent_token(&self, crypto: &Crypto, id: &str) -> Result<String, AppError> {
        let conn = self.lock()?;
        let ciphertext: Option<String> = conn
            .query_row(
                "SELECT token_ciphertext FROM agents WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(ciphertext) = ciphertext.filter(|v| !v.is_empty()) else {
            return Err(AppError::NotFound);
        };
        Ok(crypto.decrypt(&ciphertext)?)
    }

    pub fn list_secret_meta(&self, agent_id: &str) -> Result<Vec<SecretMeta>, AppError> {
        let conn = self.lock()?;
        ensure_agent(&conn, agent_id)?;
        let mut stmt = conn.prepare(
            "SELECT secret_key, created_at, updated_at FROM agent_secrets WHERE agent_id = ?1 ORDER BY secret_key COLLATE NOCASE",
        )?;
        let rows = stmt.query_map(params![agent_id], |row| {
            Ok(SecretMeta {
                key: row.get(0)?,
                created_at: row.get(1)?,
                updated_at: row.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_secret(
        &self,
        crypto: &Crypto,
        agent_id: &str,
        key: &str,
    ) -> Result<SecretValue, AppError> {
        let conn = self.lock()?;
        ensure_agent(&conn, agent_id)?;
        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT ciphertext, created_at, updated_at FROM agent_secrets WHERE agent_id = ?1 AND secret_key = ?2",
                params![agent_id, key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((ciphertext, created_at, updated_at)) = row else {
            return Err(AppError::NotFound);
        };
        Ok(SecretValue {
            key: key.to_string(),
            value: crypto.decrypt(&ciphertext)?,
            created_at,
            updated_at,
        })
    }

    pub fn create_secret(
        &self,
        crypto: &Crypto,
        agent_id: &str,
        key: &str,
        value: &str,
    ) -> Result<SecretMeta, AppError> {
        validate_secret_key(key)?;
        let conn = self.lock()?;
        ensure_agent(&conn, agent_id)?;
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM agent_secrets WHERE agent_id = ?1 AND secret_key = ?2)",
            params![agent_id, key],
            |row| row.get(0),
        )?;
        if exists {
            return Err(AppError::Conflict);
        }
        let now = Utc::now().to_rfc3339();
        insert_secret(&conn, crypto, agent_id, key, value, &now, &now)?;
        Ok(SecretMeta {
            key: key.to_string(),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn update_secret(
        &self,
        crypto: &Crypto,
        agent_id: &str,
        key: &str,
        value: &str,
    ) -> Result<SecretMeta, AppError> {
        validate_secret_key(key)?;
        let conn = self.lock()?;
        ensure_agent(&conn, agent_id)?;
        let created_at: Option<String> = conn
            .query_row(
                "SELECT created_at FROM agent_secrets WHERE agent_id = ?1 AND secret_key = ?2",
                params![agent_id, key],
                |row| row.get(0),
            )
            .optional()?;
        let Some(created_at) = created_at else {
            return Err(AppError::NotFound);
        };
        let now = Utc::now().to_rfc3339();
        let ciphertext = crypto.encrypt(value)?;
        conn.execute(
            "UPDATE agent_secrets SET ciphertext = ?1, updated_at = ?2 WHERE agent_id = ?3 AND secret_key = ?4",
            params![ciphertext, now, agent_id, key],
        )?;
        Ok(SecretMeta {
            key: key.to_string(),
            created_at,
            updated_at: now,
        })
    }

    pub fn delete_secret(&self, agent_id: &str, key: &str) -> Result<(), AppError> {
        let conn = self.lock()?;
        ensure_agent(&conn, agent_id)?;
        let changed = conn.execute(
            "DELETE FROM agent_secrets WHERE agent_id = ?1 AND secret_key = ?2",
            params![agent_id, key],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub fn create_agent(
        &self,
        crypto: &Crypto,
        name: &str,
        description: &str,
        secrets: &BTreeMap<String, String>,
    ) -> Result<CreatedAgent, AppError> {
        validate_secret_keys(name, secrets.keys())?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let token = new_agent_token();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO agents (id, name, description, token_hash, token_ciphertext, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                name.trim(),
                description,
                hash_token(&token),
                crypto.encrypt(&token)?,
                now,
                now
            ],
        )?;
        replace_secrets(&conn, crypto, &id, secrets)?;
        let agent = load_public(&conn, &id)?;
        Ok(CreatedAgent { agent, token })
    }

    pub fn update_agent(
        &self,
        crypto: &Crypto,
        id: &str,
        name: &str,
        description: &str,
        secrets: &BTreeMap<String, Option<String>>,
    ) -> Result<AgentPublic, AppError> {
        validate_secret_keys(name, secrets.keys())?;
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        let changed = conn.execute(
            "UPDATE agents SET name = ?1, description = ?2, updated_at = ?3 WHERE id = ?4",
            params![name.trim(), description, now, id],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound);
        }
        apply_secret_updates(&conn, crypto, id, secrets)?;
        load_public(&conn, id)
    }

    pub fn delete_agent(&self, id: &str) -> Result<(), AppError> {
        let conn = self.lock()?;
        let changed = conn.execute("DELETE FROM agents WHERE id = ?1", params![id])?;
        if changed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub fn append_log(
        &self,
        agent_id: Option<&str>,
        actor: &str,
        action: &str,
        target: &str,
    ) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO operation_logs (id, agent_id, actor, action, target, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                Uuid::new_v4().to_string(),
                agent_id,
                actor,
                action,
                target,
                Utc::now().to_rfc3339()
            ],
        )?;
        Ok(())
    }

    pub fn list_logs(&self, agent_id: Option<&str>) -> Result<Vec<OperationLog>, AppError> {
        let conn = self.lock()?;
        let mut logs = Vec::new();
        if let Some(agent_id) = agent_id {
            let mut stmt = conn.prepare(
                "SELECT id, agent_id, actor, action, target, created_at FROM operation_logs WHERE agent_id = ?1 ORDER BY created_at DESC LIMIT 200",
            )?;
            let rows = stmt.query_map(params![agent_id], map_log)?;
            for row in rows {
                logs.push(row?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, agent_id, actor, action, target, created_at FROM operation_logs ORDER BY created_at DESC LIMIT 200",
            )?;
            let rows = stmt.query_map([], map_log)?;
            for row in rows {
                logs.push(row?);
            }
        }
        Ok(logs)
    }

    /// Return stored ciphertext rows so tests can assert plaintext never lands in SQLite.
    pub fn raw_secret_ciphertexts(&self) -> Result<Vec<(String, String, String)>, AppError> {
        let conn = self.lock()?;
        let mut stmt =
            conn.prepare("SELECT agent_id, secret_key, ciphertext FROM agent_secrets")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn raw_secret_timestamps(&self) -> Result<Vec<(String, String, String)>, AppError> {
        let conn = self.lock()?;
        let mut stmt =
            conn.prepare("SELECT secret_key, created_at, updated_at FROM agent_secrets")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}

fn init_schema(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        CREATE TABLE IF NOT EXISTS agents (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            token_hash TEXT,
            token_ciphertext TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS agent_secrets (
            id TEXT PRIMARY KEY,
            agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
            secret_key TEXT NOT NULL,
            ciphertext TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT '',
            updated_at TEXT NOT NULL DEFAULT '',
            UNIQUE(agent_id, secret_key)
        );
        CREATE TABLE IF NOT EXISTS operation_logs (
            id TEXT PRIMARY KEY,
            agent_id TEXT,
            actor TEXT NOT NULL,
            action TEXT NOT NULL,
            target TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );
        ",
    )?;
    add_column_if_missing(conn, "agents", "token_hash", "TEXT")?;
    add_column_if_missing(conn, "agents", "token_ciphertext", "TEXT")?;
    add_column_if_missing(
        conn,
        "agent_secrets",
        "created_at",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    add_column_if_missing(
        conn,
        "agent_secrets",
        "updated_at",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE agent_secrets SET created_at = ?1 WHERE created_at IS NULL OR created_at = ''",
        params![now],
    )?;
    conn.execute(
        "UPDATE agent_secrets SET updated_at = created_at WHERE updated_at IS NULL OR updated_at = ''",
        [],
    )?;
    Ok(())
}

fn add_column_if_missing(
    conn: &Connection,
    table: &str,
    column: &str,
    decl: &str,
) -> Result<(), AppError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(Result::ok)
        .any(|name| name == column);
    if !exists {
        conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"),
            [],
        )?;
    }
    Ok(())
}

fn map_log(row: &rusqlite::Row<'_>) -> rusqlite::Result<OperationLog> {
    Ok(OperationLog {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        actor: row.get(2)?,
        action: row.get(3)?,
        target: row.get(4)?,
        created_at: row.get(5)?,
    })
}

fn load_public(conn: &Connection, id: &str) -> Result<AgentPublic, AppError> {
    let row = conn
        .query_row(
            "SELECT id, name, description, created_at, updated_at FROM agents WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((id, name, description, created_at, updated_at)) = row else {
        return Err(AppError::NotFound);
    };
    let secret_keys = secret_keys_for(conn, &id)?;
    Ok(AgentPublic {
        id,
        name,
        description,
        created_at,
        updated_at,
        secret_keys,
    })
}

fn ensure_agent(conn: &Connection, agent_id: &str) -> Result<(), AppError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM agents WHERE id = ?1)",
        params![agent_id],
        |row| row.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

fn secret_keys_for(conn: &Connection, agent_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT secret_key FROM agent_secrets WHERE agent_id = ?1 ORDER BY secret_key COLLATE NOCASE",
    )?;
    let rows = stmt.query_map(params![agent_id], |row| row.get::<_, String>(0))?;
    let mut keys = Vec::new();
    for row in rows {
        keys.push(row?);
    }
    Ok(keys)
}

fn replace_secrets(
    conn: &Connection,
    crypto: &Crypto,
    agent_id: &str,
    secrets: &BTreeMap<String, String>,
) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM agent_secrets WHERE agent_id = ?1",
        params![agent_id],
    )?;
    let now = Utc::now().to_rfc3339();
    for (key, value) in secrets {
        insert_secret(conn, crypto, agent_id, key, value, &now, &now)?;
    }
    Ok(())
}

fn apply_secret_updates(
    conn: &Connection,
    crypto: &Crypto,
    agent_id: &str,
    secrets: &BTreeMap<String, Option<String>>,
) -> Result<(), AppError> {
    let existing = secret_keys_for(conn, agent_id)?;
    for key in &existing {
        if !secrets.contains_key(key) {
            conn.execute(
                "DELETE FROM agent_secrets WHERE agent_id = ?1 AND secret_key = ?2",
                params![agent_id, key],
            )?;
        }
    }
    let now = Utc::now().to_rfc3339();
    for (key, value) in secrets {
        match value {
            None => {
                if !existing.iter().any(|existing_key| existing_key == key) {
                    return Err(AppError::BadRequest(
                        "cannot keep a secret that does not exist".into(),
                    ));
                }
            }
            Some(plaintext) => {
                if existing.iter().any(|existing_key| existing_key == key) {
                    let ciphertext = crypto.encrypt(plaintext)?;
                    conn.execute(
                        "UPDATE agent_secrets SET ciphertext = ?1, updated_at = ?2 WHERE agent_id = ?3 AND secret_key = ?4",
                        params![ciphertext, now, agent_id, key],
                    )?;
                } else {
                    insert_secret(conn, crypto, agent_id, key, plaintext, &now, &now)?;
                }
            }
        }
    }
    Ok(())
}

fn insert_secret(
    conn: &Connection,
    crypto: &Crypto,
    agent_id: &str,
    key: &str,
    value: &str,
    created_at: &str,
    updated_at: &str,
) -> Result<(), AppError> {
    let ciphertext = crypto.encrypt(value)?;
    conn.execute(
        "INSERT INTO agent_secrets (id, agent_id, secret_key, ciphertext, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            agent_id,
            key,
            ciphertext,
            created_at,
            updated_at
        ],
    )?;
    Ok(())
}

fn validate_secret_keys<'a, I>(name: &str, keys: I) -> Result<(), AppError>
where
    I: IntoIterator<Item = &'a String>,
{
    if name.trim().is_empty() {
        return Err(AppError::BadRequest("name is required".into()));
    }
    for key in keys {
        validate_secret_key(key)?;
    }
    Ok(())
}

fn validate_secret_key(key: &str) -> Result<(), AppError> {
    if key.trim().is_empty() {
        return Err(AppError::BadRequest("secret keys must not be empty".into()));
    }
    Ok(())
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn new_agent_token() -> String {
    let mut bytes = [0u8; 32];
    rand::Rng::fill_bytes(&mut rand::rng(), &mut bytes);
    hex::encode(bytes)
}

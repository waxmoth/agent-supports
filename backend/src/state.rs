use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use crate::crypto::Crypto;
use crate::db::Database;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub crypto: Crypto,
    pub admin_password: String,
    pub sessions: Arc<Mutex<HashSet<String>>>,
}

impl AppState {
    pub fn new(db: Database, crypto: Crypto, admin_password: String) -> Self {
        Self {
            db: Arc::new(db),
            crypto,
            admin_password,
            sessions: Arc::new(Mutex::new(HashSet::new())),
        }
    }
}

use std::collections::BTreeMap;

use agent_supports::crypto::Crypto;
use agent_supports::db::Database;

fn setup() -> (Database, Crypto, String, String) {
    let crypto = Crypto::from_key_bytes(&[0x22u8; 32]).unwrap();
    let db = Database::open_in_memory().unwrap();
    let created = db
        .create_agent(&crypto, "ops-bot", "manages own secrets", &BTreeMap::new())
        .unwrap();
    (db, crypto, created.agent.id, created.token)
}

#[test]
fn agent_creates_updates_and_deletes_own_secret() {
    let (db, crypto, agent_id, token) = setup();
    assert_eq!(
        db.agent_id_for_token(&token).unwrap().as_deref(),
        Some(agent_id.as_str())
    );

    let created = db
        .create_secret(&crypto, &agent_id, "api_key", "first-value")
        .unwrap();
    assert_eq!(created.key, "api_key");
    assert_eq!(created.created_at, created.updated_at);

    let updated = db
        .update_secret(&crypto, &agent_id, "api_key", "second-value")
        .unwrap();
    assert_eq!(updated.created_at, created.created_at);
    assert!(updated.updated_at >= created.updated_at);
    assert_eq!(
        db.get_secret(&crypto, &agent_id, "api_key").unwrap().value,
        "second-value"
    );

    db.delete_secret(&agent_id, "api_key").unwrap();
    assert!(db.get_secret(&crypto, &agent_id, "api_key").is_err());
}

#[test]
fn operation_logs_omit_secret_values() {
    let (db, crypto, agent_id, _) = setup();
    let secret = "must-not-appear-in-logs";
    db.create_secret(&crypto, &agent_id, "token", secret)
        .unwrap();
    db.append_log(Some(&agent_id), "agent", "secret.create", "token")
        .unwrap();
    let logs = db.list_logs(Some(&agent_id)).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].action, "secret.create");
    assert_eq!(logs[0].target, "token");
    let dumped = format!("{logs:?}");
    assert!(!dumped.contains(secret));
}

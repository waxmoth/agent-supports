use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use agent_supports::crypto::Crypto;
use agent_supports::db::Database;

fn test_crypto() -> Crypto {
    Crypto::from_key_bytes(&[0x11u8; 32]).unwrap()
}

#[test]
fn encrypt_decrypt_roundtrip() {
    let crypto = test_crypto();
    let plaintext = "tok_live_super_secret_abc123";
    let ciphertext = crypto.encrypt(plaintext).expect("encrypt");
    assert_ne!(ciphertext, plaintext);
    assert!(!ciphertext.contains(plaintext));
    let recovered = crypto.decrypt(&ciphertext).expect("decrypt");
    assert_eq!(recovered, plaintext);
}

#[test]
fn stored_rows_are_not_plaintext() {
    let dir = tempfile_dir();
    let db_path = dir.join("secrets.db");
    let crypto = test_crypto();
    let db = Database::open(&db_path).expect("open db");

    let secret_value = "sk-ant-plaintext-must-not-appear-in-sqlite";
    let mut secrets = BTreeMap::new();
    secrets.insert("api_key".to_string(), secret_value.to_string());
    let created = db
        .create_agent(&crypto, "writer-bot", "writes docs", &secrets)
        .expect("create agent");
    let agent = created.agent;
    assert_eq!(agent.secret_keys, vec!["api_key".to_string()]);
    assert!(!format!("{agent:?}").contains(secret_value));
    assert!(!created.token.is_empty());

    let recovered = db
        .get_secret(&crypto, &agent.id, "api_key")
        .expect("read secret");
    assert_eq!(recovered.value, secret_value);
    assert!(!recovered.created_at.is_empty());
    assert!(!recovered.updated_at.is_empty());

    let timestamps = db.raw_secret_timestamps().expect("timestamps");
    assert_eq!(timestamps.len(), 1);
    assert!(!timestamps[0].1.is_empty());
    assert!(!timestamps[0].2.is_empty());

    let rows = db.raw_secret_ciphertexts().expect("raw rows");
    assert_eq!(rows.len(), 1);
    let (_agent_id, key, ciphertext) = &rows[0];
    assert_eq!(key, "api_key");
    assert_ne!(ciphertext, secret_value);
    assert!(
        !ciphertext.contains(secret_value),
        "ciphertext column contained plaintext"
    );

    let db_bytes = fs::read(&db_path).expect("read sqlite file");
    let haystack = String::from_utf8_lossy(&db_bytes);
    assert!(
        !haystack.contains(secret_value),
        "plaintext secret was found in the SQLite file"
    );

    let wal_path = PathBuf::from(format!("{}-wal", db_path.display()));
    if wal_path.exists() {
        let wal_bytes = fs::read(&wal_path).expect("read wal");
        let wal_text = String::from_utf8_lossy(&wal_bytes);
        assert!(
            !wal_text.contains(secret_value),
            "plaintext secret was found in the SQLite WAL"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

fn tempfile_dir() -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("agent-supports-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

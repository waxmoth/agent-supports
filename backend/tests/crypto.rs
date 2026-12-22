use agent_supports::crypto::Crypto;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

fn test_crypto() -> Crypto {
    Crypto::from_key_bytes(&[7u8; 32]).unwrap()
}

#[test]
fn encrypt_decrypt_roundtrip() {
    let crypto = test_crypto();
    let secret = "sk-live-example-secret-value";
    let encoded = crypto.encrypt(secret).unwrap();
    assert_ne!(encoded, secret);
    assert!(!encoded.contains(secret));
    let decoded = crypto.decrypt(&encoded).unwrap();
    assert_eq!(decoded, secret);
}

#[test]
fn encrypt_uses_unique_nonces() {
    let crypto = test_crypto();
    let a = crypto.encrypt("same-secret").unwrap();
    let b = crypto.encrypt("same-secret").unwrap();
    assert_ne!(a, b);
    assert_eq!(crypto.decrypt(&a).unwrap(), "same-secret");
    assert_eq!(crypto.decrypt(&b).unwrap(), "same-secret");
}

#[test]
fn rejects_wrong_key_length() {
    assert!(Crypto::from_key_bytes(&[1u8; 16]).is_err());
}

#[test]
fn parses_hex_and_base64_keys() {
    let hex_key = "00".repeat(32);
    let from_hex = Crypto::from_env_value(&hex_key).unwrap();
    let encoded = from_hex.encrypt("hello").unwrap();
    assert_eq!(from_hex.decrypt(&encoded).unwrap(), "hello");

    let raw = [9u8; 32];
    let b64 = BASE64.encode(raw);
    let from_b64 = Crypto::from_env_value(&b64).unwrap();
    let encoded = from_b64.encrypt("world").unwrap();
    assert_eq!(from_b64.decrypt(&encoded).unwrap(), "world");
}

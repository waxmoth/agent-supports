use std::time::Duration;

use agent_supports::auth::AuthSettings;
use agent_supports::crypto::Crypto;
use agent_supports::db::Database;
use agent_supports::state::AppState;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

fn test_app(auth: AuthSettings) -> Router {
    let crypto = Crypto::from_key_bytes(&[0x33u8; 32]).unwrap();
    let db = Database::open_in_memory().unwrap();
    let state = AppState::with_auth(db, crypto, "review-admin-pass".into(), auth);
    agent_supports::app(state, &[])
}

async fn send(app: Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, body)
}

async fn login(app: Router, password: &str) -> (StatusCode, Value) {
    send(
        app,
        Request::builder()
            .method("POST")
            .uri("/api/admin/login")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "password": password }).to_string()))
            .unwrap(),
    )
    .await
}

async fn list_agents(app: Router, authorization: &str) -> StatusCode {
    send(
        app,
        Request::builder()
            .method("GET")
            .uri("/api/admin/agents")
            .header("authorization", authorization)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .0
}

async fn logout(app: Router, authorization: &str) -> StatusCode {
    send(
        app,
        Request::builder()
            .method("POST")
            .uri("/api/admin/logout")
            .header("authorization", authorization)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .0
}

#[tokio::test]
async fn logout_revokes_session_for_any_bearer_scheme_case() {
    let app = test_app(AuthSettings::default());
    let (status, body) = login(app.clone(), "review-admin-pass").await;
    assert_eq!(status, StatusCode::OK);
    let token = body["token"].as_str().unwrap().to_string();

    assert_eq!(
        list_agents(app.clone(), &format!("BEARER {token}")).await,
        StatusCode::OK
    );
    assert_eq!(
        logout(app.clone(), &format!("bearer {token}")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        list_agents(app.clone(), &format!("Bearer {token}")).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn admin_session_expires() {
    let app = test_app(AuthSettings {
        session_ttl: Duration::from_millis(40),
        login_max_failures: 5,
        login_lockout: Duration::from_secs(60),
    });
    let (status, body) = login(app.clone(), "review-admin-pass").await;
    assert_eq!(status, StatusCode::OK);
    let token = body["token"].as_str().unwrap().to_string();
    assert_eq!(
        list_agents(app.clone(), &format!("Bearer {token}")).await,
        StatusCode::OK
    );

    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(
        list_agents(app, &format!("Bearer {token}")).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn login_locks_out_after_repeated_failures() {
    let app = test_app(AuthSettings {
        session_ttl: Duration::from_secs(60),
        login_max_failures: 3,
        login_lockout: Duration::from_secs(60),
    });

    for _ in 0..3 {
        let (status, _) = login(app.clone(), "wrong-password").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    let (locked_wrong, body) = login(app.clone(), "wrong-password").await;
    assert_eq!(locked_wrong, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"], "too many login attempts");

    let (locked_right, _) = login(app, "review-admin-pass").await;
    assert_eq!(locked_right, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn successful_login_resets_failure_count() {
    let app = test_app(AuthSettings {
        session_ttl: Duration::from_secs(60),
        login_max_failures: 3,
        login_lockout: Duration::from_secs(60),
    });

    assert_eq!(
        login(app.clone(), "wrong-password").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(app.clone(), "wrong-password").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(app.clone(), "review-admin-pass").await.0,
        StatusCode::OK
    );
    assert_eq!(
        login(app.clone(), "wrong-password").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(app, "review-admin-pass").await.0,
        StatusCode::OK
    );
}

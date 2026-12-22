use agent_supports::app;
use agent_supports::config::Config;
use agent_supports::db::Database;
use agent_supports::state::AppState;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env().add_directive("agent_supports=info".parse().unwrap()),
        )
        .init();

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(1);
        }
    };

    let db = match Database::open(&config.db_path) {
        Ok(db) => db,
        Err(_) => {
            eprintln!("failed to open database");
            std::process::exit(1);
        }
    };

    let bind = config.bind;
    let cors = config.cors_origins.clone();
    let state = AppState::with_auth(db, config.crypto, config.admin_password, config.auth);
    state
        .db
        .ensure_agent_tokens(&state.crypto)
        .unwrap_or_else(|_| {
            eprintln!("failed to prepare agent tokens");
            std::process::exit(1);
        });
    let router = app(state, &cors);

    let listener = match tokio::net::TcpListener::bind(bind).await {
        Ok(l) => l,
        Err(err) => {
            eprintln!("failed to bind {bind}: {err}");
            std::process::exit(1);
        }
    };
    tracing::info!("agent-supports backend listening on http://{bind}");
    if let Err(err) = axum::serve(listener, router).await {
        eprintln!("server error: {err}");
        std::process::exit(1);
    }
}

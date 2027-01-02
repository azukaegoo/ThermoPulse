mod authentication;
mod devices;
mod routes;

pub mod config;
pub mod hardware;
pub mod migrations;
pub mod models;
pub mod realtime;
mod sessions;

use axum::{Extension, Router, extract::State, http::StatusCode, routing::get};

use axum_login::{
    AuthManagerLayerBuilder,
    tower_sessions::{Expiry, SessionManagerLayer, cookie::SameSite},
};

use sea_orm::DatabaseConnection;
use time::Duration;
use tower_sessions_sqlx_store::SqliteStore;

use authentication::Backend;
use config::PairingConfig;

pub async fn create_app(
    db: DatabaseConnection,
    secure_cookies: bool,
    pairing: Option<PairingConfig>,
) -> Result<Router, Box<dyn std::error::Error>> {
    // Configure SQLite session storage
    let session_store = SqliteStore::new(db.get_sqlite_connection_pool().clone());

    session_store.migrate().await?;

    // Configure session cookies
    let session_layer = SessionManagerLayer::new(session_store)
        .with_name("thermopulse_session")
        .with_secure(secure_cookies)
        .with_http_only(true)
        .with_same_site(SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(Duration::hours(8)))
        .with_always_save(true);

    // Configure authentication
    let auth_backend = Backend { db: db.clone() };

    let auth_layer = AuthManagerLayerBuilder::new(auth_backend, session_layer).build();

    // Initialize application
    let app = Router::new()
        .route("/health", get(health_check))
        .merge(routes::router())
        .layer(Extension(pairing))
        .layer(auth_layer)
        .with_state(db);

    Ok(app)
}

async fn health_check(State(db): State<DatabaseConnection>) -> Result<&'static str, StatusCode> {
    db.ping()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    Ok("ThermoPulse backend and database are running")
}

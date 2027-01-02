use axum::{
    Router,
    routing::{get, post},
};
use axum_login::login_required;
use sea_orm::DatabaseConnection;

use crate::{
    authentication::{self, Backend},
    devices, realtime, sessions,
};

pub fn router() -> Router<DatabaseConnection> {
    let protected_routes = Router::new()
        .route("/auth/me", get(authentication::current_user))
        .route("/auth/logout", post(authentication::logout))
        .route(
            "/devices",
            get(devices::get_devices).post(devices::register_device),
        )
        .route("/devices/{id}", get(devices::get_device))
        .route("/devices/{id}/sessions", post(sessions::start_session))
        .route(
            "/devices/{id}/sessions/active",
            get(sessions::get_active_session),
        )
        .route("/sessions/{id}/stop", post(sessions::stop_session))
        .route(
            "/sessions/{id}/readings/environment",
            get(sessions::get_environment_readings),
        )
        .route("/sessions/{id}/live", get(realtime::live_session))
        .route_layer(login_required!(Backend));

    let public_routes = Router::new()
        .route("/auth/register", post(authentication::register))
        .route("/auth/login", post(authentication::login));

    public_routes.merge(protected_routes)
}

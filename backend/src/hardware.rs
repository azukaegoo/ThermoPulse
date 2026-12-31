use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};

use chrono::Utc;

use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set};

use serde::Deserialize;
use subtle::ConstantTimeEq;

use crate::models::device;

#[derive(Clone)]
struct HardwareState {
    db: DatabaseConnection,
    gateway_token: String,
}

pub fn router(db: DatabaseConnection, gateway_token: String) -> Router {
    Router::new()
        .route("/heartbeat", post(heartbeat))
        .with_state(HardwareState { db, gateway_token })
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SensorReport {
    temperature: Option<bool>,
    humidity: Option<bool>,
    ecg: Option<bool>,
}

async fn heartbeat(
    State(state): State<HardwareState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, StatusCode> {
    // Authenticate the internal hardware gateway
    let token = headers
        .get("x-gateway-token")
        .and_then(|value| value.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    if state.gateway_token.is_empty()
        || !bool::from(token.as_bytes().ct_eq(state.gateway_token.as_bytes()))
    {
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Require successful device certificate verification
    let verified = headers
        .get("x-device-verified")
        .and_then(|value| value.to_str().ok());

    if verified != Some("SUCCESS") {
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Extract the device ID from the certificate subject
    let device_id = headers
        .get("x-device-subject")
        .and_then(|value| value.to_str().ok())
        .and_then(|subject| subject.strip_prefix("CN="))
        .ok_or(StatusCode::UNAUTHORIZED)?;

    if device_id.is_empty()
        || device_id.len() > 64
        || !device_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Parse the sensor availability report
    let report: SensorReport = if body.is_empty() {
        SensorReport::default()
    } else {
        serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?
    };

    // Find the registered device
    let registered_device = device::Entity::find_by_id(device_id.to_string())
        .one(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Update the last successful heartbeat
    let mut active_device: device::ActiveModel = registered_device.into();

    active_device.last_seen_at = Set(Some(Utc::now().to_rfc3339()));
    active_device.temperature_available = Set(report.temperature);
    active_device.humidity_available = Set(report.humidity);
    active_device.ecg_available = Set(report.ecg);

    active_device
        .update(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

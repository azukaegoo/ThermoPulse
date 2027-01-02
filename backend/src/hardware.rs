use axum::{
    Extension, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};

use chrono::{DateTime, SecondsFormat, Utc};

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set, SqlErr,
    TransactionTrait,
};

use serde::Deserialize;
use subtle::ConstantTimeEq;

use crate::models::{device, environment_reading, monitoring_session};
use crate::realtime::{LiveEvent, LiveUpdates};

#[derive(Clone)]
struct HardwareState {
    db: DatabaseConnection,
    gateway_token: String,
}

pub fn router(db: DatabaseConnection, gateway_token: String) -> Router {
    Router::new()
        .route("/heartbeat", post(heartbeat))
        .route("/readings/environment", post(receive_environment_reading))
        .with_state(HardwareState { db, gateway_token })
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SensorReport {
    temperature: Option<bool>,
    humidity: Option<bool>,
    ecg: Option<bool>,
}

fn authenticated_device_id(
    state: &HardwareState,
    headers: &HeaderMap,
) -> Result<String, StatusCode> {
    let token = headers
        .get("x-gateway-token")
        .and_then(|value| value.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    if state.gateway_token.is_empty()
        || !bool::from(token.as_bytes().ct_eq(state.gateway_token.as_bytes()))
    {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let verified = headers
        .get("x-device-verified")
        .and_then(|value| value.to_str().ok());

    if verified != Some("SUCCESS") {
        return Err(StatusCode::UNAUTHORIZED);
    }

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

    Ok(device_id.to_string())
}

async fn heartbeat(
    State(state): State<HardwareState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, StatusCode> {
    let device_id = authenticated_device_id(&state, &headers)?;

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvironmentReport {
    timestamp: String,
    temperature: Option<f64>,
    humidity: Option<f64>,
}
async fn receive_environment_reading(
    State(state): State<HardwareState>,
    headers: HeaderMap,
    updates: Option<Extension<LiveUpdates>>,
    body: Bytes,
) -> Result<StatusCode, StatusCode> {
    let device_id = authenticated_device_id(&state, &headers)?;

    let report: EnvironmentReport =
        serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;

    // Require at least one measurement
    if report.temperature.is_none() && report.humidity.is_none() {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Validate measurements
    if report.temperature.is_some_and(|value| !value.is_finite())
        || report
            .humidity
            .is_some_and(|value| !(0.0..=100.0).contains(&value))
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Validate the timestamp
    let timestamp = DateTime::parse_from_rfc3339(&report.timestamp)
        .map_err(|_| StatusCode::BAD_REQUEST)?
        .with_timezone(&Utc);

    let transaction = state
        .db
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Find the registered device
    let registered_device = device::Entity::find_by_id(device_id.clone())
        .one(&transaction)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Find the active monitoring session
    let session = monitoring_session::Entity::find()
        .filter(monitoring_session::Column::DeviceId.eq(device_id))
        .filter(monitoring_session::Column::UserId.eq(registered_device.user_id))
        .filter(monitoring_session::Column::EndedAt.is_null())
        .one(&transaction)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::CONFLICT)?;

    let started_at = DateTime::parse_from_rfc3339(&session.started_at)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .with_timezone(&Utc);

    if timestamp < started_at {
        return Err(StatusCode::CONFLICT);
    }

    // Store environmental reading
    let reading = environment_reading::ActiveModel {
        session_id: Set(session.id),
        timestamp: Set(timestamp.to_rfc3339_opts(SecondsFormat::Micros, true)),
        temperature: Set(report.temperature),
        humidity: Set(report.humidity),
        ..Default::default()
    };

    let stored_reading = reading.insert(&transaction).await.map_err(|error| {
        if matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
            StatusCode::CONFLICT
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;

    transaction
        .commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Publish the stored reading to connected dashboards
    if let Some(Extension(live_updates)) = updates {
        live_updates.publish(LiveEvent::EnvironmentReading {
            session_id: stored_reading.session_id,
            id: stored_reading.id,
            timestamp: stored_reading.timestamp,
            temperature: stored_reading.temperature,
            humidity: stored_reading.humidity,
        });
    }

    Ok(StatusCode::CREATED)
}

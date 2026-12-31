use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};

use chrono::{DateTime, Duration, Utc};

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set, SqlErr,
};

use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::{authentication::AuthSession, config::PairingConfig, models::device};

#[derive(Deserialize)]
pub struct RegisterDeviceRequest {
    pub name: String,
    pub device_id: String,
    pub pairing_code: String,
}

#[derive(Serialize, Default)]
pub struct SensorAvailability {
    pub temperature: Option<bool>,
    pub humidity: Option<bool>,
    pub ecg: Option<bool>,
}

#[derive(Serialize)]
pub struct DeviceResponse {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub last_seen_at: Option<String>,
    pub connection_status: String,
    pub sensors: SensorAvailability,
}

impl From<device::Model> for DeviceResponse {
    fn from(device: device::Model) -> Self {
        let status = connection_status(device.last_seen_at.as_deref(), Utc::now());

        let sensors = if status == "online" {
            SensorAvailability {
                temperature: device.temperature_available,
                humidity: device.humidity_available,
                ecg: device.ecg_available,
            }
        } else {
            SensorAvailability::default()
        };

        Self {
            id: device.id,
            name: device.name,
            created_at: device.created_at,
            last_seen_at: device.last_seen_at,
            connection_status: status.to_string(),
            sensors,
        }
    }
}
pub async fn register_device(
    auth_session: AuthSession,
    State(db): State<DatabaseConnection>,
    Extension(pairing): Extension<Option<PairingConfig>>,
    Json(payload): Json<RegisterDeviceRequest>,
) -> Result<(StatusCode, Json<DeviceResponse>), (StatusCode, &'static str)> {
    let user = auth_session
        .user()
        .await
        .ok_or((StatusCode::UNAUTHORIZED, "Authentication required"))?;

    let name = payload.name.trim().to_string();
    let device_id = payload.device_id.trim().to_string();

    if name.is_empty()
        || name.chars().count() > 80
        || device_id.is_empty()
        || device_id.len() > 64
        || !device_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        || device_id.eq_ignore_ascii_case("demo")
    {
        return Err((StatusCode::BAD_REQUEST, "Invalid device information"));
    }

    let pairing = pairing.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "Device pairing is not configured",
    ))?;

    let valid_code = bool::from(
        payload
            .pairing_code
            .as_bytes()
            .ct_eq(pairing.code.as_bytes()),
    );

    if device_id != pairing.device_id || !valid_code {
        return Err((StatusCode::FORBIDDEN, "Invalid device ID or pairing code"));
    }

    let new_device = device::ActiveModel {
        id: Set(device_id),
        user_id: Set(user.id),
        name: Set(name),
        created_at: Set(Utc::now().to_rfc3339()),
        ..Default::default()
    };

    let registered_device = new_device.insert(&db).await.map_err(|error| {
        if matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
            (StatusCode::CONFLICT, "Device already registered")
        } else {
            (StatusCode::INTERNAL_SERVER_ERROR, "Registration failed")
        }
    })?;

    Ok((
        StatusCode::CREATED,
        Json(DeviceResponse::from(registered_device)),
    ))
}

pub async fn get_devices(
    auth_session: AuthSession,
    State(db): State<DatabaseConnection>,
) -> Result<Json<Vec<DeviceResponse>>, StatusCode> {
    let user = auth_session.user().await.ok_or(StatusCode::UNAUTHORIZED)?;

    let devices = device::Entity::find()
        .filter(device::Column::UserId.eq(user.id))
        .all(&db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(
        devices.into_iter().map(DeviceResponse::from).collect(),
    ))
}

pub async fn get_device(
    auth_session: AuthSession,
    State(db): State<DatabaseConnection>,
    Path(device_id): Path<String>,
) -> Result<Json<DeviceResponse>, StatusCode> {
    let user = auth_session.user().await.ok_or(StatusCode::UNAUTHORIZED)?;

    let device = device::Entity::find_by_id(device_id)
        .filter(device::Column::UserId.eq(user.id))
        .one(&db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(DeviceResponse::from(device)))
}

pub(crate) fn connection_status(last_seen_at: Option<&str>, now: DateTime<Utc>) -> &'static str {
    let Some(timestamp) = last_seen_at else {
        return "not_connected";
    };

    let Ok(last_seen) = DateTime::parse_from_rfc3339(timestamp) else {
        return "offline";
    };

    let age = now.signed_duration_since(last_seen.with_timezone(&Utc));

    if age >= Duration::zero() && age <= Duration::seconds(15) {
        "online"
    } else {
        "offline"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_without_heartbeat_is_not_connected() {
        assert_eq!(connection_status(None, Utc::now()), "not_connected");
    }

    #[test]
    fn recent_heartbeat_is_online() {
        let now = Utc::now();
        let last_seen = now - Duration::seconds(5);

        assert_eq!(
            connection_status(Some(&last_seen.to_rfc3339()), now),
            "online"
        );
    }

    #[test]
    fn heartbeat_at_timeout_is_online() {
        let now = Utc::now();
        let last_seen = now - Duration::seconds(15);

        assert_eq!(
            connection_status(Some(&last_seen.to_rfc3339()), now),
            "online"
        );
    }

    #[test]
    fn online_device_reports_sensor_availability() {
        let device = device::Model {
            id: "TP-TEST-01".to_string(),
            user_id: 1,
            name: "Test Device".to_string(),
            created_at: Utc::now().to_rfc3339(),
            last_seen_at: Some(Utc::now().to_rfc3339()),
            temperature_available: Some(true),
            humidity_available: Some(false),
            ecg_available: Some(false),
        };

        let response = DeviceResponse::from(device);

        assert_eq!(response.connection_status, "online");
        assert_eq!(response.sensors.temperature, Some(true));
        assert_eq!(response.sensors.humidity, Some(false));
        assert_eq!(response.sensors.ecg, Some(false));
    }

    #[test]
    fn offline_device_does_not_report_stale_sensor_availability() {
        let device = device::Model {
            id: "TP-TEST-01".to_string(),
            user_id: 1,
            name: "Test Device".to_string(),
            created_at: Utc::now().to_rfc3339(),
            last_seen_at: Some((Utc::now() - Duration::seconds(60)).to_rfc3339()),
            temperature_available: Some(true),
            humidity_available: Some(false),
            ecg_available: Some(false),
        };

        let response = DeviceResponse::from(device);

        assert_eq!(response.connection_status, "offline");
        assert_eq!(response.sensors.temperature, None);
        assert_eq!(response.sensors.humidity, None);
        assert_eq!(response.sensors.ecg, None);
    }

    #[test]
    fn expired_heartbeat_is_offline() {
        let now = Utc::now();
        let last_seen = now - Duration::seconds(16);

        assert_eq!(
            connection_status(Some(&last_seen.to_rfc3339()), now),
            "offline"
        );
    }

    #[test]
    fn invalid_timestamp_is_offline() {
        assert_eq!(
            connection_status(Some("invalid-timestamp"), Utc::now()),
            "offline"
        );
    }

    #[test]
    fn future_heartbeat_is_offline() {
        let now = Utc::now();
        let last_seen = now + Duration::seconds(5);

        assert_eq!(
            connection_status(Some(&last_seen.to_rfc3339()), now),
            "offline"
        );
    }
}

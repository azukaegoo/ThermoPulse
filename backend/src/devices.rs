use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};

use chrono::Utc;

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

#[derive(Serialize)]
pub struct DeviceResponse {
    pub id: String,
    pub name: String,
    pub created_at: String,
}

impl From<device::Model> for DeviceResponse {
    fn from(device: device::Model) -> Self {
        Self {
            id: device.id,
            name: device.name,
            created_at: device.created_at,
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

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use chrono::Utc;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set, SqlErr, sea_query::Expr,
};

use serde::Serialize;

use crate::{
    authentication::AuthSession,
    devices::connection_status,
    models::{device, environment_reading, monitoring_session},
};

type SessionError = (StatusCode, &'static str);

#[derive(Serialize)]
pub struct SessionResponse {
    pub id: i32,
    pub device_id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
}

#[derive(Serialize)]
pub struct EnvironmentReadingResponse {
    pub timestamp: String,
    pub temperature: Option<f64>,
    pub humidity: Option<f64>,
}

impl From<monitoring_session::Model> for SessionResponse {
    fn from(session: monitoring_session::Model) -> Self {
        Self {
            id: session.id,
            device_id: session.device_id,
            started_at: session.started_at,
            ended_at: session.ended_at,
        }
    }
}

fn database_error(_: DbErr) -> SessionError {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database operation failed",
    )
}

// Verify device ownership
async fn owned_device(
    db: &DatabaseConnection,
    user_id: i32,
    device_id: &str,
) -> Result<device::Model, SessionError> {
    device::Entity::find_by_id(device_id.to_string())
        .filter(device::Column::UserId.eq(user_id))
        .one(db)
        .await
        .map_err(database_error)?
        .ok_or((StatusCode::NOT_FOUND, "Device not found"))
}

// Start monitoring session
pub async fn start_session(
    State(db): State<DatabaseConnection>,
    auth_session: AuthSession,
    Path(device_id): Path<String>,
) -> Result<(StatusCode, Json<SessionResponse>), SessionError> {
    let user = auth_session
        .user()
        .await
        .ok_or((StatusCode::UNAUTHORIZED, "Authentication required"))?;

    let device = owned_device(&db, user.id, &device_id).await?;

    // Check device connectivity
    if connection_status(device.last_seen_at.as_deref(), Utc::now()) != "online" {
        return Err((StatusCode::CONFLICT, "Device is not online"));
    }

    // Require at least one available sensor
    if device.temperature_available != Some(true)
        && device.humidity_available != Some(true)
        && device.ecg_available != Some(true)
    {
        return Err((StatusCode::CONFLICT, "No available sensors"));
    }

    let session = monitoring_session::ActiveModel {
        user_id: Set(user.id),
        device_id: Set(device_id),
        started_at: Set(Utc::now().to_rfc3339()),
        ended_at: Set(None),
        ..Default::default()
    };

    let session = session.insert(&db).await.map_err(|error| {
        if matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
            (
                StatusCode::CONFLICT,
                "An active monitoring session already exists",
            )
        } else {
            database_error(error)
        }
    })?;

    Ok((StatusCode::CREATED, Json(SessionResponse::from(session))))
}

// Retrieve the active session for a device
pub async fn get_active_session(
    State(db): State<DatabaseConnection>,
    auth_session: AuthSession,
    Path(device_id): Path<String>,
) -> Result<Json<Option<SessionResponse>>, SessionError> {
    let user = auth_session
        .user()
        .await
        .ok_or((StatusCode::UNAUTHORIZED, "Authentication required"))?;

    owned_device(&db, user.id, &device_id).await?;

    let session = monitoring_session::Entity::find()
        .filter(monitoring_session::Column::UserId.eq(user.id))
        .filter(monitoring_session::Column::DeviceId.eq(device_id))
        .filter(monitoring_session::Column::EndedAt.is_null())
        .one(&db)
        .await
        .map_err(database_error)?;

    Ok(Json(session.map(SessionResponse::from)))
}

// Stop monitoring session
pub async fn stop_session(
    State(db): State<DatabaseConnection>,
    auth_session: AuthSession,
    Path(session_id): Path<i32>,
) -> Result<Json<SessionResponse>, SessionError> {
    let user = auth_session
        .user()
        .await
        .ok_or((StatusCode::UNAUTHORIZED, "Authentication required"))?;

    monitoring_session::Entity::update_many()
        .col_expr(
            monitoring_session::Column::EndedAt,
            Expr::value(Utc::now().to_rfc3339()),
        )
        .filter(monitoring_session::Column::Id.eq(session_id))
        .filter(monitoring_session::Column::UserId.eq(user.id))
        .filter(monitoring_session::Column::EndedAt.is_null())
        .exec(&db)
        .await
        .map_err(database_error)?;

    let session = monitoring_session::Entity::find_by_id(session_id)
        .filter(monitoring_session::Column::UserId.eq(user.id))
        .one(&db)
        .await
        .map_err(database_error)?
        .ok_or((StatusCode::NOT_FOUND, "Monitoring session not found"))?;

    Ok(Json(SessionResponse::from(session)))
}

pub async fn get_environment_readings(
    State(db): State<DatabaseConnection>,
    auth_session: AuthSession,
    Path(session_id): Path<i32>,
) -> Result<Json<Vec<EnvironmentReadingResponse>>, SessionError> {
    let user = auth_session
        .user()
        .await
        .ok_or((StatusCode::UNAUTHORIZED, "Authentication required"))?;

    // Verify session ownership
    let session = monitoring_session::Entity::find_by_id(session_id)
        .filter(monitoring_session::Column::UserId.eq(user.id))
        .one(&db)
        .await
        .map_err(database_error)?
        .ok_or((StatusCode::NOT_FOUND, "Monitoring session not found"))?;

    // Retrieve recent environmental readings
    let mut readings = environment_reading::Entity::find()
        .filter(environment_reading::Column::SessionId.eq(session.id))
        .order_by_desc(environment_reading::Column::Timestamp)
        .limit(120)
        .all(&db)
        .await
        .map_err(database_error)?;

    // Arrange readings in chronological order
    readings.reverse();

    let response = readings
        .into_iter()
        .map(|reading| EnvironmentReadingResponse {
            timestamp: reading.timestamp,
            temperature: reading.temperature,
            humidity: reading.humidity,
        })
        .collect();

    Ok(Json(response))
}

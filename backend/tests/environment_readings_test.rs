use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};

use chrono::{Duration, SecondsFormat, Utc};

use sea_orm::{ActiveModelTrait, ConnectOptions, Database, EntityTrait, Set};

use sea_orm_migration::MigratorTrait;
use serde_json::{Value, json};
use tower::ServiceExt;

use thermopulse_backend::{
    hardware,
    migrations::Migrator,
    models::{device, environment_reading, monitoring_session, user},
};

const DEVICE_ID: &str = "TP-TEST-01";
const GATEWAY_TOKEN: &str = "test-gateway-secret";

async fn send_reading(app: &Router, token: &str, payload: &Value) -> StatusCode {
    let request = Request::builder()
        .method("POST")
        .uri("/readings/environment")
        .header("Content-Type", "application/json")
        .header("x-gateway-token", token)
        .header("x-device-subject", format!("CN={DEVICE_ID}"))
        .header("x-device-verified", "SUCCESS")
        .body(Body::from(payload.to_string()))
        .unwrap();

    app.clone().oneshot(request).await.unwrap().status()
}

#[tokio::test]
async fn test_environment_readings() {
    // Configure the test database
    let mut options = ConnectOptions::new("sqlite::memory:");

    options.max_connections(1);

    let db = Database::connect(options).await.unwrap();

    Migrator::up(&db, None).await.unwrap();

    // Create test user
    let owner = user::ActiveModel {
        name: Set("Test User".to_string()),
        email: Set("test@example.com".to_string()),
        password_hash: Set("unused-test-hash".to_string()),
        created_at: Set(Utc::now().to_rfc3339()),
        ..Default::default()
    }
    .insert(&db)
    .await
    .unwrap();

    // Create test device
    device::ActiveModel {
        id: Set(DEVICE_ID.to_string()),
        user_id: Set(owner.id),
        name: Set("Test Device".to_string()),
        created_at: Set(Utc::now().to_rfc3339()),
        last_seen_at: Set(Some(Utc::now().to_rfc3339())),
        temperature_available: Set(Some(true)),
        humidity_available: Set(Some(false)),
        ecg_available: Set(Some(false)),
    }
    .insert(&db)
    .await
    .unwrap();

    let app = hardware::router(db.clone(), GATEWAY_TOKEN.to_string());

    let timestamp = Utc::now().to_rfc3339_opts(SecondsFormat::Micros, true);

    let payload = json!({
        "timestamp": timestamp.clone(),
        "temperature": 24.5,
        "humidity": null
    });

    // Reject invalid gateway token
    assert_eq!(
        send_reading(&app, "invalid-token", &payload).await,
        StatusCode::UNAUTHORIZED
    );

    // Reject reading without an active session
    assert_eq!(
        send_reading(&app, GATEWAY_TOKEN, &payload).await,
        StatusCode::CONFLICT
    );

    // Create an active monitoring session
    let session = monitoring_session::ActiveModel {
        user_id: Set(owner.id),
        device_id: Set(DEVICE_ID.to_string()),
        started_at: Set((Utc::now() - Duration::seconds(5)).to_rfc3339()),
        ended_at: Set(None),
        ..Default::default()
    }
    .insert(&db)
    .await
    .unwrap();

    // Reject invalid measurements
    let invalid_payload = json!({
        "timestamp": timestamp.clone(),
        "temperature": null,
        "humidity": 120.0
    });

    assert_eq!(
        send_reading(&app, GATEWAY_TOKEN, &invalid_payload).await,
        StatusCode::BAD_REQUEST
    );

    // Accept valid reading
    assert_eq!(
        send_reading(&app, GATEWAY_TOKEN, &payload).await,
        StatusCode::CREATED
    );

    // Confirm reading was stored correctly
    let readings = environment_reading::Entity::find().all(&db).await.unwrap();

    assert_eq!(readings.len(), 1);
    assert_eq!(readings[0].session_id, session.id);
    assert_eq!(readings[0].temperature, Some(24.5));
    assert_eq!(readings[0].humidity, None);
    assert_eq!(readings[0].timestamp, timestamp);

    // Reject duplicate reading
    assert_eq!(
        send_reading(&app, GATEWAY_TOKEN, &payload).await,
        StatusCode::CONFLICT
    );

    // End the monitoring session
    let mut active_session: monitoring_session::ActiveModel = session.into();

    active_session.ended_at = Set(Some(Utc::now().to_rfc3339()));

    active_session.update(&db).await.unwrap();

    // Reject new readings after the session has ended
    let new_payload = json!({
        "timestamp": (Utc::now() + Duration::seconds(1))
            .to_rfc3339_opts(SecondsFormat::Micros, true),
        "temperature": 25.0,
        "humidity": null
    });

    assert_eq!(
        send_reading(&app, GATEWAY_TOKEN, &new_payload).await,
        StatusCode::CONFLICT
    );

    // Confirm only one reading was stored
    let readings = environment_reading::Entity::find().all(&db).await.unwrap();

    assert_eq!(readings.len(), 1);
}

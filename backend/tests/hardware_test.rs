use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};

use chrono::Utc;

use sea_orm::{ActiveModelTrait, ConnectOptions, Database, EntityTrait, Set};

use sea_orm_migration::MigratorTrait;
use tower::ServiceExt;

use thermopulse_backend::{
    hardware,
    migrations::Migrator,
    models::{device, user},
};

const DEVICE_ID: &str = "TP-TEST-01";
const GATEWAY_TOKEN: &str = "test-gateway-secret";

async fn send_heartbeat(app: &Router, token: &str, subject: &str, verified: &str) -> StatusCode {
    let request = Request::builder()
        .method("POST")
        .uri("/heartbeat")
        .header("x-gateway-token", token)
        .header("x-device-subject", subject)
        .header("x-device-verified", verified)
        .body(Body::empty())
        .unwrap();

    app.clone().oneshot(request).await.unwrap().status()
}

async fn send_sensor_report(app: &Router, payload: &str) -> StatusCode {
    let request = Request::builder()
        .method("POST")
        .uri("/heartbeat")
        .header("Content-Type", "application/json")
        .header("x-gateway-token", GATEWAY_TOKEN)
        .header("x-device-subject", format!("CN={DEVICE_ID}"))
        .header("x-device-verified", "SUCCESS")
        .body(Body::from(payload.to_string()))
        .unwrap();

    app.clone().oneshot(request).await.unwrap().status()
}

#[tokio::test]
async fn test_device_heartbeat() {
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
        last_seen_at: Set(None),
        temperature_available: Set(None),
        humidity_available: Set(None),
        ecg_available: Set(None),
    }
    .insert(&db)
    .await
    .unwrap();

    let app = hardware::router(db.clone(), GATEWAY_TOKEN.to_string());

    // Reject invalid gateway token
    let status = send_heartbeat(&app, "incorrect-token", "CN=TP-TEST-01", "SUCCESS").await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Reject unverified certificate
    let status = send_heartbeat(&app, GATEWAY_TOKEN, "CN=TP-TEST-01", "NONE").await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Reject unregistered device
    let status = send_heartbeat(&app, GATEWAY_TOKEN, "CN=UNKNOWN-DEVICE", "SUCCESS").await;

    assert_eq!(status, StatusCode::NOT_FOUND);

    // Confirm rejected requests did not update the device
    let stored_device = device::Entity::find_by_id(DEVICE_ID)
        .one(&db)
        .await
        .unwrap()
        .unwrap();

    assert!(stored_device.last_seen_at.is_none());

    // Accept valid heartbeat
    let status = send_heartbeat(&app, GATEWAY_TOKEN, "CN=TP-TEST-01", "SUCCESS").await;

    assert_eq!(status, StatusCode::NO_CONTENT);

    // Verify that the heartbeat was stored
    let stored_device = device::Entity::find_by_id(DEVICE_ID)
        .one(&db)
        .await
        .unwrap()
        .unwrap();

    assert!(stored_device.last_seen_at.is_some());

    //testing a valid sensor report
    let payload = r#"{
    "temperature": true,
    "humidity": false,
    "ecg": false
}"#;

    assert_eq!(
        send_sensor_report(&app, payload).await,
        StatusCode::NO_CONTENT
    );

    let stored_device = device::Entity::find_by_id(DEVICE_ID)
        .one(&db)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stored_device.temperature_available, Some(true));
    assert_eq!(stored_device.humidity_available, Some(false));
    assert_eq!(stored_device.ecg_available, Some(false));

    //testing an invalid sensor report
    let invalid_payload = r#"{
    "temperature": "invalid",
    "humidity": false,
    "ecg": false
    }"#;

    assert_eq!(
        send_sensor_report(&app, invalid_payload).await,
        StatusCode::BAD_REQUEST
    );

    let unchanged_device = device::Entity::find_by_id(DEVICE_ID)
        .one(&db)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(unchanged_device.temperature_available, Some(true));
    assert_eq!(unchanged_device.humidity_available, Some(false));
    assert_eq!(unchanged_device.ecg_available, Some(false));

    assert_eq!(unchanged_device.last_seen_at, stored_device.last_seen_at);

    // testing unknown sensor availability
    let unknown_payload = r#"{
    "temperature": true,
    "humidity": null,
    "ecg": null
    }"#;

    assert_eq!(
        send_sensor_report(&app, unknown_payload).await,
        StatusCode::NO_CONTENT
    );

    let stored_device = device::Entity::find_by_id(DEVICE_ID)
        .one(&db)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stored_device.temperature_available, Some(true));
    assert_eq!(stored_device.humidity_available, None);
    assert_eq!(stored_device.ecg_available, None);

    // test backward compability
    assert_eq!(send_sensor_report(&app, "").await, StatusCode::NO_CONTENT);

    let stored_device = device::Entity::find_by_id(DEVICE_ID)
        .one(&db)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(stored_device.temperature_available, None);
    assert_eq!(stored_device.humidity_available, None);
    assert_eq!(stored_device.ecg_available, None);
}

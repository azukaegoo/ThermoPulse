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
}

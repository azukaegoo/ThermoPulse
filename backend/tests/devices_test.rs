use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};

use sea_orm::{ConnectOptions, Database};
use sea_orm_migration::MigratorTrait;
use serde_json::{Value, json};
use tower::ServiceExt;

use thermopulse_backend::{config::PairingConfig, create_app, migrations::Migrator};

const DEVICE_ID: &str = "TP-TEST-01";
const PAIRING_CODE: &str = "00112233445566778899aabbccddeeff";
const PASSWORD: &str = "TestPassword123456!";

async fn setup(pairing_enabled: bool) -> Router {
    let mut options = ConnectOptions::new("sqlite::memory:");

    options.max_connections(1);

    let db = Database::connect(options).await.unwrap();

    Migrator::up(&db, None).await.unwrap();

    let pairing = if pairing_enabled {
        Some(PairingConfig {
            device_id: DEVICE_ID.to_string(),
            code: PAIRING_CODE.to_string(),
        })
    } else {
        None
    };

    create_app(db, false, pairing).await.unwrap()
}

async fn request(
    app: &Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    payload: Option<Value>,
) -> Response {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }

    let body = match payload {
        Some(payload) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");

            Body::from(payload.to_string())
        }
        None => Body::empty(),
    };

    let request = builder.body(body).unwrap();

    app.clone().oneshot(request).await.unwrap()
}

async fn sign_in(app: &Router, email: &str) -> String {
    let response = request(
        app,
        "POST",
        "/auth/register",
        None,
        Some(json!({
            "name": "Test User",
            "email": email,
            "password": PASSWORD
        })),
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);

    let response = request(
        app,
        "POST",
        "/auth/login",
        None,
        Some(json!({
            "email": email,
            "password": PASSWORD
        })),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);

    response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with("thermopulse_session="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

fn device_payload() -> Value {
    json!({
        "name": "Living Room",
        "device_id": DEVICE_ID,
        "pairing_code": PAIRING_CODE
    })
}

async fn register_device(app: &Router, cookie: Option<&str>, payload: Value) -> Response {
    request(app, "POST", "/devices", cookie, Some(payload)).await
}

// Successful device registration
#[tokio::test]
async fn test_register_device_success() {
    let app = setup(true).await;

    let cookie = sign_in(&app, "user@example.com").await;

    let response = register_device(&app, Some(&cookie), device_payload()).await;

    assert_eq!(response.status(), StatusCode::CREATED);

    let body = to_bytes(response.into_body(), 4096).await.unwrap();

    let device: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(device["id"], DEVICE_ID);
    assert_eq!(device["name"], "Living Room");

    // Pairing credentials must not be returned
    assert!(device.get("pairing_code").is_none());
}

// Registration without authentication
#[tokio::test]
async fn test_register_device_unauthorized() {
    let app = setup(true).await;

    let response = register_device(&app, None, device_payload()).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

// Incorrect pairing code
#[tokio::test]
async fn test_invalid_pairing_code() {
    let app = setup(true).await;

    let cookie = sign_in(&app, "user@example.com").await;

    let mut payload = device_payload();
    payload["pairing_code"] = json!("incorrect-code");

    let response = register_device(&app, Some(&cookie), payload).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

// Unknown device ID
#[tokio::test]
async fn test_invalid_device_id() {
    let app = setup(true).await;

    let cookie = sign_in(&app, "user@example.com").await;

    let mut payload = device_payload();
    payload["device_id"] = json!("TP-UNKNOWN-01");

    let response = register_device(&app, Some(&cookie), payload).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

// Duplicate registration
#[tokio::test]
async fn test_duplicate_device() {
    let app = setup(true).await;

    let cookie = sign_in(&app, "user@example.com").await;

    let first = register_device(&app, Some(&cookie), device_payload()).await;

    assert_eq!(first.status(), StatusCode::CREATED);

    let second = register_device(&app, Some(&cookie), device_payload()).await;

    assert_eq!(second.status(), StatusCode::CONFLICT);
}

// Empty device name
#[tokio::test]
async fn test_empty_device_name() {
    let app = setup(true).await;

    let cookie = sign_in(&app, "user@example.com").await;

    let mut payload = device_payload();
    payload["name"] = json!("");

    let response = register_device(&app, Some(&cookie), payload).await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

// Retrieve registered devices
#[tokio::test]
async fn test_get_devices() {
    let app = setup(true).await;

    let cookie = sign_in(&app, "user@example.com").await;

    let response = register_device(&app, Some(&cookie), device_payload()).await;

    assert_eq!(response.status(), StatusCode::CREATED);

    let response = request(&app, "GET", "/devices", Some(&cookie), None).await;

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), 4096).await.unwrap();

    let devices: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(devices.as_array().unwrap().len(), 1);
    assert_eq!(devices[0]["id"], DEVICE_ID);
}

// Prevent access to another user's device
#[tokio::test]
async fn test_device_ownership() {
    let app = setup(true).await;

    let owner = sign_in(&app, "owner@example.com").await;
    let other = sign_in(&app, "other@example.com").await;

    let response = register_device(&app, Some(&owner), device_payload()).await;

    assert_eq!(response.status(), StatusCode::CREATED);

    let uri = format!("/devices/{DEVICE_ID}");

    let response = request(&app, "GET", &uri, Some(&owner), None).await;

    assert_eq!(response.status(), StatusCode::OK);

    let response = request(&app, "GET", &uri, Some(&other), None).await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

// Missing pairing configuration
#[tokio::test]
async fn test_pairing_not_configured() {
    let app = setup(false).await;

    let cookie = sign_in(&app, "user@example.com").await;

    let response = register_device(&app, Some(&cookie), device_payload()).await;

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

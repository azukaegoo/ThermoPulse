use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};

use chrono::{Duration, Utc};

use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectOptions, Database, DatabaseConnection, EntityTrait,
    QueryFilter, Set,
};

use sea_orm_migration::MigratorTrait;
use serde_json::{Value, json};
use tower::ServiceExt;

use thermopulse_backend::{
    create_app,
    migrations::Migrator,
    models::{device, user},
};

const DEVICE_ID: &str = "TP-TEST-01";
const PASSWORD: &str = "Thermopulse-Test-Password-123";

// Send an HTTP request to the application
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

    let body = if let Some(payload) = payload {
        builder = builder.header(header::CONTENT_TYPE, "application/json");

        Body::from(payload.to_string())
    } else {
        Body::empty()
    };

    app.clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap()
}

// Read JSON response
async fn read_json(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), 1_048_576).await.unwrap();

    serde_json::from_slice(&bytes).unwrap()
}

// Register and authenticate a test user
async fn register_and_login(app: &Router, db: &DatabaseConnection, email: &str) -> (i32, String) {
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

    let cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with("thermopulse_session="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let user = user::Entity::find()
        .filter(user::Column::Email.eq(email))
        .one(db)
        .await
        .unwrap()
        .unwrap();

    (user.id, cookie)
}

// Insert a test device
async fn seed_device(
    db: &DatabaseConnection,
    user_id: i32,
    device_id: &str,
    online: bool,
    temperature_available: Option<bool>,
) {
    let last_seen = if online {
        Utc::now()
    } else {
        Utc::now() - Duration::seconds(60)
    };

    device::ActiveModel {
        id: Set(device_id.to_string()),
        user_id: Set(user_id),
        name: Set("Test Device".to_string()),
        created_at: Set(Utc::now().to_rfc3339()),
        last_seen_at: Set(Some(last_seen.to_rfc3339())),
        temperature_available: Set(temperature_available),
        humidity_available: Set(Some(false)),
        ecg_available: Set(Some(false)),
    }
    .insert(db)
    .await
    .unwrap();
}

// Initialize isolated test database
async fn setup() -> (Router, DatabaseConnection, i32, String) {
    let mut options = ConnectOptions::new("sqlite::memory:");

    options.max_connections(1);

    let db = Database::connect(options).await.unwrap();

    Migrator::up(&db, None).await.unwrap();

    let app = create_app(db.clone(), false, None).await.unwrap();

    let (user_id, cookie) = register_and_login(&app, &db, "owner@example.com").await;

    seed_device(&db, user_id, DEVICE_ID, true, Some(true)).await;

    (app, db, user_id, cookie)
}

#[tokio::test]
async fn test_session_lifecycle() {
    let (app, _, _, cookie) = setup().await;

    let response = request(
        &app,
        "POST",
        "/devices/TP-TEST-01/sessions",
        Some(&cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);

    let session = read_json(response).await;
    let session_id = session["id"].as_i64().unwrap();

    assert!(session["ended_at"].is_null());

    // Retrieve active session
    let response = request(
        &app,
        "GET",
        "/devices/TP-TEST-01/sessions/active",
        Some(&cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);

    let active = read_json(response).await;

    assert_eq!(active["id"], session["id"]);

    // Stop session
    let stop_uri = format!("/sessions/{session_id}/stop");

    let response = request(&app, "POST", &stop_uri, Some(&cookie), None).await;

    assert_eq!(response.status(), StatusCode::OK);

    let stopped = read_json(response).await;

    assert!(stopped["ended_at"].is_string());

    // Repeated stop must preserve the end timestamp
    let response = request(&app, "POST", &stop_uri, Some(&cookie), None).await;

    assert_eq!(response.status(), StatusCode::OK);

    let repeated = read_json(response).await;

    assert_eq!(repeated["ended_at"], stopped["ended_at"]);

    // No active session remains
    let response = request(
        &app,
        "GET",
        "/devices/TP-TEST-01/sessions/active",
        Some(&cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert!(read_json(response).await.is_null());

    // A new session can now start
    let response = request(
        &app,
        "POST",
        "/devices/TP-TEST-01/sessions",
        Some(&cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn test_duplicate_active_session() {
    let (app, db, user_id, cookie) = setup().await;

    seed_device(&db, user_id, "TP-TEST-02", true, Some(true)).await;

    for (device_id, expected) in [
        ("TP-TEST-01", StatusCode::CREATED),
        ("TP-TEST-01", StatusCode::CONFLICT),
        ("TP-TEST-02", StatusCode::CONFLICT),
    ] {
        let response = request(
            &app,
            "POST",
            &format!("/devices/{device_id}/sessions"),
            Some(&cookie),
            None,
        )
        .await;

        assert_eq!(response.status(), expected);
    }
}

#[tokio::test]
async fn test_offline_device() {
    let (app, db, user_id, cookie) = setup().await;

    seed_device(&db, user_id, "TP-OFFLINE", false, Some(true)).await;

    let response = request(
        &app,
        "POST",
        "/devices/TP-OFFLINE/sessions",
        Some(&cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_no_available_sensors() {
    let (app, db, user_id, cookie) = setup().await;

    seed_device(&db, user_id, "TP-NO-SENSORS", true, Some(false)).await;

    let response = request(
        &app,
        "POST",
        "/devices/TP-NO-SENSORS/sessions",
        Some(&cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_unauthorized_session_access() {
    let (app, _, _, _) = setup().await;

    for (method, uri) in [
        ("POST", "/devices/TP-TEST-01/sessions"),
        ("GET", "/devices/TP-TEST-01/sessions/active"),
        ("POST", "/sessions/1/stop"),
    ] {
        let response = request(&app, method, uri, None, None).await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn test_session_ownership() {
    let (app, db, _, owner_cookie) = setup().await;

    let (_, other_cookie) = register_and_login(&app, &db, "other@example.com").await;

    let response = request(
        &app,
        "POST",
        "/devices/TP-TEST-01/sessions",
        Some(&owner_cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);

    let session = read_json(response).await;
    let session_id = session["id"].as_i64().unwrap();

    let stop_uri = format!("/sessions/{session_id}/stop");

    for (method, uri) in [
        ("POST", "/devices/TP-TEST-01/sessions"),
        ("GET", "/devices/TP-TEST-01/sessions/active"),
        ("POST", stop_uri.as_str()),
    ] {
        let response = request(&app, method, uri, Some(&other_cookie), None).await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    // Verify that the owner's session is still active
    let response = request(
        &app,
        "GET",
        "/devices/TP-TEST-01/sessions/active",
        Some(&owner_cookie),
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(read_json(response).await["id"], session["id"]);
}

use argon2::{
    Argon2,
    password_hash::{PasswordVerifier, phc::PasswordHash},
};

use axum::{
    Router,
    body::Body,
    body::to_bytes,
    http::header::{COOKIE, SET_COOKIE},
    http::{Request, StatusCode},
    response::Response,
};

use sea_orm::{ConnectOptions, Database, DatabaseConnection, EntityTrait};

use sea_orm_migration::MigratorTrait;
use serde_json::{Value, json};
use tower::ServiceExt;

use thermopulse_backend::{create_app, migrations::Migrator, models::user};

async fn setup() -> (Router, DatabaseConnection) {
    let mut options = ConnectOptions::new("sqlite::memory:");

    options.max_connections(1);

    let db = Database::connect(options).await.unwrap();

    Migrator::up(&db, None).await.unwrap();

    let app = create_app(db.clone(), false, None).await.unwrap();

    (app, db)
}

async fn register(app: &Router, payload: Value) -> StatusCode {
    let request = Request::builder()
        .method("POST")
        .uri("/auth/register")
        .header("Content-Type", "application/json")
        .body(Body::from(payload.to_string()))
        .unwrap();

    app.clone().oneshot(request).await.unwrap().status()
}

async fn login(app: &Router, email: &str, password: &str) -> Response {
    let request = Request::builder()
        .method("POST")
        .uri("/auth/login")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "email": email,
                "password": password
            })
            .to_string(),
        ))
        .unwrap();

    app.clone().oneshot(request).await.unwrap()
}

#[tokio::test]
async fn test_successful_registration() {
    let (app, db) = setup().await;

    let status = register(
        &app,
        json!({
            "name": "Test User",
            "email": "TEST@example.com",
            "password": "Test-Password-12345"
        }),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);

    let saved_user = user::Entity::find().one(&db).await.unwrap().unwrap();

    assert_eq!(saved_user.email, "test@example.com");

    assert_ne!(saved_user.password_hash, "Test-Password-12345");

    let hash = PasswordHash::new(&saved_user.password_hash).unwrap();

    assert!(
        Argon2::default()
            .verify_password(b"Test-Password-12345", &hash)
            .is_ok()
    );
}

#[tokio::test]
async fn test_duplicate_email() {
    let (app, _) = setup().await;

    let payload = json!({
        "name": "Test User",
        "email": "test@example.com",
        "password": "Test-Password-12345"
    });

    assert_eq!(register(&app, payload.clone()).await, StatusCode::CREATED);

    assert_eq!(register(&app, payload).await, StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_invalid_email() {
    let (app, _) = setup().await;

    let status = register(
        &app,
        json!({
            "name": "Test User",
            "email": "invalid-email",
            "password": "Test-Password-12345"
        }),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_short_password() {
    let (app, _) = setup().await;

    let status = register(
        &app,
        json!({
            "name": "Test User",
            "email": "test@example.com",
            "password": "123"
        }),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_empty_name() {
    let (app, _) = setup().await;

    let status = register(
        &app,
        json!({
            "name": "",
            "email": "test@example.com",
            "password": "Test-Password-12345"
        }),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_missing_password() {
    let (app, _) = setup().await;

    let status = register(
        &app,
        json!({
            "name": "Test User",
            "email": "test@example.com"
        }),
    )
    .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn test_login_and_logout() {
    let (app, _) = setup().await;

    let status = register(
        &app,
        json!({
            "name": "Test User",
            "email": "test@example.com",
            "password": "Test-Password-12345"
        }),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);

    // Log in
    let response = login(&app, "test@example.com", "Test-Password-12345").await;

    assert_eq!(response.status(), StatusCode::OK);

    // Retrieve the session cookie
    let cookie = response
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with("thermopulse_session="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // Access the protected endpoint
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/auth/me")
                .header(COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), 4096).await.unwrap();

    let user: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(user["email"], "test@example.com");
    assert!(user.get("password_hash").is_none());

    // Log out
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/logout")
                .header(COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    // Verify that the previous session is invalid
    let response = app
        .oneshot(
            Request::builder()
                .uri("/auth/me")
                .header(COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_incorrect_password() {
    let (app, _) = setup().await;

    assert_eq!(
        register(
            &app,
            json!({
                "name": "Test User",
                "email": "test@example.com",
                "password": "Test-Password-12345"
            }),
        )
        .await,
        StatusCode::CREATED
    );

    let response = login(&app, "test@example.com", "Incorrect-Password").await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_nonexistent_user() {
    let (app, _) = setup().await;

    let response = login(&app, "unknown@example.com", "Test-Password-12345").await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_unauthorized_access() {
    let (app, _) = setup().await;

    let response = app
        .oneshot(
            Request::builder()
                .uri("/auth/me")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};

use axum::{Json, extract::State, http::StatusCode};
use axum_login::{AuthUser, AuthnBackend, UserId};
use chrono::Utc;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, Set, SqlErr,
};

use serde::{Deserialize, Serialize};

use crate::models::user;

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub name: String,
    pub email: String,
    pub password: String,
}

pub async fn register(
    State(db): State<DatabaseConnection>,
    Json(payload): Json<RegisterRequest>,
) -> Result<StatusCode, (StatusCode, &'static str)> {
    let name = payload.name.trim().to_string();
    let email = payload.email.trim().to_lowercase();
    let password = payload.password;

    let valid_email = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && domain.contains('.') && !domain.contains('@')
    });

    if name.is_empty()
        || name.chars().count() > 100
        || !valid_email
        || email.contains(char::is_whitespace)
        || email.len() > 254
    {
        return Err((StatusCode::BAD_REQUEST, "Invalid name or email"));
    }

    if password.chars().count() < 15 || password.len() > 512 {
        return Err((StatusCode::BAD_REQUEST, "Invalid password length"));
    }

    let password_hash = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
    })
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Password hashing failed"))?
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Password hashing failed"))?;

    let new_user = user::ActiveModel {
        name: Set(name),
        email: Set(email),
        password_hash: Set(password_hash),
        created_at: Set(Utc::now().to_rfc3339()),
        ..Default::default()
    };

    new_user.insert(&db).await.map_err(|error| {
        if matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
            (StatusCode::CONFLICT, "Email already registered")
        } else {
            (StatusCode::INTERNAL_SERVER_ERROR, "Registration failed")
        }
    })?;

    Ok(StatusCode::CREATED)
}

impl AuthUser for user::Model {
    type Id = i32;

    fn id(&self) -> Self::Id {
        self.id
    }

    fn session_auth_hash(&self) -> &[u8] {
        self.password_hash.as_bytes()
    }
}

#[derive(Clone)]
pub struct Backend {
    pub db: DatabaseConnection,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

pub type AuthSession = axum_login::AuthSession<Backend>;

impl AuthnBackend for Backend {
    type User = user::Model;
    type Credentials = LoginRequest;
    type Error = DbErr;

    async fn authenticate(
        &self,
        credentials: Self::Credentials,
    ) -> Result<Option<Self::User>, Self::Error> {
        let email = credentials.email.trim().to_lowercase();
        let password = credentials.password;

        if email.len() > 254 || password.len() > 512 {
            return Ok(None);
        }

        let existing_user = user::Entity::find()
            .filter(user::Column::Email.eq(email))
            .one(&self.db)
            .await?;

        let Some(existing_user) = existing_user else {
            return Ok(None);
        };

        let password_hash = existing_user.password_hash.clone();

        let valid_password = tokio::task::spawn_blocking(move || {
            let hash = PasswordHash::new(&password_hash)
                .map_err(|_| DbErr::Custom("Invalid stored password hash".into()))?;

            Ok::<bool, DbErr>(
                Argon2::default()
                    .verify_password(password.as_bytes(), &hash)
                    .is_ok(),
            )
        })
        .await
        .map_err(|_| DbErr::Custom("Password verification failed".into()))??;

        if valid_password {
            Ok(Some(existing_user))
        } else {
            Ok(None)
        }
    }

    async fn get_user(&self, user_id: &UserId<Self>) -> Result<Option<Self::User>, Self::Error> {
        user::Entity::find_by_id(*user_id).one(&self.db).await
    }
}

pub async fn login(
    auth_session: AuthSession,
    Json(credentials): Json<LoginRequest>,
) -> Result<StatusCode, (StatusCode, &'static str)> {
    let user = auth_session
        .authenticate(credentials)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Login failed"))?
        .ok_or((StatusCode::UNAUTHORIZED, "Invalid email or password"))?;

    auth_session
        .login(&user)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Login failed"))?;

    Ok(StatusCode::OK)
}

pub async fn logout(auth_session: AuthSession) -> Result<StatusCode, StatusCode> {
    let _ = auth_session
        .logout()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct UserResponse {
    pub id: i32,
    pub name: String,
    pub email: String,
}

pub async fn current_user(auth_session: AuthSession) -> Result<Json<UserResponse>, StatusCode> {
    let user = auth_session.user().await.ok_or(StatusCode::UNAUTHORIZED)?;

    Ok(Json(UserResponse {
        id: user.id,
        name: user.name,
        email: user.email,
    }))
}

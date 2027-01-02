use axum::{
    Extension,
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde::Serialize;
use tokio::sync::broadcast;

use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};

use crate::{authentication::AuthSession, models::monitoring_session};

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveEvent {
    EnvironmentReading {
        session_id: i32,
        id: i32,
        timestamp: String,
        temperature: Option<f64>,
        humidity: Option<f64>,
    },
}

#[derive(Clone)]
pub struct LiveUpdates {
    sender: broadcast::Sender<LiveEvent>,
}

impl LiveUpdates {
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(256);

        Self { sender }
    }

    pub fn publish(&self, event: LiveEvent) {
        let _ = self.sender.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<LiveEvent> {
        self.sender.subscribe()
    }
}

fn valid_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get("origin").and_then(|value| value.to_str().ok()) else {
        return false;
    };

    let Some(host) = headers.get("host").and_then(|value| value.to_str().ok()) else {
        return false;
    };

    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("http");

    matches!(scheme, "http" | "https") && origin == format!("{scheme}://{host}")
}

pub(crate) async fn live_session(
    State(db): State<DatabaseConnection>,
    auth_session: AuthSession,
    Path(session_id): Path<i32>,
    Extension(updates): Extension<LiveUpdates>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    if !valid_origin(&headers) {
        return Err(StatusCode::FORBIDDEN);
    }

    let user = auth_session.user().await.ok_or(StatusCode::UNAUTHORIZED)?;

    // Verify session ownership
    let session = monitoring_session::Entity::find_by_id(session_id)
        .filter(monitoring_session::Column::UserId.eq(user.id))
        .one(&db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Require an active session
    if session.ended_at.is_some() {
        return Err(StatusCode::CONFLICT);
    }

    let receiver = updates.subscribe();

    Ok(ws.on_upgrade(move |socket| stream_session(socket, session_id, receiver)))
}

async fn stream_session(
    mut socket: WebSocket,
    session_id: i32,
    mut receiver: broadcast::Receiver<LiveEvent>,
) {
    loop {
        tokio::select! {

            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_)))
                    | Some(Err(_))
                    | None => break,

                    _ => {}
                }
            }

            update = receiver.recv() => {
                match update {
                    Ok(event) => {

                        let event_session_id = match &event {
                            LiveEvent::EnvironmentReading {
                                session_id, ..
                            } => *session_id,
                        };

                        // Only forward readings for this session
                        if event_session_id != session_id {
                            continue;
                        }

                        let Ok(payload) =
                            serde_json::to_string(&event)
                        else {
                            continue;
                        };

                        if socket.send(
                            Message::Text(payload.into())
                        ).await.is_err() {
                            break;
                        }
                    }

                    Err(_) => break,
                }
            }
        }
    }
}

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use socketioxide::SocketIo;
use socketioxide::extract::{Data, Extension, SocketRef, State};
use socketioxide::handler::ConnectHandler;

use crate::AppState;
use crate::accounting::jwt::verify_jwt;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuthPayload {
    pub token: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChatUser {
    pub user_id: u64,
    pub username: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChatMessage {
    pub message: String,
    pub sent: u64,
    #[serde(flatten)]
    pub user: ChatUser,
}

pub fn setup(io: SocketIo) {
    io.ns("/", on_connect.with(authorize));
}

async fn authorize(
    s: SocketRef,
    Data(auth): Data<AuthPayload>,
    State(state): State<Arc<AppState>>,
) -> Result<(), String> {
    let claims = verify_jwt(&auth.token).map_err(|_| "invalid or expired token".to_string())?;

    let account = state
        .accounts_db
        .find_account(claims.sub)
        .map_err(|_| "account lookup failed".to_string())?
        .ok_or_else(|| "account not found".to_string())?;

    let username = account.username.trim().to_string();
    if username.is_empty() {
        return Err("account has no username".to_string());
    }

    s.extensions.insert(ChatUser {
        user_id: account.id,
        username,
    });

    Ok(())
}

async fn on_connect(s: SocketRef, Extension(user): Extension<ChatUser>) {
    s.on("message", on_message);
    s.emit("joined", &user).ok();
}

async fn on_message(
    s: SocketRef,
    Data(message): Data<String>,
    Extension(user): Extension<ChatUser>,
) {
    let message = message.trim();
    if message.is_empty() || message.chars().count() > 2000 {
        return;
    }

    let msg = ChatMessage {
        message: message.to_string(),
        sent: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        user,
    };

    s.broadcast().emit("message", &msg).await.ok();
}

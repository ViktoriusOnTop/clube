pub mod messagesdb;

use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use socketioxide::SocketIo;
use socketioxide::extract::{Data, Extension, SocketRef, State};
use socketioxide::handler::ConnectHandler;

use crate::AppState;
use crate::accounting::jwt::verify_jwt;
use crate::chat::messagesdb::{ChatKind, ChatRecordCreation};
use crate::clubs::club::ClubRole;

const HISTORY_LIMIT: usize = 100;
const MESSAGE_LIMIT: usize = 2000;
const TITLE_LIMIT: usize = 120;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuthPayload {
    pub token: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ClubAuthPayload {
    pub token: String,
    pub club_id: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChatUser {
    pub user_id: u64,
    pub username: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ClubChatUser {
    pub user_id: u64,
    pub username: String,
    pub club_id: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AnnouncementPayload {
    #[serde(default)]
    pub title: String,
    pub message: String,
}

static CHAT_IO: OnceLock<SocketIo> = OnceLock::new();

pub fn setup(io: SocketIo) {
    io.ns("/", on_connect.with(authorize));
    io.ns("/clubs", on_club_connect.with(authorize_club));
    CHAT_IO.set(io).ok();
}

pub fn remove_from_club(club_id: u64, user_id: u64) {
    let Some(io) = CHAT_IO.get() else {
        return;
    };

    let Some(namespace) = io.of("/clubs") else {
        return;
    };

    for socket in namespace.sockets() {
        let Some(user) = socket.extensions.get::<ClubChatUser>() else {
            continue;
        };

        if user.user_id != user_id || user.club_id != club_id {
            continue;
        }

        socket.emit("removed", &club_id).ok();
        socket.leave(format!("club:{}", club_id));
        socket.leave(format!("club:{}:announcements", club_id));
    }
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

async fn authorize_club(
    s: SocketRef,
    Data(auth): Data<ClubAuthPayload>,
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

    let club = state
        .clubs_db
        .find_club(auth.club_id)
        .map_err(|_| "club lookup failed".to_string())?
        .ok_or_else(|| "club not found".to_string())?;

    if club.is_rejected {
        return Err("club is rejected".to_string());
    }

    if club.role_of(account.id).is_none() {
        return Err("not a club member".to_string());
    }

    s.extensions.insert(ClubChatUser {
        user_id: account.id,
        username,
        club_id: club.id,
    });

    Ok(())
}

async fn on_connect(
    s: SocketRef,
    Extension(user): Extension<ChatUser>,
    State(state): State<Arc<AppState>>,
) {
    s.on("message", on_message);

    let history = state
        .messages_db
        .global_messages(HISTORY_LIMIT)
        .unwrap_or_default();

    s.emit("history", &history).ok();
    s.emit("joined", &user).ok();
}

async fn on_message(
    s: SocketRef,
    Data(message): Data<String>,
    Extension(user): Extension<ChatUser>,
    State(state): State<Arc<AppState>>,
) {
    let message = message.trim();
    if message.is_empty() || message.chars().count() > MESSAGE_LIMIT {
        return;
    }

    let Ok(record) = state.messages_db.add_message(ChatRecordCreation {
        club_id: None,
        kind: ChatKind::Global,
        title: None,
        message: message.to_string(),
        user_id: user.user_id,
        username: user.username,
    }) else {
        return;
    };

    s.broadcast().emit("message", &record).await.ok();
}

async fn on_club_connect(
    s: SocketRef,
    Extension(user): Extension<ClubChatUser>,
    State(state): State<Arc<AppState>>,
) {
    s.join(format!("club:{}", user.club_id));
    s.join(format!("club:{}:announcements", user.club_id));

    s.on("message", on_club_message);
    s.on("announcement", on_club_announcement);

    let history = state
        .messages_db
        .club_messages(user.club_id, HISTORY_LIMIT)
        .unwrap_or_default();

    let announcements = state
        .messages_db
        .club_announcements(user.club_id, HISTORY_LIMIT)
        .unwrap_or_default();

    s.emit("history", &history).ok();
    s.emit("announcements", &announcements).ok();
    s.emit("joined", &user).ok();
}

async fn on_club_message(
    s: SocketRef,
    Data(message): Data<String>,
    Extension(user): Extension<ClubChatUser>,
    State(state): State<Arc<AppState>>,
) {
    let message = message.trim();
    if message.is_empty() || message.chars().count() > MESSAGE_LIMIT {
        return;
    }

    let Ok(record) = state.messages_db.add_message(ChatRecordCreation {
        club_id: Some(user.club_id),
        kind: ChatKind::Club,
        title: None,
        message: message.to_string(),
        user_id: user.user_id,
        username: user.username,
    }) else {
        return;
    };

    s.to(format!("club:{}", user.club_id))
        .emit("message", &record)
        .await
        .ok();
}

async fn on_club_announcement(
    s: SocketRef,
    Data(payload): Data<AnnouncementPayload>,
    Extension(user): Extension<ClubChatUser>,
    State(state): State<Arc<AppState>>,
) {
    let title = payload.title.trim();
    let message = payload.message.trim();

    if title.is_empty() || title.chars().count() > TITLE_LIMIT {
        return;
    }

    if message.is_empty() || message.chars().count() > MESSAGE_LIMIT {
        return;
    }

    let role = state
        .clubs_db
        .find_club(user.club_id)
        .ok()
        .flatten()
        .and_then(|club| club.role_of(user.user_id));

    if !matches!(role, Some(ClubRole::Owner) | Some(ClubRole::Admin)) {
        return;
    }

    let Ok(record) = state.messages_db.add_message(ChatRecordCreation {
        club_id: Some(user.club_id),
        kind: ChatKind::Announcement,
        title: Some(title.to_string()),
        message: message.to_string(),
        user_id: user.user_id,
        username: user.username,
    }) else {
        return;
    };

    s.to(format!("club:{}:announcements", user.club_id))
        .emit("announcement", &record)
        .await
        .ok();
}

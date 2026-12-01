use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;
use crate::chat::messagesdb::ChatKind;
use crate::clubs::club::ClubRole;

#[derive(Deserialize)]
pub struct DeleteAnnouncementRequest {
    pub club_id: u64,
    pub announcement_id: u64,
}

#[derive(Serialize)]
pub struct DeleteAnnouncementResponse {
    pub club_id: u64,
    pub announcement_id: u64,
    pub deleted: bool,
}

pub async fn delete_announcement(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<DeleteAnnouncementRequest>,
) -> Result<Json<DeleteAnnouncementResponse>, (StatusCode, String)> {
    let club = state
        .clubs_db
        .find_club(request.club_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Club lookup failed: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    if !matches!(
        club.role_of(user.user_id),
        Some(ClubRole::Owner) | Some(ClubRole::Admin)
    ) {
        return Err((
            StatusCode::FORBIDDEN,
            "admin or owner role required".to_string(),
        ));
    }

    let record = state
        .messages_db
        .find_message(request.announcement_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Announcement lookup failed: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Announcement not found".to_string()))?;

    if record.kind != ChatKind::Announcement || record.club_id != Some(club.id) {
        return Err((StatusCode::NOT_FOUND, "Announcement not found".to_string()));
    }

    let deleted = state
        .messages_db
        .delete_message(record.id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to delete announcement: {}", e),
            )
        })?;

    Ok(Json(DeleteAnnouncementResponse {
        club_id: club.id,
        announcement_id: record.id,
        deleted,
    }))
}

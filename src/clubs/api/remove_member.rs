use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;
use crate::clubs::club::ClubRole;

#[derive(Deserialize)]
pub struct RemoveMemberRequest {
    pub club_id: u64,
    pub user_id: u64,
}

#[derive(Serialize)]
pub struct RemoveMemberResponse {
    pub club_id: u64,
    pub user_id: u64,
    pub member_count: usize,
}

pub async fn remove_member(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<RemoveMemberRequest>,
) -> Result<Json<RemoveMemberResponse>, (StatusCode, String)> {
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

    if club.admin_ids.contains(&request.user_id)
        && club.role_of(user.user_id) != Some(ClubRole::Owner)
    {
        return Err((
            StatusCode::FORBIDDEN,
            "owner role required to remove admins".to_string(),
        ));
    }

    if club.owner_id.contains(&request.user_id) {
        return Err((
            StatusCode::CONFLICT,
            "Owners cannot be removed".to_string(),
        ));
    }

    if !club.member_ids.contains(&request.user_id) {
        return Err((StatusCode::NOT_FOUND, "Member not found".to_string()));
    }

    let updated = state
        .clubs_db
        .remove_member(club.id, request.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to remove member: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    match state
        .accounts_db
        .remove_joined_club(request.user_id, updated.id)
    {
        Ok(true) => {}
        Ok(false) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                "Account no longer exists".to_string(),
            ));
        }
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to update account: {}", e),
            ));
        }
    }

    crate::chat::remove_from_club(updated.id, request.user_id);

    Ok(Json(RemoveMemberResponse {
        club_id: updated.id,
        user_id: request.user_id,
        member_count: updated.member_ids.len(),
    }))
}

use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;
use crate::clubs::club::ClubRole;

#[derive(Deserialize)]
pub struct PromoteAdminRequest {
    pub club_id: u64,
    pub user_id: u64,
}

#[derive(Serialize)]
pub struct PromoteAdminResponse {
    pub club_id: u64,
    pub user_id: u64,
    pub role: ClubRole,
}

pub async fn promote_admin(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<PromoteAdminRequest>,
) -> Result<Json<PromoteAdminResponse>, (StatusCode, String)> {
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

    if club.role_of(user.user_id) != Some(ClubRole::Owner) {
        return Err((StatusCode::FORBIDDEN, "owner role required".to_string()));
    }

    if club.owner_id.contains(&request.user_id) {
        return Err((StatusCode::CONFLICT, "User is already an owner".to_string()));
    }

    if !club.member_ids.contains(&request.user_id) {
        return Err((StatusCode::NOT_FOUND, "Member not found".to_string()));
    }

    state
        .clubs_db
        .promote_admin(club.id, request.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to promote member: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    Ok(Json(PromoteAdminResponse {
        club_id: club.id,
        user_id: request.user_id,
        role: ClubRole::Admin,
    }))
}

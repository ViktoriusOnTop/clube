use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;

#[derive(Deserialize)]
pub struct LeaveClubRequest {
    pub club_id: u64,
}

#[derive(Serialize)]
pub struct LeaveClubResponse {
    pub club_id: u64,
    pub name: String,
    pub member_count: usize,
}

pub async fn leave_club(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<LeaveClubRequest>,
) -> Result<Json<LeaveClubResponse>, (StatusCode, String)> {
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

    if club.owner_id.contains(&user.user_id) {
        return Err((
            StatusCode::CONFLICT,
            "Owners cannot leave their club".to_string(),
        ));
    }

    if !club.member_ids.contains(&user.user_id) {
        return Ok(Json(LeaveClubResponse {
            club_id: club.id,
            name: club.name,
            member_count: club.member_ids.len(),
        }));
    }

    let left = state
        .clubs_db
        .leave_club(club.id, user.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to leave club: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    match state.accounts_db.remove_joined_club(user.user_id, left.id) {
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

    crate::chat::remove_from_club(left.id, user.user_id);

    Ok(Json(LeaveClubResponse {
        club_id: left.id,
        name: left.name,
        member_count: left.member_ids.len(),
    }))
}

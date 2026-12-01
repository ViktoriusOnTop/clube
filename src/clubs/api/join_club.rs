use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;

#[derive(Deserialize)]
pub struct JoinClubRequest {
    pub club_id: u64,
}

#[derive(Serialize)]
pub struct JoinClubResponse {
    pub club_id: u64,
    pub name: String,
    pub member_count: usize,
}

pub async fn join_club(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<JoinClubRequest>,
) -> Result<Json<JoinClubResponse>, (StatusCode, String)> {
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

    if club.is_rejected {
        return Err((StatusCode::CONFLICT, "Club is rejected".to_string()));
    }

    if !club.is_approved {
        return Err((
            StatusCode::CONFLICT,
            "Club is not approved yet".to_string(),
        ));
    }

    if club.member_ids.contains(&user.user_id) {
        return Ok(Json(JoinClubResponse {
            club_id: club.id,
            name: club.name,
            member_count: club.member_ids.len(),
        }));
    }

    let joined = state
        .clubs_db
        .join_club(club.id, user.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to join club: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    match state.accounts_db.add_joined_club(user.user_id, joined.id) {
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

    Ok(Json(JoinClubResponse {
        club_id: joined.id,
        name: joined.name,
        member_count: joined.member_ids.len(),
    }))
}

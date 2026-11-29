use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthAdmin;

#[derive(Deserialize)]
pub struct ApproveClubRequest {
    pub club_id: u64,
}

#[derive(Serialize)]
pub struct ApproveClubResponse {
    pub club_id: u64,
    pub name: String,
    pub approved_by: u64,
    pub approved_at: u64,
}

pub async fn approve_club(
    Extension(state): Extension<Arc<AppState>>,
    admin: AuthAdmin,
    Json(request): Json<ApproveClubRequest>,
) -> Result<Json<ApproveClubResponse>, (StatusCode, String)> {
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

    if club.is_approved {
        return Err((StatusCode::CONFLICT, "Club is already approved".to_string()));
    }

    if club.is_rejected {
        return Err((StatusCode::CONFLICT, "Club is rejected".to_string()));
    }

    let approved = state
        .clubs_db
        .approve_club(club.id, admin.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to approve club: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    for owner_id in approved.owner_id.iter().copied() {
        state
            .accounts_db
            .add_joined_club(owner_id, approved.id)
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to update account: {}", e),
                )
            })?;
    }

    Ok(Json(ApproveClubResponse {
        club_id: approved.id,
        name: approved.name,
        approved_by: admin.user_id,
        approved_at: approved.approved_at.unwrap_or_default(),
    }))
}

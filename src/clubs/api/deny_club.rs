use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthAdmin;

#[derive(Deserialize)]
pub struct DenyClubRequest {
    pub club_id: u64,
}

#[derive(Serialize)]
pub struct DenyClubResponse {
    pub club_id: u64,
    pub name: String,
    pub rejected_by: u64,
    pub rejected_at: u64,
}

pub async fn deny_club(
    Extension(state): Extension<Arc<AppState>>,
    admin: AuthAdmin,
    Json(request): Json<DenyClubRequest>,
) -> Result<Json<DenyClubResponse>, (StatusCode, String)> {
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
        return Err((StatusCode::CONFLICT, "Club is already rejected".to_string()));
    }

    let rejected = state
        .clubs_db
        .reject_club(club.id, admin.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to reject club: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    state.clubid_db.remove_club_id(&rejected.name).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to free club name: {}", e),
        )
    })?;

    for owner_id in rejected.owner_id.iter().copied() {
        state
            .accounts_db
            .remove_owned_club(owner_id, rejected.id)
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to update account: {}", e),
                )
            })?;
    }

    Ok(Json(DenyClubResponse {
        club_id: rejected.id,
        name: rejected.name,
        rejected_by: admin.user_id,
        rejected_at: rejected.rejected_at.unwrap_or_default(),
    }))
}

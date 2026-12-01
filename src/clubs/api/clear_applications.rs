use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::Serialize;

use crate::AppState;
use crate::accounting::handler::AuthUser;

#[derive(Serialize)]
pub struct ClearApplicationsResponse {
    pub deleted: usize,
    pub club_ids: Vec<u64>,
}

pub async fn clear_applications(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
) -> Result<Json<ClearApplicationsResponse>, (StatusCode, String)> {
    let clubs = state
        .clubs_db
        .clubs_for_user(user.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Club lookup failed: {}", e),
            )
        })?;

    let mut club_ids = Vec::new();

    for club in clubs {
        if club.is_approved || !club.owner_id.contains(&user.user_id) {
            continue;
        }

        let Some(removed) = state.clubs_db.delete_club(club.id).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to delete application: {}", e),
            )
        })?
        else {
            continue;
        };

        state
            .clubid_db
            .remove_club_id(&removed.name)
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to free club name: {}", e),
                )
            })?;

        let _ = state
            .accounts_db
            .remove_owned_club(user.user_id, removed.id)
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to update account: {}", e),
                )
            })?;

        club_ids.push(removed.id);
    }

    Ok(Json(ClearApplicationsResponse {
        deleted: club_ids.len(),
        club_ids,
    }))
}

use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::Serialize;

use crate::AppState;
use crate::accounting::handler::AuthAdmin;

#[derive(Serialize)]
pub struct ClearPendingResponse {
    pub deleted: usize,
    pub club_ids: Vec<u64>,
}

pub async fn clear_pending(
    Extension(state): Extension<Arc<AppState>>,
    _admin: AuthAdmin,
) -> Result<Json<ClearPendingResponse>, (StatusCode, String)> {
    let pending = state.clubs_db.pending_clubs().map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to list pending clubs: {}", e),
        )
    })?;

    let mut club_ids = Vec::new();

    for club in pending {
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

        for owner_id in removed.owner_id.iter().copied() {
            let _ = state
                .accounts_db
                .remove_owned_club(owner_id, removed.id)
                .map_err(|e| {
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        format!("Failed to update account: {}", e),
                    )
                })?;
        }

        club_ids.push(removed.id);
    }

    Ok(Json(ClearPendingResponse {
        deleted: club_ids.len(),
        club_ids,
    }))
}

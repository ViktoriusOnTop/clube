use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::Serialize;

use crate::AppState;
use crate::accounting::handler::AuthAdmin;

#[derive(Serialize)]
pub struct PendingClub {
    pub club_id: u64,
    pub name: String,
    pub owner_ids: Vec<u64>,
    pub member_count: usize,
    pub created: u64,
}

#[derive(Serialize)]
pub struct ClubsToApproveResponse {
    pub clubs: Vec<PendingClub>,
}

pub async fn clubs_to_approve(
    Extension(state): Extension<Arc<AppState>>,
    _admin: AuthAdmin,
) -> Result<Json<ClubsToApproveResponse>, (StatusCode, String)> {
    let pending = state.clubs_db.pending_clubs().map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to list pending clubs: {}", e),
        )
    })?;

    let clubs = pending
        .into_iter()
        .map(|club| PendingClub {
            club_id: club.id,
            name: club.name,
            owner_ids: club.owner_id.into_iter().collect(),
            member_count: club.member_ids.len(),
            created: club.created,
        })
        .collect();

    Ok(Json(ClubsToApproveResponse { clubs }))
}

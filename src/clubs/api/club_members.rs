use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;
use crate::clubs::club::ClubRole;

#[derive(Deserialize)]
pub struct ClubMembersRequest {
    pub club_id: u64,
}

#[derive(Serialize)]
pub struct ClubMember {
    pub user_id: u64,
    pub username: String,
    pub role: ClubRole,
}

#[derive(Serialize)]
pub struct ClubMembersResponse {
    pub club_id: u64,
    pub members: Vec<ClubMember>,
}

pub async fn club_members(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<ClubMembersRequest>,
) -> Result<Json<ClubMembersResponse>, (StatusCode, String)> {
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

    if club.role_of(user.user_id).is_none() {
        return Err((
            StatusCode::FORBIDDEN,
            "club member role required".to_string(),
        ));
    }

    let mut ids: Vec<u64> = club.member_ids.iter().copied().collect();

    for owner_id in club.owner_id.iter().copied() {
        if !club.member_ids.contains(&owner_id) {
            ids.push(owner_id);
        }
    }

    ids.sort_unstable();

    let mut members = Vec::with_capacity(ids.len());

    for id in ids {
        let Some(role) = club.role_of(id) else {
            continue;
        };

        let account = state.accounts_db.find_account(id).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Account lookup failed: {}", e),
            )
        })?;

        let Some(account) = account else {
            continue;
        };

        members.push(ClubMember {
            user_id: id,
            username: account.username,
            role,
        });
    }

    Ok(Json(ClubMembersResponse {
        club_id: club.id,
        members,
    }))
}

use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::Serialize;

use crate::AppState;
use crate::accounting::handler::AuthUser;
use crate::clubs::club::ClubRole;

#[derive(Serialize)]
pub struct MyClub {
    pub club_id: u64,
    pub name: String,
    pub about: String,
    pub location: String,
    pub times: Vec<String>,
    pub categories: Vec<String>,
    pub status: String,
    pub role: ClubRole,
    pub member_count: usize,
    pub created: u64,
    pub rejected_at: Option<u64>,
}

#[derive(Serialize)]
pub struct MyClubsResponse {
    pub clubs: Vec<MyClub>,
}

pub async fn my_clubs(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
) -> Result<Json<MyClubsResponse>, (StatusCode, String)> {
    let clubs = state
        .clubs_db
        .clubs_for_user(user.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Club lookup failed: {}", e),
            )
        })?;

    let clubs = clubs
        .into_iter()
        .filter_map(|club| {
            let role = club.role_of(user.user_id)?;

            let status = if club.is_rejected {
                "rejected"
            } else if club.is_approved {
                "approved"
            } else {
                "pending"
            };

            Some(MyClub {
                club_id: club.id,
                name: club.name,
                about: club.about,
                location: club.location,
                times: club.times,
                categories: club.categories,
                status: status.to_string(),
                role,
                member_count: club.member_ids.len(),
                created: club.created,
                rejected_at: club.rejected_at,
            })
        })
        .collect();

    Ok(Json(MyClubsResponse { clubs }))
}

use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;
use crate::clubs::club::ClubRole;

#[derive(Deserialize)]
pub struct SetClubDetailsRequest {
    pub club_id: u64,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub times: Option<Vec<String>>,
    #[serde(default)]
    pub categories: Option<Vec<String>>,
}

#[derive(Serialize)]
pub struct SetClubDetailsResponse {
    pub club_id: u64,
    pub location: String,
    pub times: Vec<String>,
    pub categories: Vec<String>,
}

pub async fn set_club_details(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<SetClubDetailsRequest>,
) -> Result<Json<SetClubDetailsResponse>, (StatusCode, String)> {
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

    let location = match request.location {
        Some(location) => validate_location(&location)?,
        None => club.location,
    };

    let times = match request.times {
        Some(times) => validate_entries(&times, 64, 32, "time")?,
        None => club.times,
    };

    let categories = match request.categories {
        Some(categories) => validate_entries(&categories, 32, 32, "category")?,
        None => club.categories,
    };

    let updated = state
        .clubs_db
        .set_details(club.id, location, times, categories)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to update club details: {}", e),
            )
        })?
        .ok_or((StatusCode::NOT_FOUND, "Club not found".to_string()))?;

    Ok(Json(SetClubDetailsResponse {
        club_id: updated.id,
        location: updated.location,
        times: updated.times,
        categories: updated.categories,
    }))
}

fn validate_location(raw: &str) -> Result<String, (StatusCode, String)> {
    let location = raw.trim();

    if location.chars().count() > 200 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Club location must be at most 200 characters".to_string(),
        ));
    }

    Ok(location.to_string())
}

fn validate_entries(
    raw: &[String],
    max_len: usize,
    max_entries: usize,
    name: &str,
) -> Result<Vec<String>, (StatusCode, String)> {
    if raw.len() > max_entries {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("At most {} {} entries are allowed", max_entries, name),
        ));
    }

    let mut entries = Vec::with_capacity(raw.len());

    for entry in raw {
        let entry = entry.trim();

        if entry.is_empty() || entry.chars().count() > max_len {
            return Err((
                StatusCode::BAD_REQUEST,
                format!(
                    "Each {} must be 1 to {} characters",
                    name, max_len
                ),
            ));
        }

        entries.push(entry.to_string());
    }

    Ok(entries)
}

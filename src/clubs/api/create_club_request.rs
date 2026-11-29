use std::collections::HashSet;
use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::accounting::handler::AuthUser;
use crate::clubs::club::ClubCreation;

#[derive(Deserialize)]
pub struct CreateClubRequest {
    pub name: String,
    #[serde(default)]
    pub about: String,
}

#[derive(Serialize)]
pub struct CreateClubResponse {
    pub club_id: u64,
    pub name: String,
}

pub async fn create_club(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
    Json(request): Json<CreateClubRequest>,
) -> Result<(StatusCode, Json<CreateClubResponse>), (StatusCode, String)> {
    let name = validate_club_name(&request.name)?;
    let about = validate_club_about(&request.about)?;

    match state.clubid_db.find_by_name(&name) {
        Ok(Some(_)) => {
            return Err((StatusCode::CONFLICT, "Club name already taken".to_string()));
        }
        Ok(None) => {}
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Club name lookup failed: {}", e),
            ));
        }
    }

    let club_id = state
        .clubs_db
        .create_club(ClubCreation {
            name: name.clone(),
            about,
            owner_id: HashSet::from([user.user_id]),
        })
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to create club: {}", e),
            )
        })?;

    state
        .clubid_db
        .insert_club_id(&name, club_id)
        .map_err(|e| {
            if matches!(e, heed::Error::Mdb(heed::MdbError::KeyExist)) {
                (StatusCode::CONFLICT, "Club name already taken".to_string())
            } else {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to index club name: {}", e),
                )
            }
        })?;

    match state.accounts_db.add_owned_club(user.user_id, club_id) {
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

    Ok((
        StatusCode::CREATED,
        Json(CreateClubResponse { club_id, name }),
    ))
}

fn validate_club_name(raw: &str) -> Result<String, (StatusCode, String)> {
    let name = raw.trim();

    if name.chars().count() < 3 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Club name must be at least 3 characters".to_string(),
        ));
    }

    if name.chars().count() > 100 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Club name must be at most 100 characters".to_string(),
        ));
    }

    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '\''))
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Club name contains unsupported characters".to_string(),
        ));
    }

    Ok(name.to_string())
}

fn validate_club_about(raw: &str) -> Result<String, (StatusCode, String)> {
    if raw.chars().count() > 10_000 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Club about must be at most 10000 characters".to_string(),
        ));
    }

    Ok(raw.to_string())
}

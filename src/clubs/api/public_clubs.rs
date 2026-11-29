use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;

use crate::AppState;
use crate::clubs::club::ClubPublic;

pub async fn public_clubs(
    Extension(state): Extension<Arc<AppState>>,
) -> Result<Json<Vec<ClubPublic>>, (StatusCode, String)> {
    let clubs = state.clubs_db.public_clubs().map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to list public clubs: {}", e),
        )
    })?;

    Ok(Json(clubs))
}

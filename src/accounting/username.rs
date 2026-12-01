use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::Serialize;

use crate::AppState;
use crate::accounting::handler::AuthUser;

#[derive(Serialize)]
pub struct UsernameResponse {
    pub user_id: u64,
    pub username: String,
}

pub async fn get_username(
    Extension(state): Extension<Arc<AppState>>,
    user: AuthUser,
) -> Result<Json<UsernameResponse>, (StatusCode, String)> {
    let account = state
        .accounts_db
        .find_account(user.user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Account lookup failed: {}", e),
            )
        })?
        .ok_or((
            StatusCode::UNAUTHORIZED,
            "account no longer exists".to_string(),
        ))?;

    Ok(Json(UsernameResponse {
        user_id: account.id,
        username: account.username,
    }))
}

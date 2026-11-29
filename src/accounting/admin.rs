use std::sync::Arc;

use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::ADMIN_TOKEN;
use crate::AppState;
use crate::accounting::jwt::Role;

#[derive(Deserialize)]
pub struct PromoteAdminRequest {
    pub user_id: u64,
    pub admin_token: String,
}

#[derive(Serialize)]
pub struct PromoteAdminResponse {
    pub user_id: u64,
    pub role: Role,
}

pub async fn promote_admin(
    Extension(state): Extension<Arc<AppState>>,
    Json(request): Json<PromoteAdminRequest>,
) -> Result<Json<PromoteAdminResponse>, (StatusCode, String)> {
    if !admin_token_matches(&request.admin_token) {
        return Err((StatusCode::UNAUTHORIZED, "invalid admin token".to_string()));
    }

    let promoted = state
        .accounts_db
        .set_role(request.user_id, Role::Admin)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to update account: {}", e),
            )
        })?;

    if !promoted {
        return Err((StatusCode::NOT_FOUND, "Account not found".to_string()));
    }

    Ok(Json(PromoteAdminResponse {
        user_id: request.user_id,
        role: Role::Admin,
    }))
}

fn admin_token_matches(candidate: &str) -> bool {
    let Some(expected) = ADMIN_TOKEN.get() else {
        return false;
    };

    candidate.as_bytes().ct_eq(expected.as_bytes()).into()
}

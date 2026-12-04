use crate::AppState;
use crate::accounting::account::DefaultCipherSuite;
use axum::http::StatusCode;
use axum::{Extension, Json};
use opaque_ke::{RegistrationUpload, ServerRegistration};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
pub struct ResetFinishRequest {
    pub reset_token: String,
    pub upload_bytes: Vec<u8>,
}

#[derive(Serialize)]
pub struct ResetFinishResponse {
    pub response: String,
}

pub async fn reset_finish(
    Extension(state): Extension<Arc<AppState>>,
    Json(request): Json<ResetFinishRequest>,
) -> Result<Json<ResetFinishResponse>, (StatusCode, String)> {
    let (user_id, expires_at) = state
        .ongoing_resets
        .lock()
        .unwrap()
        .remove(&request.reset_token)
        .ok_or((
            StatusCode::UNAUTHORIZED,
            "reset token is invalid or already used".to_string(),
        ))?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    if expires_at <= now {
        return Err((StatusCode::UNAUTHORIZED, "reset token expired".to_string()));
    }

    let reg_upload = RegistrationUpload::<DefaultCipherSuite>::deserialize(&request.upload_bytes)
        .map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                format!("Invalid registration upload bytes: {}", e),
            )
        })?;

    let server_registration = ServerRegistration::<DefaultCipherSuite>::finish(reg_upload);

    let updated = state
        .accounts_db
        .set_server_registration(user_id, server_registration)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to update account: {}", e),
            )
        })?;

    if !updated {
        return Err((
            StatusCode::UNAUTHORIZED,
            "account no longer exists".to_string(),
        ));
    }

    Ok(Json(ResetFinishResponse {
        response: "password reset successful".to_string(),
    }))
}

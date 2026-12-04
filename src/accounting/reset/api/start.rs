use crate::AppState;
use crate::accounting::account::DefaultCipherSuite;
use axum::http::StatusCode;
use axum::{Extension, Json};
use opaque_ke::{RegistrationRequest, ServerRegistration};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const RESET_TOKEN_TTL: u64 = 900;

#[derive(Deserialize)]
pub struct ResetStartRequest {
    pub identifier: String,
    pub request_bytes: Vec<u8>,
}

#[derive(Serialize)]
pub struct ResetStartResponse {
    pub reset_token: String,
    pub expires_in: u64,
    pub response_bytes: Vec<u8>,
}

pub async fn reset_start(
    Extension(state): Extension<Arc<AppState>>,
    Json(request): Json<ResetStartRequest>,
) -> Result<Json<ResetStartResponse>, (StatusCode, String)> {
    let user_id = if let Ok(Some(id)) = state.username_db.find_by_username(&request.identifier) {
        id
    } else if let Ok(Some(id)) = state.email_db.find_by_email(&request.identifier) {
        id
    } else {
        return Err((StatusCode::NOT_FOUND, "User profile not found".to_string()));
    };

    let account = state
        .accounts_db
        .find_account(user_id)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("DB read failed: {}", e),
            )
        })?
        .ok_or((
            StatusCode::NOT_FOUND,
            "Account profile data missing".to_string(),
        ))?;

    let reg_request =
        RegistrationRequest::<DefaultCipherSuite>::deserialize(&request.request_bytes).map_err(
            |e| {
                (
                    StatusCode::BAD_REQUEST,
                    format!("Invalid registration request: {}", e),
                )
            },
        )?;

    let server_start_result = ServerRegistration::<DefaultCipherSuite>::start(
        &state.setup,
        reg_request,
        account.username.as_bytes(),
    )
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("OPAQUE reset start failed: {}", e),
        )
    })?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let reset_token = format!(
        "{:016x}{:016x}",
        rand::random::<u64>(),
        rand::random::<u64>()
    );

    {
        let mut resets = state.ongoing_resets.lock().unwrap();
        resets.retain(|_, (_, expires_at)| *expires_at > now);
        resets.insert(reset_token.clone(), (user_id, now + RESET_TOKEN_TTL));
    }

    println!(
        "password reset token for {}: {}",
        account.username, reset_token
    );

    Ok(Json(ResetStartResponse {
        reset_token,
        expires_in: RESET_TOKEN_TTL,
        response_bytes: server_start_result.message.serialize().to_vec(),
    }))
}

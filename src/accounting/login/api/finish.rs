use crate::AppState;
use crate::accounting::account::DefaultCipherSuite;
use crate::accounting::jwt::create_jwt;
use axum::http::StatusCode;
use axum::{Extension, Json};
use opaque_ke::{CredentialFinalization, ServerLoginParameters};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Deserialize)]
pub struct LoginFinishRequest {
    pub login_id: String,
    pub ke3_bytes: Vec<u8>,
}

#[derive(Serialize)]
pub struct LoginFinishResponse {
    pub jwt: String,
    pub response: String,
}

pub async fn login_finish(
    Extension(state): Extension<Arc<AppState>>,
    Json(payload): Json<LoginFinishRequest>,
) -> Result<Json<LoginFinishResponse>, (StatusCode, String)> {
    let (login_state, user_id, role) = state
        .ongoing_logins
        .lock()
        .unwrap()
        .remove(&payload.login_id)
        .ok_or((
            StatusCode::UNAUTHORIZED,
            "session expired or invalid transaction id".to_string(),
        ))?;

    let credential_finalization = CredentialFinalization::<DefaultCipherSuite>::deserialize(
        &payload.ke3_bytes,
    )
    .map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            format!("invalid KE3 packet signature structure: {}", e),
        )
    })?;

    let server_login_finish_result = login_state
        .finish(credential_finalization, ServerLoginParameters::default())
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let _session_key = server_login_finish_result.session_key;

    let username = state
        .accounts_db
        .find_account(user_id)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or((
            StatusCode::UNAUTHORIZED,
            "account no longer exists".to_string(),
        ))?
        .username;

    let jwt = create_jwt(user_id, &username, role)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let response = LoginFinishResponse {
        jwt,
        response: "login successful".to_string(),
    };

    Ok(Json(response))
}

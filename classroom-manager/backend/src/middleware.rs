use axum::http::HeaderMap;
use sqlx::SqlitePool;

use crate::{errors::AppError, models::User};

pub fn session_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get("cookie")
        .and_then(|value| value.to_str().ok())
        .and_then(|cookie| {
            cookie
                .split(';')
                .map(str::trim)
                .find_map(|part| part.strip_prefix("session_id="))
                .map(str::to_string)
        })
}

pub async fn current_user(db: &SqlitePool, headers: &HeaderMap) -> Result<User, AppError> {
    let session = session_id(headers).ok_or(AppError::Unauthorized)?;
    sqlx::query_as::<_, User>(
        "SELECT u.id, u.name, u.email, u.role, u.assigned_seat_id
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.id = ?",
    )
    .bind(session)
    .fetch_optional(db)
    .await
    .map_err(|_| AppError::Internal)?
    .ok_or(AppError::Unauthorized)
}

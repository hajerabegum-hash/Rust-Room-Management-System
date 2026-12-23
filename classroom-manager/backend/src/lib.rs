pub mod auth;
pub mod config;
pub mod db;
pub mod errors;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod repositories;
pub mod routes;
pub mod services;
pub mod state;

#[cfg(test)]
#[path = "../tests/application.rs"]
mod application_tests;

use axum::{
    Router,
    http::{
        HeaderValue, Method,
        header::{AUTHORIZATION, CONTENT_TYPE, COOKIE},
    },
};
use std::io::{self, ErrorKind};
use tower_http::cors::CorsLayer;

pub async fn create_app() -> Result<Router, state::StartupError> {
    let state = state::AppState::from_env().await?;
    let app_env = config::app_env()?;
    let origins = config::frontend_origins(&app_env)?;
    if origins.is_empty() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "FRONTEND_ORIGINS must contain at least one origin",
        )
        .into());
    }
    let cors = if origins.iter().any(|origin| origin == "*") {
        CorsLayer::very_permissive()
    } else {
        let allowed: Result<Vec<HeaderValue>, _> = origins
            .iter()
            .map(|origin| {
                origin.parse().map_err(|error| {
                    io::Error::new(
                        ErrorKind::InvalidInput,
                        format!("FRONTEND_ORIGINS contains an invalid origin: {error}"),
                    )
                })
            })
            .collect();
        let allowed = allowed?;
        CorsLayer::new()
            .allow_origin(allowed)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([AUTHORIZATION, CONTENT_TYPE, COOKIE])
            .allow_credentials(true)
    };
    Ok(Router::new()
        .merge(routes::api_routes())
        .with_state(state)
        .layer(cors)
        .layer(tower_http::trace::TraceLayer::new_for_http()))
}

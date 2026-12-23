pub mod auth;
pub mod config;
pub mod errors;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod repositories;
pub mod routes;
pub mod services;
pub mod state;

use axum::{
    Router,
    http::{
        Method,
        header::{AUTHORIZATION, CONTENT_TYPE, COOKIE},
    },
};
use tower_http::cors::CorsLayer;

pub async fn create_app() -> Router {
    dotenvy::dotenv().ok();
    let state = state::AppState::from_env().await;
    let origins = config::frontend_origins();
    let cors = if origins.iter().any(|origin| origin == "*") {
        CorsLayer::very_permissive()
    } else {
        let allowed: Vec<_> = origins
            .iter()
            .filter_map(|origin| origin.parse().ok())
            .collect();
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
    Router::new()
        .merge(routes::api_routes())
        .with_state(state)
        .layer(cors)
        .layer(tower_http::trace::TraceLayer::new_for_http())
}

use std::env;

pub fn database_url() -> String {
    env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://classroom.db?mode=rwc".to_string())
}

pub fn frontend_origins() -> Vec<String> {
    env::var("FRONTEND_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:5173".to_string())
        .split(',')
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

pub fn cookie_secure() -> bool {
    env::var("COOKIE_SECURE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(false)
}

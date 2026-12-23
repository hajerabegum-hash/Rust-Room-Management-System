use crate::db::{Db, run_migrations};
use std::error::Error;

pub type StartupError = Box<dyn Error + Send + Sync>;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
}

impl AppState {
    pub async fn from_env() -> Result<Self, StartupError> {
        let url = crate::config::turso_database_url()?;
        let token = crate::config::turso_auth_token()?;
        let db = connect_database(&url, &token).await?;
        Ok(Self { db })
    }

    pub async fn for_test(db: Db) -> Self {
        Self { db }
    }
}

pub async fn connect_database(url: &str, token: &str) -> Result<Db, StartupError> {
    let db = Db::remote(url, token).await.map_err(|error| {
        tracing::error!(error = %error, "Turso database connection failed");
        error
    })?;
    tracing::info!("Turso libSQL database connection established");
    run_migrations(&db).await.map_err(|error| {
        tracing::error!(error = %error, "Database migrations failed");
        error
    })?;
    tracing::info!("Database migrations completed successfully");
    Ok(db)
}

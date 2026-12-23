use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use std::path::Path;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
}

impl AppState {
    pub async fn from_env() -> Self {
        let url = crate::config::database_url();
        if let Some(path) = url.strip_prefix("sqlite://")
            && let Some(parent) = Path::new(path).parent()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        let db = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(&url)
            .await
            .expect("Could not connect to SQLite");
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .expect("Migration failed");
        Self { db }
    }

    pub async fn for_test(db: SqlitePool) -> Self {
        Self { db }
    }
}

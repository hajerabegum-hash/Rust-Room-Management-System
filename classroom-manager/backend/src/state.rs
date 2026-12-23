use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{error::Error, str::FromStr, time::Duration};

pub type StartupError = Box<dyn Error + Send + Sync>;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
}

impl AppState {
    pub async fn from_env() -> Result<Self, StartupError> {
        let app_env = crate::config::app_env()?;
        let url = crate::config::database_url(&app_env)?;
        let db = connect_database(&url, app_env.eq_ignore_ascii_case("production")).await?;
        Ok(Self { db })
    }

    pub async fn for_test(db: SqlitePool) -> Self {
        Self { db }
    }
}

pub async fn connect_database(url: &str, production: bool) -> Result<SqlitePool, StartupError> {
    let options = SqliteConnectOptions::from_str(url)
        .map_err(|error| format!("DATABASE_URL is not a valid SQLite URL: {error}"))?
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));

    let filename = options.get_filename();
    if production && is_memory_database(url) {
        return Err("Production DATABASE_URL must point to a persistent SQLite file".into());
    }
    if !is_memory_database(url)
        && let Some(parent) = filename
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        let error = format!(
            "Could not create SQLite database directory {}: {error}",
            parent.display()
        );
        tracing::error!("{error}");
        return Err(error.into());
    }

    let db = match SqlitePoolOptions::new()
        .min_connections(1)
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(options)
        .await
    {
        Ok(db) => {
            tracing::info!("SQLite database connection established");
            db
        }
        Err(error) => {
            tracing::error!("SQLite database connection failed: {error}");
            return Err(error.into());
        }
    };

    if let Err(error) = sqlx::migrate!("./migrations").run(&db).await {
        tracing::error!("Database migrations failed: {error}");
        return Err(error.into());
    }
    tracing::info!("Database migrations completed successfully");

    Ok(db)
}

fn is_memory_database(url: &str) -> bool {
    let sqlite_url = url
        .strip_prefix("sqlite://")
        .or_else(|| url.strip_prefix("sqlite:"))
        .unwrap_or(url);
    let (filename, query) = sqlite_url.split_once('?').unwrap_or((sqlite_url, ""));
    filename == ":memory:" || query.split('&').any(|parameter| parameter == "mode=memory")
}

#[cfg(test)]
mod tests {
    use super::connect_database;
    use std::{fs, path::PathBuf};
    use uuid::Uuid;

    fn test_directory() -> PathBuf {
        std::env::temp_dir().join(format!("classroom-manager-{}", Uuid::new_v4()))
    }

    fn sqlite_url(path: &std::path::Path) -> String {
        format!(
            "sqlite://{}?mode=rwc",
            path.display().to_string().replace('\\', "/")
        )
    }

    #[tokio::test]
    async fn initializes_database_in_existing_parent_and_runs_migrations() {
        let directory = test_directory();
        fs::create_dir_all(&directory).unwrap();
        let database_file = directory.join("classroom.db");
        let db = connect_database(&sqlite_url(&database_file), false)
            .await
            .unwrap();

        assert!(database_file.exists());
        let table_exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='users'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(table_exists, 1);
        db.close().await;
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn creates_missing_parent_directories_before_connecting() {
        let directory = test_directory().join("nested").join("data");
        let database_file = directory.join("classroom.db");
        let db = connect_database(&sqlite_url(&database_file), false)
            .await
            .unwrap();

        assert!(directory.is_dir());
        assert!(database_file.is_file());
        let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(foreign_keys, 1);
        db.close().await;
        fs::remove_dir_all(directory.ancestors().nth(2).unwrap()).unwrap();
    }

    #[tokio::test]
    async fn preserves_data_after_reconnecting() {
        let directory = test_directory();
        fs::create_dir_all(&directory).unwrap();
        let database_file = directory.join("classroom.db");
        let url = sqlite_url(&database_file);

        let db = connect_database(&url, false).await.unwrap();
        sqlx::query("INSERT INTO rooms(id, name) VALUES('persisted-room', 'Persistent')")
            .execute(&db)
            .await
            .unwrap();
        db.close().await;

        let db = connect_database(&url, false).await.unwrap();
        let name: String = sqlx::query_scalar("SELECT name FROM rooms WHERE id='persisted-room'")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(name, "Persistent");
        db.close().await;
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn rejects_an_in_memory_database_in_production() {
        assert!(connect_database("sqlite::memory:", true).await.is_err());
    }
}

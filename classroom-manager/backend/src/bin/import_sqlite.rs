use classroom_backend::{
    config,
    db::{Db, run_migrations},
};
use libsql::{Builder, Connection, OpenFlags, Value, params_from_iter};
use std::{error::Error, path::Path};

const TABLES: &[&str] = &[
    "rooms", "tables", "seats", "users", "tasks", "subtasks", "sessions",
];

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    std::thread::Builder::new()
        .name("sqlite-import".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| -> Result<(), Box<dyn Error + Send + Sync>> {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;
            runtime.block_on(run())
        })?
        .join()
        .map_err(|_| std::io::Error::other("SQLite importer thread panicked"))?
}

async fn run() -> Result<(), Box<dyn Error + Send + Sync>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("classroom_backend=info".parse()?)
                .add_directive("import_sqlite=info".parse()?),
        )
        .init();

    let path = std::env::args()
        .nth(1)
        .ok_or("Usage: cargo run --bin import_sqlite -- <path-to-classroom.db>")?;
    if !Path::new(&path).is_file() {
        return Err(format!("SQLite import file does not exist: {path}").into());
    }

    let source = Builder::new_local(&path)
        .flags(OpenFlags::SQLITE_OPEN_READ_ONLY)
        .build()
        .await?;
    let source = source.connect()?;

    let url = config::turso_database_url()?;
    let token = config::turso_auth_token()?;
    let destination = Db::remote(&url, &token).await?;
    run_migrations(&destination).await?;
    let destination = destination.connect().await?;

    for table in TABLES {
        let before = row_count(&destination, table).await?;
        let imported = import_table(&source, &destination, table).await?;
        let after = row_count(&destination, table).await?;
        if after < imported {
            return Err(format!(
                "Import verification failed for {table}: copied {imported} source rows but found only {after} at the destination"
            )
            .into());
        }
        tracing::info!(
            table,
            source_rows = imported,
            destination_rows_before = before,
            destination_rows_after = after,
            "SQLite table import verified"
        );
    }

    Ok(())
}

async fn row_count(connection: &Connection, table: &str) -> Result<u64, libsql::Error> {
    let mut rows = connection
        .query(&format!("SELECT COUNT(*) FROM {table}"), ())
        .await?;
    let row = rows
        .next()
        .await?
        .ok_or_else(|| libsql::Error::QueryReturnedNoRows)?;
    row.get(0)
}

async fn import_table(
    source: &Connection,
    destination: &Connection,
    table: &str,
) -> Result<u64, Box<dyn Error + Send + Sync>> {
    let mut rows = source.query(&format!("SELECT * FROM {table}"), ()).await?;
    let mut imported = 0;

    while let Some(row) = rows.next().await? {
        let values = (0..row.column_count())
            .map(|column| row.get_value(column))
            .collect::<Result<Vec<Value>, _>>()?;
        let placeholders = (1..=values.len())
            .map(|index| format!("?{index}"))
            .collect::<Vec<_>>()
            .join(",");
        let insert = format!("INSERT OR IGNORE INTO {table} VALUES ({placeholders})");
        let changes = destination
            .execute(&insert, params_from_iter(values.clone()))
            .await?;

        if changes > 0 {
            imported += 1;
            continue;
        }

        let select = format!("SELECT * FROM {table} WHERE id = ?1");
        let mut existing = destination.query(&select, [values[0].clone()]).await?;
        let Some(existing) = existing.next().await? else {
            return Err(format!(
                "Conflicting unique value while importing {table}; no matching primary-key row exists"
            )
            .into());
        };
        let mut matches = true;
        for (index, expected) in values.iter().enumerate() {
            let index = i32::try_from(index)?;
            if existing.get_value(index)? != *expected {
                matches = false;
                break;
            }
        }
        if !matches {
            return Err(format!(
                "Conflicting existing data for primary key in {table}; destination was not overwritten"
            )
            .into());
        }
        imported += 1;
    }

    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use classroom_backend::db::{query, run_migrations};

    #[tokio::test]
    async fn imports_idempotently_and_refuses_to_overwrite_destination_rows() {
        let directory = tempfile::tempdir().unwrap();
        let source_path = directory.path().join("source.db");
        let destination_path = directory.path().join("destination.db");
        let source_db = Db::local(source_path.to_str().unwrap()).await.unwrap();
        run_migrations(&source_db).await.unwrap();
        query("INSERT INTO rooms(id,name) VALUES('room-1','Source Room')")
            .execute(&source_db)
            .await
            .unwrap();
        drop(source_db);

        let source = Builder::new_local(source_path.to_str().unwrap())
            .flags(OpenFlags::SQLITE_OPEN_READ_ONLY)
            .build()
            .await
            .unwrap();
        let source = source.connect().unwrap();
        let destination_db = Db::local(destination_path.to_str().unwrap()).await.unwrap();
        run_migrations(&destination_db).await.unwrap();
        let destination = destination_db.connect().await.unwrap();

        assert_eq!(
            import_table(&source, &destination, "rooms").await.unwrap(),
            1
        );
        assert_eq!(
            import_table(&source, &destination, "rooms").await.unwrap(),
            1
        );

        query("UPDATE rooms SET name='Destination Room' WHERE id='room-1'")
            .execute(&destination_db)
            .await
            .unwrap();
        assert!(import_table(&source, &destination, "rooms").await.is_err());

        let mut rows = source
            .query("SELECT name FROM rooms WHERE id='room-1'", ())
            .await
            .unwrap();
        let row = rows.next().await.unwrap().unwrap();
        let source_name: String = row.get(0).unwrap();
        assert_eq!(source_name, "Source Room");
    }
}

use libsql::{Builder, Connection, Database, Row, Value, params_from_iter};
use std::{error::Error, fmt, marker::PhantomData, sync::Arc};

#[derive(Clone)]
pub struct Db {
    inner: Arc<Database>,
}

#[derive(Debug)]
pub struct DbError(String);

impl DbError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for DbError {}

impl From<libsql::Error> for DbError {
    fn from(error: libsql::Error) -> Self {
        tracing::error!(error = %error, "libSQL operation failed");
        Self::new(format!("libSQL operation failed: {error}"))
    }
}

impl Db {
    pub async fn remote(url: &str, auth_token: &str) -> Result<Self, DbError> {
        if !(url.starts_with("libsql://") || url.starts_with("https://")) {
            return Err(DbError::new(
                "TURSO_DATABASE_URL must use the libsql:// or https:// scheme",
            ));
        }
        if auth_token.trim().is_empty() {
            return Err(DbError::new("TURSO_AUTH_TOKEN must not be empty"));
        }

        let database = Builder::new_remote(url.to_owned(), auth_token.to_owned())
            .build()
            .await
            .map_err(DbError::from)?;
        Ok(Self {
            inner: Arc::new(database),
        })
    }

    #[cfg(any(test, feature = "sqlite-import"))]
    pub async fn local(path: &str) -> Result<Self, DbError> {
        let database = Builder::new_local(path)
            .build()
            .await
            .map_err(DbError::from)?;
        Ok(Self {
            inner: Arc::new(database),
        })
    }

    pub async fn connect(&self) -> Result<Connection, DbError> {
        let connection = self.inner.connect().map_err(DbError::from)?;
        connection
            .execute("PRAGMA foreign_keys = ON", ())
            .await
            .map_err(DbError::from)?;
        Ok(connection)
    }

    pub async fn health_check(&self) -> Result<(), DbError> {
        let connection = self.connect().await?;
        connection
            .query("SELECT 1", ())
            .await
            .map_err(DbError::from)?;
        Ok(())
    }
}

pub trait QueryExecutor {
    fn database(&self) -> &Db;
}

impl QueryExecutor for Db {
    fn database(&self) -> &Db {
        self
    }
}

pub trait IntoDbValue {
    fn into_db_value(self) -> Value;
}

impl IntoDbValue for Value {
    fn into_db_value(self) -> Value {
        self
    }
}

impl IntoDbValue for String {
    fn into_db_value(self) -> Value {
        Value::Text(self)
    }
}

impl IntoDbValue for &str {
    fn into_db_value(self) -> Value {
        Value::Text(self.to_owned())
    }
}

impl<T: IntoDbValue> IntoDbValue for Option<T> {
    fn into_db_value(self) -> Value {
        self.map(IntoDbValue::into_db_value).unwrap_or(Value::Null)
    }
}

impl<T: IntoDbValue + Clone> IntoDbValue for &T {
    fn into_db_value(self) -> Value {
        self.clone().into_db_value()
    }
}

impl IntoDbValue for i64 {
    fn into_db_value(self) -> Value {
        Value::Integer(self)
    }
}

impl IntoDbValue for i32 {
    fn into_db_value(self) -> Value {
        Value::Integer(i64::from(self))
    }
}

impl IntoDbValue for bool {
    fn into_db_value(self) -> Value {
        Value::Integer(i64::from(self))
    }
}

#[derive(Clone)]
pub struct Query {
    sql: String,
    params: Vec<Value>,
}

pub fn query(sql: &str) -> Query {
    Query {
        sql: sql.to_owned(),
        params: Vec::new(),
    }
}

impl Query {
    pub fn bind(mut self, value: impl IntoDbValue) -> Self {
        self.params.push(value.into_db_value());
        self
    }

    pub async fn execute(self, db: &Db) -> Result<ExecResult, DbError> {
        let connection = db.connect().await?;
        let rows_affected = connection
            .execute(&self.sql, params_from_iter(self.params))
            .await
            .map_err(DbError::from)?;
        Ok(ExecResult { rows_affected })
    }
}

pub struct ExecResult {
    rows_affected: u64,
}

impl ExecResult {
    pub fn rows_affected(&self) -> u64 {
        self.rows_affected
    }
}

pub struct QueryAs<E, T> {
    query: Query,
    executor: PhantomData<E>,
    output: PhantomData<T>,
}

pub fn query_as<E, T>(sql: &str) -> QueryAs<E, T> {
    QueryAs {
        query: query(sql),
        executor: PhantomData,
        output: PhantomData,
    }
}

impl<E: QueryExecutor, T: FromRow> QueryAs<E, T> {
    pub fn bind(mut self, value: impl IntoDbValue) -> Self {
        self.query = self.query.bind(value);
        self
    }

    pub async fn fetch_optional(self, executor: &E) -> Result<Option<T>, DbError> {
        let connection = executor.database().connect().await?;
        let mut rows = connection
            .query(&self.query.sql, params_from_iter(self.query.params))
            .await
            .map_err(DbError::from)?;
        rows.next()
            .await
            .map_err(DbError::from)?
            .map(|row| T::from_row(&row))
            .transpose()
    }

    pub async fn fetch_one(self, executor: &E) -> Result<T, DbError> {
        self.fetch_optional(executor)
            .await?
            .ok_or_else(|| DbError::new("query returned no rows"))
    }

    pub async fn fetch_all(self, executor: &E) -> Result<Vec<T>, DbError> {
        let connection = executor.database().connect().await?;
        let mut rows = connection
            .query(&self.query.sql, params_from_iter(self.query.params))
            .await
            .map_err(DbError::from)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().await.map_err(DbError::from)? {
            result.push(T::from_row(&row)?);
        }
        Ok(result)
    }
}

pub struct QueryScalar<E, T> {
    query: Query,
    executor: PhantomData<E>,
    output: PhantomData<T>,
}

pub fn query_scalar<E, T>(sql: &str) -> QueryScalar<E, T> {
    QueryScalar {
        query: query(sql),
        executor: PhantomData,
        output: PhantomData,
    }
}

impl<E: QueryExecutor, T: FromRow> QueryScalar<E, T> {
    pub fn bind(mut self, value: impl IntoDbValue) -> Self {
        self.query = self.query.bind(value);
        self
    }

    pub async fn fetch_optional(self, executor: &E) -> Result<Option<T>, DbError> {
        let connection = executor.database().connect().await?;
        let mut rows = connection
            .query(&self.query.sql, params_from_iter(self.query.params))
            .await
            .map_err(DbError::from)?;
        rows.next()
            .await
            .map_err(DbError::from)?
            .map(|row| T::from_row(&row))
            .transpose()
    }

    pub async fn fetch_one(self, executor: &E) -> Result<T, DbError> {
        self.fetch_optional(executor)
            .await?
            .ok_or_else(|| DbError::new("query returned no rows"))
    }
}

pub trait FromRow: Sized {
    fn from_row(row: &Row) -> Result<Self, DbError>;
}

impl FromRow for String {
    fn from_row(row: &Row) -> Result<Self, DbError> {
        row.get(0).map_err(DbError::from)
    }
}

impl FromRow for i64 {
    fn from_row(row: &Row) -> Result<Self, DbError> {
        row.get(0).map_err(DbError::from)
    }
}

impl FromRow for Option<String> {
    fn from_row(row: &Row) -> Result<Self, DbError> {
        row.get(0).map_err(DbError::from)
    }
}

pub async fn run_migrations(db: &Db) -> Result<(), DbError> {
    const MIGRATIONS: &[(&str, &str)] = &[(
        "20260101000000_initial",
        include_str!("../migrations/20260101000000_initial.sql"),
    )];

    let connection = db.connect().await?;
    connection
        .execute(
            "CREATE TABLE IF NOT EXISTS _app_migrations (
                version TEXT PRIMARY KEY,
                applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            (),
        )
        .await
        .map_err(DbError::from)?;

    for (version, sql) in MIGRATIONS {
        let mut rows = connection
            .query(
                "SELECT version FROM _app_migrations WHERE version = ?",
                [*version],
            )
            .await
            .map_err(DbError::from)?;
        if rows.next().await.map_err(DbError::from)?.is_some() {
            continue;
        }

        let transaction = connection.transaction().await.map_err(DbError::from)?;
        for statement in sql.split(';').map(str::trim).filter(|sql| !sql.is_empty()) {
            transaction
                .execute(statement, ())
                .await
                .map_err(DbError::from)?;
        }
        transaction
            .execute(
                "INSERT INTO _app_migrations(version) VALUES (?)",
                [*version],
            )
            .await
            .map_err(DbError::from)?;
        transaction.commit().await.map_err(DbError::from)?;
        tracing::info!(migration = version, "Applied database migration");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Db;
    use std::{env, error::Error};

    #[tokio::test]
    async fn turso_remote_connection_can_be_checked_opt_in()
    -> Result<(), Box<dyn Error + Send + Sync>> {
        if env::var("RUN_TURSO_INTEGRATION_TESTS").as_deref() != Ok("true") {
            return Ok(());
        }

        if std::path::Path::new(".env").exists() {
            dotenvy::dotenv()?;
        }

        let url = env::var("TURSO_DATABASE_URL")?;
        let token = env::var("TURSO_AUTH_TOKEN")?;
        let db = Db::remote(&url, &token).await?;
        db.health_check().await?;
        Ok(())
    }
}

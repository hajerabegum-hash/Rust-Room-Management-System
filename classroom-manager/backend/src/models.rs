use crate::db::FromRow;
use chrono::NaiveDateTime;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum Role {
    ADMIN,
    USER,
}

#[derive(Clone, Debug, Serialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
    pub assigned_seat_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: NaiveDateTime,
}

#[derive(Clone, Debug, Serialize)]
pub struct RoomSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub tables: i64,
    pub seats: i64,
    pub tasks: i64,
    pub completed_tasks: i64,
    pub pending_tasks: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Table {
    pub id: String,
    pub room_id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Seat {
    pub id: String,
    pub table_id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Task {
    pub id: String,
    pub room_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub assignment_type: String,
    pub assigned_table_id: Option<String>,
    pub assigned_seat_id: Option<String>,
    pub created_by: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Clone, Debug, Serialize)]
pub struct Subtask {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

fn timestamp(row: &libsql::Row, index: i32) -> Result<NaiveDateTime, crate::db::DbError> {
    let value: String = row.get(index)?;
    NaiveDateTime::parse_from_str(&value, "%Y-%m-%d %H:%M:%S%.f")
        .or_else(|_| NaiveDateTime::parse_from_str(&value, "%Y-%m-%d %H:%M:%S"))
        .map_err(|error| crate::db::DbError::new(format!("Invalid database timestamp: {error}")))
}

impl FromRow for User {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            email: row.get(2)?,
            role: row.get(3)?,
            assigned_seat_id: row.get(4)?,
        })
    }
}

impl FromRow for Room {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            created_at: timestamp(row, 3)?,
        })
    }
}

impl FromRow for RoomSummary {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            tables: row.get(3)?,
            seats: row.get(4)?,
            tasks: row.get(5)?,
            completed_tasks: row.get(6)?,
            pending_tasks: row.get(7)?,
        })
    }
}

impl FromRow for Table {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok(Self {
            id: row.get(0)?,
            room_id: row.get(1)?,
            name: row.get(2)?,
        })
    }
}

impl FromRow for Seat {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok(Self {
            id: row.get(0)?,
            table_id: row.get(1)?,
            name: row.get(2)?,
        })
    }
}

impl FromRow for Task {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok(Self {
            id: row.get(0)?,
            room_id: row.get(1)?,
            title: row.get(2)?,
            description: row.get(3)?,
            status: row.get(4)?,
            assignment_type: row.get(5)?,
            assigned_table_id: row.get(6)?,
            assigned_seat_id: row.get(7)?,
            created_by: row.get(8)?,
            created_at: timestamp(row, 9)?,
            updated_at: timestamp(row, 10)?,
        })
    }
}

impl FromRow for Subtask {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok(Self {
            id: row.get(0)?,
            task_id: row.get(1)?,
            title: row.get(2)?,
            description: row.get(3)?,
            status: row.get(4)?,
            created_at: timestamp(row, 5)?,
            updated_at: timestamp(row, 6)?,
        })
    }
}

impl FromRow for (String, String, String, String, Option<String>, String) {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
        ))
    }
}

impl FromRow for (i64, i64) {
    fn from_row(row: &libsql::Row) -> Result<Self, crate::db::DbError> {
        Ok((row.get(0)?, row.get(1)?))
    }
}

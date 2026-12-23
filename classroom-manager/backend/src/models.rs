use chrono::NaiveDateTime;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, sqlx::Type, PartialEq, Eq)]
#[sqlx(type_name = "TEXT")]
pub enum Role {
    ADMIN,
    USER,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
    pub assigned_seat_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: NaiveDateTime,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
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

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct Table {
    pub id: String,
    pub room_id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct Seat {
    pub id: String,
    pub table_id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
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

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct Subtask {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordVerifier},
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{errors::AppError, middleware::current_user, models::*, state::AppState};

#[derive(Deserialize)]
pub struct LoginRequest {
    email: String,
    password: String,
}
#[derive(Serialize)]
pub struct LoginResponse {
    user: User,
}

#[derive(Deserialize)]
pub struct NameInput {
    name: String,
    description: Option<String>,
}
#[derive(Deserialize)]
pub struct TableInput {
    name: String,
}
#[derive(Deserialize)]
pub struct SeatInput {
    name: String,
}
#[derive(Deserialize)]
pub struct TaskInput {
    room_id: String,
    title: String,
    description: Option<String>,
    status: Option<String>,
    assignment_type: String,
    assigned_table_id: Option<String>,
    assigned_seat_id: Option<String>,
}
#[derive(Deserialize)]
pub struct StatusInput {
    status: String,
}
#[derive(Deserialize)]
pub struct SubtaskInput {
    title: String,
    description: Option<String>,
    status: Option<String>,
}

fn require_admin(user: &User) -> Result<(), AppError> {
    if user.role == "ADMIN" {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn validate_status(status: &str) -> Result<(), AppError> {
    if matches!(status, "todo" | "in_progress" | "done") {
        Ok(())
    } else {
        Err(AppError::BadRequest("Invalid task status".into()))
    }
}

pub async fn health() -> StatusCode {
    StatusCode::OK
}

pub async fn login(
    State(state): State<AppState>,
    Json(input): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    let row: Option<(String, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, name, email, role, assigned_seat_id, password_hash FROM users WHERE email = ?",
    )
    .bind(input.email.trim().to_lowercase())
    .fetch_optional(&state.db)
    .await
    .map_err(|_| AppError::Internal)?;
    let Some((id, name, email, role, assigned_seat_id, password_hash)) = row else {
        return Err(AppError::Unauthorized);
    };
    let parsed = PasswordHash::new(&password_hash).map_err(|_| AppError::Internal)?;
    Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed)
        .map_err(|_| AppError::Unauthorized)?;
    let session_id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO sessions(id,user_id) VALUES(?,?)")
        .bind(&session_id)
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let mut headers = HeaderMap::new();
    let secure = if crate::config::cookie_secure() {
        "; Secure"
    } else {
        ""
    };
    let cookie =
        format!("session_id={session_id}; HttpOnly; Path=/; SameSite=Lax{secure}; Max-Age=86400");
    headers.insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| AppError::Internal)?,
    );
    Ok((
        headers,
        Json(LoginResponse {
            user: User {
                id,
                name,
                email,
                role,
                assigned_seat_id,
            },
        }),
    ))
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, AppError> {
    if let Some(session) = crate::middleware::session_id(&headers) {
        let _ = sqlx::query("DELETE FROM sessions WHERE id=?")
            .bind(session)
            .execute(&state.db)
            .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<User>, AppError> {
    Ok(Json(current_user(&state.db, &headers).await?))
}

pub async fn list_rooms(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<RoomSummary>>, AppError> {
    current_user(&state.db, &headers).await?;
    let rooms = sqlx::query_as::<_, RoomSummary>(
        "SELECT r.id,r.name,r.description,
          (SELECT COUNT(*) FROM tables t WHERE t.room_id=r.id) tables,
          (SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE t.room_id=r.id) seats,
          (SELECT COUNT(*) FROM tasks k WHERE k.room_id=r.id) tasks,
          (SELECT COUNT(*) FROM tasks k WHERE k.room_id=r.id AND k.status='done') completed_tasks,
          (SELECT COUNT(*) FROM tasks k WHERE k.room_id=r.id AND k.status!='done') pending_tasks
         FROM rooms r ORDER BY r.created_at DESC",
    ).fetch_all(&state.db).await.map_err(|_| AppError::Internal)?;
    Ok(Json(rooms))
}

pub async fn create_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<NameInput>,
) -> Result<(StatusCode, Json<Room>), AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("Room name is required".into()));
    }
    let id = Uuid::new_v4().to_string();
    let result = sqlx::query("INSERT INTO rooms(id,name,description) VALUES(?,?,?)")
        .bind(&id)
        .bind(input.name.trim())
        .bind(input.description)
        .execute(&state.db)
        .await;
    if result.is_err() {
        return Err(AppError::Conflict(
            "A room with that name already exists".into(),
        ));
    }
    let room = sqlx::query_as::<_, Room>("SELECT * FROM rooms WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    Ok((StatusCode::CREATED, Json(room)))
}

pub async fn get_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<RoomSummary>, AppError> {
    current_user(&state.db, &headers).await?;
    sqlx::query_as::<_, RoomSummary>(
        "SELECT r.id,r.name,r.description,
          (SELECT COUNT(*) FROM tables t WHERE t.room_id=r.id) tables,
          (SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE t.room_id=r.id) seats,
          (SELECT COUNT(*) FROM tasks k WHERE k.room_id=r.id) tasks,
          (SELECT COUNT(*) FROM tasks k WHERE k.room_id=r.id AND k.status='done') completed_tasks,
          (SELECT COUNT(*) FROM tasks k WHERE k.room_id=r.id AND k.status!='done') pending_tasks
         FROM rooms r WHERE r.id=?",
    ).bind(id).fetch_optional(&state.db).await.map_err(|_| AppError::Internal)?.map(Json).ok_or(AppError::NotFound)
}

pub async fn update_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<NameInput>,
) -> Result<Json<Room>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("Room name is required".into()));
    }
    sqlx::query("UPDATE rooms SET name=?,description=? WHERE id=?")
        .bind(input.name.trim())
        .bind(input.description)
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Conflict("A room with that name already exists".into()))?;
    sqlx::query_as::<_, Room>("SELECT * FROM rooms WHERE id=?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .map(Json)
        .ok_or(AppError::NotFound)
}

pub async fn delete_room(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    let result = sqlx::query("DELETE FROM rooms WHERE id=?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    if result.rows_affected() == 0 {
        Err(AppError::NotFound)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

pub async fn list_tables(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<Json<Vec<Table>>, AppError> {
    current_user(&state.db, &headers).await?;
    let rows = sqlx::query_as::<_, Table>(
        "SELECT id,room_id,name FROM tables WHERE room_id=? ORDER BY name",
    )
    .bind(room_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| AppError::Internal)?;
    Ok(Json(rows))
}

pub async fn create_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
    Json(input): Json<TableInput>,
) -> Result<(StatusCode, Json<Table>), AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("Table name is required".into()));
    }
    let id = Uuid::new_v4().to_string();
    let result = sqlx::query("INSERT INTO tables(id,room_id,name) VALUES(?,?,?)")
        .bind(&id)
        .bind(&room_id)
        .bind(input.name.trim())
        .execute(&state.db)
        .await;
    if result.is_err() {
        return Err(AppError::Conflict(
            "A table with that name already exists in this room".into(),
        ));
    }
    let table = sqlx::query_as::<_, Table>("SELECT id,room_id,name FROM tables WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    Ok((StatusCode::CREATED, Json(table)))
}

pub async fn update_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<TableInput>,
) -> Result<Json<Table>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("Table name is required".into()));
    }
    sqlx::query("UPDATE tables SET name=? WHERE id=?")
        .bind(input.name.trim())
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Conflict("Duplicate table name".into()))?;
    sqlx::query_as::<_, Table>("SELECT id,room_id,name FROM tables WHERE id=?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .map(Json)
        .ok_or(AppError::NotFound)
}

pub async fn delete_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    let r = sqlx::query("DELETE FROM tables WHERE id=?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    if r.rows_affected() == 0 {
        Err(AppError::NotFound)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

pub async fn list_seats(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
) -> Result<Json<Vec<Seat>>, AppError> {
    current_user(&state.db, &headers).await?;
    let rows = sqlx::query_as::<_, Seat>(
        "SELECT id,table_id,name FROM seats WHERE table_id=? ORDER BY name",
    )
    .bind(table_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| AppError::Internal)?;
    Ok(Json(rows))
}

pub async fn create_seat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
    Json(input): Json<SeatInput>,
) -> Result<(StatusCode, Json<Seat>), AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("Seat name is required".into()));
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO seats(id,table_id,name) VALUES(?,?,?)")
        .bind(&id)
        .bind(&table_id)
        .bind(input.name.trim())
        .execute(&state.db)
        .await
        .map_err(|_| {
            AppError::Conflict("A seat with that name already exists at this table".into())
        })?;
    let seat = sqlx::query_as::<_, Seat>("SELECT id,table_id,name FROM seats WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    Ok((StatusCode::CREATED, Json(seat)))
}

pub async fn update_seat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<SeatInput>,
) -> Result<Json<Seat>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest("Seat name is required".into()));
    }
    sqlx::query("UPDATE seats SET name=? WHERE id=?")
        .bind(input.name.trim())
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Conflict("Duplicate seat name".into()))?;
    sqlx::query_as::<_, Seat>("SELECT id,table_id,name FROM seats WHERE id=?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .map(Json)
        .ok_or(AppError::NotFound)
}

pub async fn delete_seat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    let r = sqlx::query("DELETE FROM seats WHERE id=?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    if r.rows_affected() == 0 {
        Err(AppError::NotFound)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

async fn validate_task_assignment(
    db: &sqlx::SqlitePool,
    room_id: &str,
    assignment_type: &str,
    table_id: Option<&str>,
    seat_id: Option<&str>,
) -> Result<(), AppError> {
    if !matches!(assignment_type, "table" | "seat") {
        return Err(AppError::BadRequest(
            "Assignment type must be table or seat".into(),
        ));
    }
    match assignment_type {
        "table" => {
            let Some(table_id) = table_id else {
                return Err(AppError::BadRequest("assigned_table_id is required".into()));
            };
            if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tables WHERE id=? AND room_id=?")
                .bind(table_id)
                .bind(room_id)
                .fetch_one(db)
                .await
                .unwrap_or(0)
                == 0
            {
                return Err(AppError::BadRequest(
                    "Table does not belong to selected room".into(),
                ));
            }
        }
        "seat" => {
            let Some(seat_id) = seat_id else {
                return Err(AppError::BadRequest("assigned_seat_id is required".into()));
            };
            if sqlx::query_scalar::<_,i64>("SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE s.id=? AND t.room_id=?").bind(seat_id).bind(room_id).fetch_one(db).await.unwrap_or(0)==0 {
                return Err(AppError::BadRequest("Seat does not belong to selected room".into()));
            }
        }
        _ => {}
    }
    if (assignment_type == "table" && seat_id.is_some())
        || (assignment_type == "seat" && table_id.is_some())
    {
        return Err(AppError::BadRequest(
            "A task cannot be assigned to both a table and a seat".into(),
        ));
    }
    Ok(())
}

pub async fn list_tasks(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Task>>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    let tasks=if user.role=="ADMIN"{
        sqlx::query_as::<_,Task>("SELECT * FROM tasks ORDER BY created_at DESC").fetch_all(&state.db).await
    }else{
        sqlx::query_as::<_,Task>(
            "SELECT DISTINCT k.* FROM tasks k
             LEFT JOIN tables t ON t.id=k.assigned_table_id
             LEFT JOIN seats s ON s.id=k.assigned_seat_id
             WHERE (k.assignment_type='seat' AND k.assigned_seat_id=?)
                OR (k.assignment_type='table' AND t.id=(SELECT t2.id FROM seats us JOIN tables t2 ON t2.id=us.table_id WHERE us.id=?))
             ORDER BY k.created_at DESC"
        ).bind(&user.assigned_seat_id).bind(&user.assigned_seat_id).fetch_all(&state.db).await
    }.map_err(|_|AppError::Internal)?;
    Ok(Json(tasks))
}

pub async fn create_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<TaskInput>,
) -> Result<(StatusCode, Json<Task>), AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.title.trim().is_empty() {
        return Err(AppError::BadRequest("Task title is required".into()));
    }
    let status = input.status.as_deref().unwrap_or("todo");
    validate_status(status)?;
    validate_task_assignment(
        &state.db,
        &input.room_id,
        &input.assignment_type,
        input.assigned_table_id.as_deref(),
        input.assigned_seat_id.as_deref(),
    )
    .await?;
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO tasks(id,room_id,title,description,status,assignment_type,assigned_table_id,assigned_seat_id,created_by) VALUES(?,?,?,?,?,?,?,?,?)")
        .bind(&id).bind(&input.room_id).bind(input.title.trim()).bind(input.description).bind(status).bind(&input.assignment_type)
        .bind(input.assigned_table_id).bind(input.assigned_seat_id).bind(&user.id).execute(&state.db).await.map_err(|_|AppError::Internal)?;
    let task = sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    Ok((StatusCode::CREATED, Json(task)))
}

pub async fn get_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Task>, AppError> {
    current_user(&state.db, &headers).await?;
    sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE id=?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .map(Json)
        .ok_or(AppError::NotFound)
}

async fn can_update_task(db: &sqlx::SqlitePool, user: &User, task: &Task) -> bool {
    if user.role == "ADMIN" {
        return true;
    }
    if task.assignment_type == "seat" {
        return task.assigned_seat_id.as_deref() == user.assigned_seat_id.as_deref();
    }
    if task.assignment_type == "table"
        && let (Some(seat), Some(table)) = (
            user.assigned_seat_id.as_deref(),
            task.assigned_table_id.as_deref(),
        )
    {
        return sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM seats s JOIN tables t ON t.id=s.table_id WHERE s.id=? AND t.id=?",
        )
        .bind(seat)
        .bind(table)
        .fetch_one(db)
        .await
        .unwrap_or(0)
            > 0;
    }
    false
}

pub async fn update_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<TaskInput>,
) -> Result<Json<Task>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    let task = sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE id=?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .ok_or(AppError::NotFound)?;
    if !can_update_task(&state.db, &user, &task).await {
        return Err(AppError::Forbidden);
    }
    if input.title.trim().is_empty() {
        return Err(AppError::BadRequest("Task title is required".into()));
    }
    let status = input.status.as_deref().unwrap_or(&task.status);
    validate_status(status)?;
    validate_task_assignment(
        &state.db,
        &input.room_id,
        &input.assignment_type,
        input.assigned_table_id.as_deref(),
        input.assigned_seat_id.as_deref(),
    )
    .await?;
    sqlx::query("UPDATE tasks SET room_id=?,title=?,description=?,status=?,assignment_type=?,assigned_table_id=?,assigned_seat_id=?,updated_at=CURRENT_TIMESTAMP WHERE id=?")
        .bind(&input.room_id).bind(input.title.trim()).bind(input.description).bind(status).bind(&input.assignment_type).bind(input.assigned_table_id).bind(input.assigned_seat_id).bind(&id).execute(&state.db).await.map_err(|_|AppError::Internal)?;
    sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)
        .map(Json)
}

pub async fn update_task_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<StatusInput>,
) -> Result<Json<Task>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    let task = sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE id=?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .ok_or(AppError::NotFound)?;
    if !can_update_task(&state.db, &user, &task).await {
        return Err(AppError::Forbidden);
    }
    validate_status(&input.status)?;
    sqlx::query("UPDATE tasks SET status=?,updated_at=CURRENT_TIMESTAMP WHERE id=?")
        .bind(&input.status)
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)
        .map(Json)
}

pub async fn delete_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    let r = sqlx::query("DELETE FROM tasks WHERE id=?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    if r.rows_affected() == 0 {
        Err(AppError::NotFound)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

pub async fn list_subtasks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
) -> Result<Json<Vec<Subtask>>, AppError> {
    current_user(&state.db, &headers).await?;
    let rows =
        sqlx::query_as::<_, Subtask>("SELECT * FROM subtasks WHERE task_id=? ORDER BY created_at")
            .bind(task_id)
            .fetch_all(&state.db)
            .await
            .map_err(|_| AppError::Internal)?;
    Ok(Json(rows))
}

pub async fn create_subtask(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    Json(input): Json<SubtaskInput>,
) -> Result<(StatusCode, Json<Subtask>), AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.title.trim().is_empty() {
        return Err(AppError::BadRequest("Subtask title is required".into()));
    }
    let status = input.status.as_deref().unwrap_or("todo");
    if !matches!(status, "todo" | "done") {
        return Err(AppError::BadRequest("Invalid subtask status".into()));
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO subtasks(id,task_id,title,description,status) VALUES(?,?,?,?,?)")
        .bind(&id)
        .bind(&task_id)
        .bind(input.title.trim())
        .bind(input.description)
        .bind(status)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let subtask = sqlx::query_as::<_, Subtask>("SELECT * FROM subtasks WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    Ok((StatusCode::CREATED, Json(subtask)))
}

pub async fn update_subtask(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<SubtaskInput>,
) -> Result<Json<Subtask>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    if input.title.trim().is_empty() {
        return Err(AppError::BadRequest("Subtask title is required".into()));
    }
    let status = input.status.as_deref().unwrap_or("todo");
    if !matches!(status, "todo" | "done") {
        return Err(AppError::BadRequest("Invalid subtask status".into()));
    }
    sqlx::query("UPDATE subtasks SET title=?,description=?,status=?,updated_at=CURRENT_TIMESTAMP WHERE id=?").bind(input.title.trim()).bind(input.description).bind(status).bind(&id).execute(&state.db).await.map_err(|_|AppError::Internal)?;
    sqlx::query_as::<_, Subtask>("SELECT * FROM subtasks WHERE id=?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .map(Json)
        .ok_or(AppError::NotFound)
}

pub async fn update_subtask_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<StatusInput>,
) -> Result<Json<Subtask>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    if !matches!(input.status.as_str(), "todo" | "done") {
        return Err(AppError::BadRequest("Invalid subtask status".into()));
    }
    let subtask = sqlx::query_as::<_, Subtask>("SELECT * FROM subtasks WHERE id=?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .ok_or(AppError::NotFound)?;
    let task = sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE id=?")
        .bind(&subtask.task_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .ok_or(AppError::NotFound)?;
    if !can_update_task(&state.db, &user, &task).await {
        return Err(AppError::Forbidden);
    }
    let mut tx = state.db.begin().await.map_err(|_| AppError::Internal)?;
    sqlx::query("UPDATE subtasks SET status=?,updated_at=CURRENT_TIMESTAMP WHERE id=?")
        .bind(&input.status)
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(|_| AppError::Internal)?;
    let counts:(i64,i64)=sqlx::query_as("SELECT COUNT(*),SUM(CASE WHEN status='done' THEN 1 ELSE 0 END) FROM subtasks WHERE task_id=?").bind(&task.id).fetch_one(&mut *tx).await.map_err(|_|AppError::Internal)?;
    let parent_status = if counts.1 == counts.0 {
        "done"
    } else {
        "in_progress"
    };
    sqlx::query("UPDATE tasks SET status=?,updated_at=CURRENT_TIMESTAMP WHERE id=?")
        .bind(parent_status)
        .bind(&task.id)
        .execute(&mut *tx)
        .await
        .map_err(|_| AppError::Internal)?;
    tx.commit().await.map_err(|_| AppError::Internal)?;
    sqlx::query_as::<_, Subtask>("SELECT * FROM subtasks WHERE id=?")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)
        .map(Json)
}

pub async fn delete_subtask(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    let r = sqlx::query("DELETE FROM subtasks WHERE id=?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    if r.rows_affected() == 0 {
        Err(AppError::NotFound)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

#[derive(Serialize)]
pub struct FloorSeat {
    id: String,
    name: String,
    task_count: i64,
    tasks: Vec<Task>,
}
#[derive(Serialize)]
pub struct FloorTable {
    id: String,
    name: String,
    seats: Vec<FloorSeat>,
    tasks: Vec<Task>,
}
#[derive(Serialize)]
pub struct FloorPlan {
    room: Room,
    tables: Vec<FloorTable>,
}

pub async fn floor_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Result<Json<FloorPlan>, AppError> {
    current_user(&state.db, &headers).await?;
    let room = sqlx::query_as::<_, Room>("SELECT * FROM rooms WHERE id=?")
        .bind(&room_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
        .ok_or(AppError::NotFound)?;
    let tables = sqlx::query_as::<_, Table>(
        "SELECT id,room_id,name FROM tables WHERE room_id=? ORDER BY name",
    )
    .bind(&room_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| AppError::Internal)?;
    let mut out = Vec::new();
    for table in tables {
        let table_tasks =
            sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE assigned_table_id=?")
                .bind(&table.id)
                .fetch_all(&state.db)
                .await
                .map_err(|_| AppError::Internal)?;
        let seats = sqlx::query_as::<_, Seat>(
            "SELECT id,table_id,name FROM seats WHERE table_id=? ORDER BY name",
        )
        .bind(&table.id)
        .fetch_all(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
        let mut floor_seats = Vec::new();
        for seat in seats {
            let tasks = sqlx::query_as::<_, Task>("SELECT * FROM tasks WHERE assigned_seat_id=?")
                .bind(&seat.id)
                .fetch_all(&state.db)
                .await
                .map_err(|_| AppError::Internal)?;
            let task_count = tasks.len() as i64;
            floor_seats.push(FloorSeat {
                id: seat.id,
                name: seat.name,
                task_count,
                tasks,
            });
        }
        out.push(FloorTable {
            id: table.id,
            name: table.name,
            seats: floor_seats,
            tasks: table_tasks,
        });
    }
    Ok(Json(FloorPlan { room, tables: out }))
}

#[derive(Serialize)]
pub struct AdminDashboard {
    total_rooms: i64,
    total_tables: i64,
    total_seats: i64,
    total_users: i64,
    total_tasks: i64,
    todo_tasks: i64,
    in_progress_tasks: i64,
    completed_tasks: i64,
}

pub async fn admin_dashboard(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AdminDashboard>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    require_admin(&user)?;
    let total_rooms = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM rooms")
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let total_tables = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tables")
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let total_seats = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM seats")
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let total_users = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let total_tasks = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks")
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let todo_tasks = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE status='todo'")
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Internal)?;
    let in_progress_tasks =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE status='in_progress'")
            .fetch_one(&state.db)
            .await
            .map_err(|_| AppError::Internal)?;
    let completed_tasks =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tasks WHERE status='done'")
            .fetch_one(&state.db)
            .await
            .map_err(|_| AppError::Internal)?;
    Ok(Json(AdminDashboard {
        total_rooms,
        total_tables,
        total_seats,
        total_users,
        total_tasks,
        todo_tasks,
        in_progress_tasks,
        completed_tasks,
    }))
}

#[derive(Serialize)]
pub struct UserDashboard {
    assigned_room: Option<Room>,
    assigned_table: Option<Table>,
    assigned_seat: Option<Seat>,
    individual_tasks: Vec<Task>,
    group_tasks: Vec<Task>,
    pending_tasks: i64,
    completed_tasks: i64,
    progress: i64,
}

pub async fn user_dashboard(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UserDashboard>, AppError> {
    let user = current_user(&state.db, &headers).await?;
    let seat = user.assigned_seat_id.as_deref();
    let seat_row = if let Some(id) = seat {
        sqlx::query_as::<_, Seat>("SELECT id,table_id,name FROM seats WHERE id=?")
            .bind(id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| AppError::Internal)?
    } else {
        None
    };
    let table_row = if let Some(ref seat) = seat_row {
        sqlx::query_as::<_, Table>("SELECT id,room_id,name FROM tables WHERE id=?")
            .bind(&seat.table_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| AppError::Internal)?
    } else {
        None
    };
    let room_row = if let Some(ref table) = table_row {
        sqlx::query_as::<_, Room>("SELECT * FROM rooms WHERE id=?")
            .bind(&table.room_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| AppError::Internal)?
    } else {
        None
    };
    let individual = if let Some(id) = seat {
        sqlx::query_as::<_, Task>(
            "SELECT * FROM tasks WHERE assignment_type='seat' AND assigned_seat_id=?",
        )
        .bind(id)
        .fetch_all(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
    } else {
        Vec::new()
    };
    let group = if let Some(ref table) = table_row {
        sqlx::query_as::<_, Task>(
            "SELECT * FROM tasks WHERE assignment_type='table' AND assigned_table_id=?",
        )
        .bind(&table.id)
        .fetch_all(&state.db)
        .await
        .map_err(|_| AppError::Internal)?
    } else {
        Vec::new()
    };
    let pending = (individual.iter().filter(|t| t.status != "done").count()
        + group.iter().filter(|t| t.status != "done").count()) as i64;
    let completed = (individual.iter().filter(|t| t.status == "done").count()
        + group.iter().filter(|t| t.status == "done").count()) as i64;
    let total = pending + completed;
    let progress = if total == 0 {
        0
    } else {
        completed * 100 / total
    };
    Ok(Json(UserDashboard {
        assigned_room: room_row,
        assigned_table: table_row,
        assigned_seat: seat_row,
        individual_tasks: individual,
        group_tasks: group,
        pending_tasks: pending,
        completed_tasks: completed,
        progress,
    }))
}

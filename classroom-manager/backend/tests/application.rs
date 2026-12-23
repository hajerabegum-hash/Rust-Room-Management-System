use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use classroom_backend::{routes::api_routes, state::AppState};
use sqlx::sqlite::SqlitePoolOptions;
use tower::ServiceExt;

async fn setup() -> (Router, sqlx::SqlitePool) {
    let db = SqlitePoolOptions::new()
        .max_connections(5)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    sqlx::query("PRAGMA foreign_keys=ON")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO users(id,name,email,password_hash,role) VALUES('admin','Admin','admin@test','hash','ADMIN')").execute(&db).await.unwrap();
    sqlx::query("INSERT INTO users(id,name,email,password_hash,role) VALUES('student','Student','student@test','hash','USER')").execute(&db).await.unwrap();
    sqlx::query("INSERT INTO sessions(id,user_id) VALUES('admin-session','admin')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO sessions(id,user_id) VALUES('student-session','student')")
        .execute(&db)
        .await
        .unwrap();
    let state = AppState::for_test(db.clone()).await;
    (Router::new().merge(api_routes()).with_state(state), db)
}

fn request(method: &str, uri: &str, session: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("cookie", format!("session_id={session}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[tokio::test]
async fn admin_can_create_rooms() {
    let (app, _) = setup().await;
    let response = app
        .oneshot(request(
            "POST",
            "/api/rooms",
            "admin-session",
            r#"{"name":"Science Room","description":"Test"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn regular_user_cannot_create_rooms() {
    let (app, _) = setup().await;
    let response = app
        .oneshot(request(
            "POST",
            "/api/rooms",
            "student-session",
            r#"{"name":"Denied Room","description":"No"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn admin_can_assign_group_tasks() {
    let (app, db) = setup().await;
    sqlx::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table A')")
        .execute(&db)
        .await
        .unwrap();
    let response=app.oneshot(request("POST","/api/tasks","admin-session",r#"{"room_id":"room","title":"Group Task","description":"Test","status":"todo","assignment_type":"table","assigned_table_id":"table","assigned_seat_id":null}"#)).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn unauthorized_user_cannot_update_individual_tasks() {
    let (app, db) = setup().await;
    sqlx::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table A')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO seats(id,table_id,name) VALUES('seat-a','table','A1')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO seats(id,table_id,name) VALUES('seat-b','table','A2')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET assigned_seat_id='seat-b' WHERE id='student'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tasks(id,room_id,title,status,assignment_type,assigned_seat_id,created_by) VALUES('task','room','Private','todo','seat','seat-a','admin')").execute(&db).await.unwrap();
    let response = app
        .oneshot(request(
            "PATCH",
            "/api/tasks/task/status",
            "student-session",
            r#"{"status":"done"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn completing_all_subtasks_completes_parent() {
    let (app, db) = setup().await;
    sqlx::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO seats(id,table_id,name) VALUES('seat','table','A1')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tasks(id,room_id,title,status,assignment_type,assigned_seat_id,created_by) VALUES('task','room','Exercise','in_progress','seat','seat','admin')").execute(&db).await.unwrap();
    sqlx::query("INSERT INTO subtasks(id,task_id,title,status) VALUES('one','task','One','todo')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO subtasks(id,task_id,title,status) VALUES('two','task','Two','todo')")
        .execute(&db)
        .await
        .unwrap();
    let response = app
        .clone()
        .oneshot(request(
            "PATCH",
            "/api/subtasks/one/status",
            "admin-session",
            r#"{"status":"done"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = app
        .oneshot(request(
            "PATCH",
            "/api/subtasks/two/status",
            "admin-session",
            r#"{"status":"done"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let status: String = sqlx::query_scalar("SELECT status FROM tasks WHERE id='task'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "done");
}

#[tokio::test]
async fn kanban_and_floor_plan_remain_consistent() {
    let (app, db) = setup().await;
    sqlx::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO seats(id,table_id,name) VALUES('seat','table','A1')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tasks(id,room_id,title,status,assignment_type,assigned_seat_id,created_by) VALUES('task','room','Exercise','todo','seat','seat','admin')").execute(&db).await.unwrap();
    let app2 = app.clone();
    let response = app2
        .oneshot(request(
            "PATCH",
            "/api/tasks/task/status",
            "admin-session",
            r#"{"status":"done"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let floor = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rooms/room/floor-plan")
                .header("cookie", "session_id=admin-session")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(floor.status(), StatusCode::OK);
    let status: String = sqlx::query_scalar("SELECT status FROM tasks WHERE id='task'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "done");
}

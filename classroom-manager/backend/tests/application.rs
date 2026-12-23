use crate::{
    db::{Db, run_migrations},
    routes::api_routes,
    state::AppState,
};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, SaltString},
};
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use rand::rngs::OsRng;
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup() -> (Router, Db, TempDir) {
    let directory = tempfile::tempdir().unwrap();
    let database_path = directory.path().join("application.db");
    let db = Db::local(database_path.to_str().unwrap()).await.unwrap();
    run_migrations(&db).await.unwrap();
    crate::db::query("INSERT INTO users(id,name,email,password_hash,role) VALUES('admin','Admin','admin@test','hash','ADMIN')").execute(&db).await.unwrap();
    crate::db::query("INSERT INTO users(id,name,email,password_hash,role) VALUES('student','Student','student@test','hash','USER')").execute(&db).await.unwrap();
    crate::db::query("INSERT INTO sessions(id,user_id) VALUES('admin-session','admin')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO sessions(id,user_id) VALUES('student-session','student')")
        .execute(&db)
        .await
        .unwrap();
    let state = AppState::for_test(db.clone()).await;
    (
        Router::new().merge(api_routes()).with_state(state),
        db,
        directory,
    )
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
    let (app, _, _directory) = setup().await;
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
    let (app, _, _directory) = setup().await;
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
    let (app, db, _directory) = setup().await;
    crate::db::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table A')")
        .execute(&db)
        .await
        .unwrap();
    let response=app.oneshot(request("POST","/api/tasks","admin-session",r#"{"room_id":"room","title":"Group Task","description":"Test","status":"todo","assignment_type":"table","assigned_table_id":"table","assigned_seat_id":null}"#)).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn unauthorized_user_cannot_update_individual_tasks() {
    let (app, db, _directory) = setup().await;
    crate::db::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table A')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO seats(id,table_id,name) VALUES('seat-a','table','A1')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO seats(id,table_id,name) VALUES('seat-b','table','A2')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("UPDATE users SET assigned_seat_id='seat-b' WHERE id='student'")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO tasks(id,room_id,title,status,assignment_type,assigned_seat_id,created_by) VALUES('task','room','Private','todo','seat','seat-a','admin')").execute(&db).await.unwrap();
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
    let (app, db, _directory) = setup().await;
    crate::db::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO seats(id,table_id,name) VALUES('seat','table','A1')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO tasks(id,room_id,title,status,assignment_type,assigned_seat_id,created_by) VALUES('task','room','Exercise','in_progress','seat','seat','admin')").execute(&db).await.unwrap();
    crate::db::query(
        "INSERT INTO subtasks(id,task_id,title,status) VALUES('one','task','One','todo')",
    )
    .execute(&db)
    .await
    .unwrap();
    crate::db::query(
        "INSERT INTO subtasks(id,task_id,title,status) VALUES('two','task','Two','todo')",
    )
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
    let status: String = crate::db::query_scalar("SELECT status FROM tasks WHERE id='task'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "done");
}

#[tokio::test]
async fn kanban_and_floor_plan_remain_consistent() {
    let (app, db, _directory) = setup().await;
    crate::db::query("INSERT INTO rooms(id,name) VALUES('room','Room')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO tables(id,room_id,name) VALUES('table','room','Table')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO seats(id,table_id,name) VALUES('seat','table','A1')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::query("INSERT INTO tasks(id,room_id,title,status,assignment_type,assigned_seat_id,created_by) VALUES('task','room','Exercise','todo','seat','seat','admin')").execute(&db).await.unwrap();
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
    let status: String = crate::db::query_scalar("SELECT status FROM tasks WHERE id='task'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(status, "done");
}

#[tokio::test]
async fn migrations_are_idempotent_and_data_survives_reconnection() {
    let (app, db, directory) = setup().await;
    crate::db::query("INSERT INTO rooms(id,name) VALUES('persistent-room','Persistent')")
        .execute(&db)
        .await
        .unwrap();
    crate::db::run_migrations(&db).await.unwrap();
    let migration_count: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM _app_migrations")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(migration_count, 1);

    let database_path = directory.path().join("application.db");
    drop(app);
    drop(db);

    let reopened = Db::local(database_path.to_str().unwrap()).await.unwrap();
    crate::db::run_migrations(&reopened).await.unwrap();
    let name: String = crate::db::query_scalar("SELECT name FROM rooms WHERE id='persistent-room'")
        .fetch_one(&reopened)
        .await
        .unwrap();
    assert_eq!(name, "Persistent");
}

#[tokio::test]
async fn foreign_key_constraints_are_enabled_for_database_connections() {
    let (_app, db, _directory) = setup().await;
    let result = crate::db::query(
        "INSERT INTO tables(id,room_id,name) VALUES('orphan-table','missing-room','Table')",
    )
    .execute(&db)
    .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn simultaneous_requests_can_write_to_the_shared_database() {
    let (app, db, _directory) = setup().await;
    let create_first = app.clone().oneshot(request(
        "POST",
        "/api/rooms",
        "admin-session",
        r#"{"name":"First","description":null}"#,
    ));
    let create_second = app.oneshot(request(
        "POST",
        "/api/rooms",
        "admin-session",
        r#"{"name":"Second","description":null}"#,
    ));
    let (first, second) = tokio::join!(create_first, create_second);
    assert_eq!(first.unwrap().status(), StatusCode::CREATED);
    assert_eq!(second.unwrap().status(), StatusCode::CREATED);

    let count: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM rooms")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[tokio::test]
async fn admin_and_regular_user_login_create_persistent_sessions() {
    let (app, db, _directory) = setup().await;
    let password_hash = Argon2::default()
        .hash_password(b"TestPassword123!", &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string();
    for user_id in ["admin", "student"] {
        crate::db::query("UPDATE users SET password_hash=? WHERE id=?")
            .bind(&password_hash)
            .bind(user_id)
            .execute(&db)
            .await
            .unwrap();
    }

    for email in ["admin@test", "student@test"] {
        let response = app
            .clone()
            .oneshot(request(
                "POST",
                "/api/auth/login",
                "",
                &format!(r#"{{"email":"{email}","password":"TestPassword123!"}}"#),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().contains_key("set-cookie"));
    }

    let session_count: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM sessions")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(session_count, 4);
}

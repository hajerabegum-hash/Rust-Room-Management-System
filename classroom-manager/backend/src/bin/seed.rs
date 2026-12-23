use argon2::{
    Argon2,
    password_hash::{PasswordHasher, SaltString},
};
use classroom_backend::state::AppState;
use rand::rngs::OsRng;
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    dotenvy::dotenv().ok();
    if classroom_backend::config::app_env()? != "development" {
        return Err("Demo seed data is restricted to development; use existing admin accounts or create a production admin explicitly.".into());
    }
    let db = AppState::from_env().await?.db;
    let argon = Argon2::default();
    let admin_hash = argon
        .hash_password(b"Admin123!", &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string();
    let user_hash = argon
        .hash_password(b"Student123!", &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string();

    let admin_id = Uuid::new_v4().to_string();
    classroom_backend::db::query(
        "INSERT OR IGNORE INTO users(id,name,email,password_hash,role) VALUES(?,?,?,?,?)",
    )
    .bind(admin_id)
    .bind("Admin")
    .bind("admin@classroom.test")
    .bind(admin_hash)
    .bind("ADMIN")
    .execute(&db)
    .await
    .unwrap();
    let room_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT OR IGNORE INTO rooms(id,name,description) VALUES(?,?,?)")
        .bind(room_id)
        .bind("Computer Science Classroom")
        .bind("A collaborative computer science classroom")
        .execute(&db)
        .await
        .unwrap();
    let room_id: String = classroom_backend::db::query_scalar("SELECT id FROM rooms WHERE name=?")
        .bind("Computer Science Classroom")
        .fetch_one(&db)
        .await
        .unwrap();
    let table_a_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT OR IGNORE INTO tables(id,room_id,name) VALUES(?,?,?)")
        .bind(table_a_id)
        .bind(&room_id)
        .bind("Table A")
        .execute(&db)
        .await
        .unwrap();
    let table_b_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT OR IGNORE INTO tables(id,room_id,name) VALUES(?,?,?)")
        .bind(table_b_id)
        .bind(&room_id)
        .bind("Table B")
        .execute(&db)
        .await
        .unwrap();
    let table_a_id: String =
        classroom_backend::db::query_scalar("SELECT id FROM tables WHERE room_id=? AND name=?")
            .bind(&room_id)
            .bind("Table A")
            .fetch_one(&db)
            .await
            .unwrap();
    let table_b_id: String =
        classroom_backend::db::query_scalar("SELECT id FROM tables WHERE room_id=? AND name=?")
            .bind(&room_id)
            .bind("Table B")
            .fetch_one(&db)
            .await
            .unwrap();
    let a1_id = Uuid::new_v4().to_string();
    let a2_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT OR IGNORE INTO seats(id,table_id,name) VALUES(?,?,?)")
        .bind(&a1_id)
        .bind(&table_a_id)
        .bind("A1")
        .execute(&db)
        .await
        .unwrap();
    classroom_backend::db::query("INSERT OR IGNORE INTO seats(id,table_id,name) VALUES(?,?,?)")
        .bind(&a2_id)
        .bind(&table_a_id)
        .bind("A2")
        .execute(&db)
        .await
        .unwrap();
    let b1_id = Uuid::new_v4().to_string();
    let b2_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT OR IGNORE INTO seats(id,table_id,name) VALUES(?,?,?)")
        .bind(&b1_id)
        .bind(&table_b_id)
        .bind("B1")
        .execute(&db)
        .await
        .unwrap();
    classroom_backend::db::query("INSERT OR IGNORE INTO seats(id,table_id,name) VALUES(?,?,?)")
        .bind(&b2_id)
        .bind(&table_b_id)
        .bind("B2")
        .execute(&db)
        .await
        .unwrap();
    let a1_id: String =
        classroom_backend::db::query_scalar("SELECT id FROM seats WHERE table_id=? AND name=?")
            .bind(&table_a_id)
            .bind("A1")
            .fetch_one(&db)
            .await
            .unwrap();
    let student_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT OR IGNORE INTO users(id,name,email,password_hash,role,assigned_seat_id) VALUES(?,?,?,?,?,?)")
        .bind(student_id).bind("Student").bind("student@classroom.test").bind(user_hash).bind("USER").bind(&a1_id).execute(&db).await.unwrap();
    classroom_backend::db::query("UPDATE users SET assigned_seat_id=? WHERE email=?")
        .bind(&a1_id)
        .bind("student@classroom.test")
        .execute(&db)
        .await
        .unwrap();
    let admin_id: String =
        classroom_backend::db::query_scalar("SELECT id FROM users WHERE email=?")
            .bind("admin@classroom.test")
            .fetch_one(&db)
            .await
            .unwrap();
    let group_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT INTO tasks(id,room_id,title,description,status,assignment_type,assigned_table_id,created_by)
                 SELECT ?,?,?,?,?,?,?,? WHERE NOT EXISTS (SELECT 1 FROM tasks WHERE title=?)")
        .bind(group_id).bind(&room_id).bind("Database Design Assignment").bind("Design a normalized classroom database").bind("todo").bind("table").bind(&table_a_id).bind(&admin_id).bind("Database Design Assignment").execute(&db).await.unwrap();
    let individual_id = Uuid::new_v4().to_string();
    classroom_backend::db::query("INSERT INTO tasks(id,room_id,title,description,status,assignment_type,assigned_seat_id,created_by)
                 SELECT ?,?,?,?,?,?,?,? WHERE NOT EXISTS (SELECT 1 FROM tasks WHERE title=?)")
        .bind(individual_id).bind(&room_id).bind("Complete Rust Exercise").bind("Complete ownership and borrowing exercises").bind("in_progress").bind("seat").bind(&a1_id).bind(&admin_id).bind("Complete Rust Exercise").execute(&db).await.unwrap();
    let individual_id: String =
        classroom_backend::db::query_scalar("SELECT id FROM tasks WHERE title=?")
            .bind("Complete Rust Exercise")
            .fetch_one(&db)
            .await
            .unwrap();
    classroom_backend::db::query(
        "INSERT OR IGNORE INTO subtasks(id,task_id,title,description,status) VALUES(?,?,?,?,?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&individual_id)
    .bind("Review ownership")
    .bind("Understand move semantics")
    .bind("todo")
    .execute(&db)
    .await
    .unwrap();
    classroom_backend::db::query(
        "INSERT OR IGNORE INTO subtasks(id,task_id,title,description,status) VALUES(?,?,?,?,?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&individual_id)
    .bind("Solve borrowing exercise")
    .bind("Use references and lifetimes")
    .bind("todo")
    .execute(&db)
    .await
    .unwrap();
    println!("Seed complete.");
    Ok(())
}

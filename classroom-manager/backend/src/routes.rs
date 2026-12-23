use crate::{handlers, state::AppState};
use axum::{
    Router,
    routing::{get, patch, post, put},
};

pub fn api_routes() -> Router<AppState> {
    Router::new()
        .route("/health", get(handlers::health))
        .route("/api/auth/login", post(handlers::login))
        .route("/api/auth/logout", post(handlers::logout))
        .route("/api/auth/me", get(handlers::me))
        .route(
            "/api/rooms",
            get(handlers::list_rooms).post(handlers::create_room),
        )
        .route(
            "/api/rooms/{id}",
            get(handlers::get_room)
                .put(handlers::update_room)
                .delete(handlers::delete_room),
        )
        .route(
            "/api/rooms/{id}/tables",
            get(handlers::list_tables).post(handlers::create_table),
        )
        .route(
            "/api/tables/{id}",
            put(handlers::update_table).delete(handlers::delete_table),
        )
        .route(
            "/api/tables/{id}/seats",
            get(handlers::list_seats).post(handlers::create_seat),
        )
        .route(
            "/api/seats/{id}",
            put(handlers::update_seat).delete(handlers::delete_seat),
        )
        .route(
            "/api/tasks",
            get(handlers::list_tasks).post(handlers::create_task),
        )
        .route(
            "/api/tasks/{id}",
            get(handlers::get_task)
                .put(handlers::update_task)
                .delete(handlers::delete_task),
        )
        .route(
            "/api/tasks/{id}/status",
            patch(handlers::update_task_status),
        )
        .route(
            "/api/tasks/{id}/subtasks",
            get(handlers::list_subtasks).post(handlers::create_subtask),
        )
        .route(
            "/api/subtasks/{id}",
            put(handlers::update_subtask).delete(handlers::delete_subtask),
        )
        .route(
            "/api/subtasks/{id}/status",
            patch(handlers::update_subtask_status),
        )
        .route("/api/rooms/{id}/floor-plan", get(handlers::floor_plan))
        .route("/api/dashboard/admin", get(handlers::admin_dashboard))
        .route("/api/dashboard/user", get(handlers::user_dashboard))
}

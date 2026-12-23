# classroom-manager

A full-stack classroom, room, table, seat, task, subtask, Kanban, and floor-plan management system.

## Features
- Argon2 login and HTTP-only SQLite-backed sessions
- Admin and regular-user role permissions
- Room, table, seat, task, and subtask CRUD
- Table and seat assignment validation
- Transactional subtask completion rules
- Shared SQLite-backed Kanban and floor-plan views
- Responsive SaaS dashboard UI

## Stack
- Rust, Axum, Tokio, SQLx, SQLite, Serde, Argon2
- React, TypeScript, Vite, Tailwind CSS, React Router, Axios, Lucide

## Architecture
```mermaid
flowchart LR
  Browser -->|HTTPS/Cookies| Vite["React SPA"]
  Vite -->|REST/JSON| Axum["Axum Rust API"]
  Axum --> SQLite[(SQLite)]
  Axum --> Sessions[Session table]
```

## Database
The SQLx migration creates `users`, `rooms`, `tables`, `seats`, `tasks`, `subtasks`, and `sessions`. Foreign keys cascade room, table, seat, and subtask deletes. Tasks require exactly one table or seat assignment.

## Authentication
Development-only demo credentials:
- Admin: `admin@classroom.test` / `Admin123!`
- Student: `student@classroom.test` / `Student123!`

The demo password values are not production secrets. Set `COOKIE_SECURE=true` behind HTTPS.

## Local setup
```powershell
cd classroom-manager/backend
cargo run --bin seed
cargo run

cd ../frontend
npm install
npm run dev
```

Backend default: `http://localhost:3000`. Frontend default: `http://localhost:5173`.

## Environment
Copy `.env.example` files and set:
- `DATABASE_URL`
- `SERVER_ADDR`
- `APP_ENV`
- `FRONTEND_ORIGINS`
- `COOKIE_SECURE`
- `VITE_API_BASE_URL`

Production SQLite should use `/var/data/classroom.db?mode=rwc` on a Render persistent disk.

## Render production configuration

The Render Blueprint in `render.yaml` mounts a 1 GB persistent disk at `/var/data`. The Render service process must be able to write to that mount. The backend creates missing parent directories, opens SQLite with create-if-missing enabled and foreign keys enabled, and runs migrations before listening. Migrations are incremental and do not reset existing tables or data.

Configure these values in the Render service environment (the Blueprint supplies all except the frontend origin):

```text
APP_ENV=production
DATABASE_URL=sqlite:///var/data/classroom.db?mode=rwc
FRONTEND_ORIGINS=https://your-frontend-domain.vercel.app
COOKIE_SECURE=true
```

Set `FRONTEND_ORIGINS` to the exact deployed frontend origin, without a trailing slash or `/api`. Multiple origins may be comma-separated. Render supplies `PORT` automatically; do not set it manually. The server binds to `0.0.0.0:$PORT`. `SERVER_ADDR` is only a local development fallback, and `AUTO_SEED` is not used by the backend. Do not configure production to use `sqlite::memory:` or the local `classroom.db` path.

For local development, set `DATABASE_URL=sqlite://classroom.db?mode=rwc`, `APP_ENV=development`, and `SERVER_ADDR=0.0.0.0:3000`. To verify database initialization and app behavior:

```powershell
cd classroom-manager\backend
cargo fmt --check
cargo check
cargo test
cargo build --release
```

## Seed
```powershell
cd backend
cargo run --bin seed
```
The seed is idempotent and does not overwrite existing production data. It creates the demo classroom and assignments only where missing.

## API
Authentication: `/api/auth/login`, `/api/auth/logout`, `/api/auth/me`

Rooms: `/api/rooms`

Tables: `/api/rooms/:id/tables`, `/api/tables/:id`

Seats: `/api/tables/:id/seats`, `/api/seats/:id`

Tasks: `/api/tasks`, `/api/tasks/:id`, `/api/tasks/:id/status`

Subtasks: `/api/tasks/:id/subtasks`, `/api/subtasks/:id`, `/api/subtasks/:id/status`

Floor plan and dashboards: `/api/rooms/:id/floor-plan`, `/api/dashboard/admin`, `/api/dashboard/user`

## Tests
```powershell
cd backend
cargo test
```
The integration suite covers admin authorization, regular-user restrictions, task assignment, unauthorized task updates, subtask parent status transactions, and Kanban/floor-plan consistency.

## CI/CD
GitHub Actions validates Rust formatting, Clippy, tests, backend build, frontend dependencies, and frontend build.

## Render
Deploy using `render.yaml`. Set the frontend origin in `FRONTEND_ORIGINS`, mount the persistent disk, and keep `DATABASE_URL` set to the `/var/data` SQLite path. `PORT` is read dynamically by the Rust server.

## Vercel
Set the frontend root to `frontend`, framework Vite, build `npm run build`, output `dist`, and `VITE_API_BASE_URL` to the Render API base URL ending in `/api`. `vercel.json` provides SPA routing.

## Known limitations
- Session records do not expire automatically and should be purged by a scheduled cleanup job in a production deployment.
- SQLite is suitable for a small deployment or one persistent backend instance.
- The seed executable is a development tool; deployment must not run it automatically.

## Rust concepts
This implementation uses structs and enums, ownership and borrowing, traits, modules, `Result`/`Option`, async/await, Tokio, Serde, SQLx, database transactions, Axum middleware-style extractors, REST APIs, Argon2 authentication, and integration testing.

## SDLC checklist
- [x] Requirements analyzed
- [x] Architecture and database designed
- [x] Rust backend implemented
- [x] React frontend implemented
- [x] API integration completed
- [x] Automated tests added
- [x] CI configuration added
- [x] Render and Vercel configuration added
- [x] Documentation written

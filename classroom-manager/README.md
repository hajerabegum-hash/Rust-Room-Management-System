# classroom-manager

A full-stack classroom, room, table, seat, task, subtask, Kanban, and floor-plan management system.

## Features
- Argon2 login and HTTP-only Turso-backed sessions
- Admin and regular-user role permissions
- Room, table, seat, task, and subtask CRUD
- Table and seat assignment validation
- Transactional subtask completion rules
- Shared Turso-backed Kanban and floor-plan views
- Responsive SaaS dashboard UI

## Stack
- Rust, Axum, Tokio, libSQL, Serde, Argon2
- React, TypeScript, Vite, Tailwind CSS, React Router, Axios, Lucide

## Architecture
```mermaid
flowchart LR
  Browser -->|HTTPS/Cookies| Vite["React SPA"]
  Vite -->|REST/JSON| Axum["Axum Rust API"]
  Axum --> Turso[(Turso libSQL)]
  Axum --> Sessions[Session table]
```

## Database
The libSQL migration creates `users`, `rooms`, `tables`, `seats`, `tasks`, `subtasks`, and `sessions`. A migration history table tracks applied versions; migrations run before the server listens and do not reset existing records. Foreign keys cascade room, table, seat, and subtask deletes. Tasks require exactly one table or seat assignment.

## Authentication
Development-only demo credentials:
- Admin: `admin@classroom.test` / `Admin123!`
- Student: `student@classroom.test` / `Student123!`

The demo password values are not production secrets. Set `COOKIE_SECURE=true` behind HTTPS.

## Local setup

The backend always uses the configured remote Turso database; it never falls back to a local SQLite database. Copy `backend/.env.example` to `backend/.env`, then set the Turso URL and token for development.

```powershell
cd classroom-manager/backend
cargo run --bin seed # Optional development-only demo data
cargo run

cd ../frontend
npm install
npm run dev
```

Backend default: `http://localhost:3000`. Frontend default: `http://localhost:5173`.

## Environment

Backend environment variables:

```text
APP_ENV=production
TURSO_DATABASE_URL=libsql://rust-classroom-hajera.aws-ap-south-1.turso.io
TURSO_AUTH_TOKEN=<set securely; never commit>
FRONTEND_ORIGINS=https://YOUR-VERCEL-DOMAIN.vercel.app
COOKIE_SECURE=true
AUTO_SEED=false
```

`TURSO_AUTH_TOKEN` is a secret. Do not put it in source control, logs, or chat. `FRONTEND_ORIGINS` must be the exact deployed frontend origin, without a trailing slash or `/api`; multiple origins may be comma-separated. Render provides `PORT` automatically (commonly `10000`); the server binds to `0.0.0.0:$PORT`. Do not set `DATABASE_URL` or a persistent disk for the backend. `SERVER_ADDR` is only a local development fallback. Startup never seeds demo data; the seed executable is restricted to `APP_ENV=development`.

For local development, use:

```text
APP_ENV=development
TURSO_DATABASE_URL=libsql://rust-classroom-hajera.aws-ap-south-1.turso.io
TURSO_AUTH_TOKEN=<your development token>
FRONTEND_ORIGINS=http://localhost:5173
COOKIE_SECURE=false
SERVER_ADDR=0.0.0.0:3000
PORT=3000
AUTO_SEED=false
```

The repository ignores `backend/.env`; keep the local token there. To verify the backend:

```powershell
cd classroom-manager\backend
cargo fmt --check
cargo check
cargo test
cargo build --release
```

### Turso setup

1. Sign in to the [Turso dashboard](https://app.turso.tech/) and select the existing `rust-classroom-hajera` libSQL database (do not create a TursoDB database).
2. Open the database's connection details and copy its `libsql://` URL. Confirm it matches `TURSO_DATABASE_URL` above.
3. Generate a database authentication token in the dashboard and copy it directly to the local `.env` or Render's secret environment-variable field. Never paste the token into chat or commit it.
4. On first backend startup, the application creates `_app_migrations`, applies the versioned schema migration once, and only then starts HTTP service. Repeated deploys do not recreate or clear tables.

### Import existing local data

The existing local `backend/classroom.db` in this workspace contains users, rooms, tables, seats, tasks, subtasks, and sessions. The database is ignored by Git and is not included in deployments. The importer keeps IDs, password hashes, relationships, and timestamps; it opens the source in read-only mode, is safe to rerun for identical rows, and stops instead of overwriting conflicting Turso records. Back up the database before importing. Run explicitly from the backend directory after setting `TURSO_DATABASE_URL` and `TURSO_AUTH_TOKEN`:

```powershell
cargo run --features sqlite-import --bin import_sqlite -- .\classroom.db
```

The importer applies the schema first, imports in foreign-key order, and reports per-table source and destination counts. It never runs during application startup or Render deploys.
The optional `sqlite-import` feature enables the local libSQL engine for that one-off importer; the normal Render backend build uses only the remote client and does not compile a local SQLite engine.
To run a read-only connectivity check against Turso intentionally, set `RUN_TURSO_INTEGRATION_TESTS=true` and run `cargo test turso_remote_connection_can_be_checked_opt_in`. Without that explicit flag, tests use isolated temporary databases and never contact or modify Turso.

## Seed
```powershell
cd backend
cargo run --bin seed
```
The seed is idempotent and restricted to `APP_ENV=development`; it creates demo users and classroom assignments only where missing. It cannot run against production.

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

## Deploy the backend from GitHub to Render (Web Service)

This project can be deployed as a regular Render Web Service; do not use **Blueprint** if you prefer manual setup. The backend connects directly to Turso, so it does not need a Render persistent disk.

1. Push the repository to GitHub.
2. In Render, choose **New > Web Service**, connect GitHub, and select this repository and branch.
3. Set **Root Directory** to `classroom-manager`.
4. Use these commands:
   - **Build Command:** `cd backend && cargo build --release`
   - **Start Command:** `cd backend && ./target/release/classroom_backend`
   - **Health Check Path:** `/health`
5. In **Environment**, add `APP_ENV=production`, `TURSO_DATABASE_URL=libsql://rust-classroom-hajera.aws-ap-south-1.turso.io`, `FRONTEND_ORIGINS=https://YOUR-VERCEL-DOMAIN.vercel.app`, `COOKIE_SECURE=true`, and `AUTO_SEED=false`. Add `TURSO_AUTH_TOKEN` as a secret environment variable. Do not configure `DATABASE_URL` or attach a disk. Render supplies `PORT` automatically; the application listens on `0.0.0.0:$PORT`.
6. Create the Web Service. In **Logs**, verify Turso connection and migrations succeed before the server reports its host and port. Check `https://YOUR-RENDER-SERVICE.onrender.com/health`.
7. For deploys through GitHub, configure **Auto-Deploy** in Render as desired. GitHub Actions checks the Rust format, builds and runs tests without needing production Turso secrets.

`render.yaml` is retained as an optional deployment configuration, but the steps above use the Render Web Service form and do not require a Blueprint.

## Vercel
Deploy the frontend separately from the same GitHub repository. Set the Vercel project root to `classroom-manager/frontend`, framework Vite, build command `npm run build`, and output directory `dist`. Set `VITE_API_BASE_URL` to the Render API URL ending in `/api`, for example `https://classroom-manager-api.onrender.com/api`. After Vercel deploys, update Render's `FRONTEND_ORIGINS` to the exact Vercel site origin and redeploy the API. `vercel.json` provides SPA routing.

## Known limitations
- Session records do not expire automatically and should be purged by a scheduled cleanup job in a production deployment.
- The seed executable is development-only; production administrator credentials should be preserved through the SQLite import or provisioned through a deliberate administrative process.

## Rust concepts
This implementation uses structs and enums, ownership and borrowing, traits, modules, `Result`/`Option`, async/await, Tokio, Serde, libSQL, database transactions, Axum middleware-style extractors, REST APIs, Argon2 authentication, and automated tests.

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

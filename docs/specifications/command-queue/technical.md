# Technical specification: command queue with REQUEST_LOCATION, query and ack

Functional specification: `functional.md` (this folder). Origin: issue #16. Use cases:
`docs/use-cases/command/`. Test cases:
`docs/changes/2026-11-28-1701-issue-16-server-cola-de-comandos-con-request-loca/testcases.md`.
Decision: ADR 0003 (device identified by the forwarded certificate fingerprint, trusted only on the
device listener).

Sensitive change (AGENTS.md rule 6, device identification) with a schema migration: the PR needs
human approval and a human merge.

## Prerequisite: #12 merged first

This change builds on what issue #12 delivers (PR #36), now merged into `main` and this branch: the `devices` table, `telemetry::DeviceState`, the identity check of
`POST /telemetry/{device}`, the `device add` / `device revoke` CLI, `busy_timeout(5 s)` in
`open_database`, the `device_router(pool, fingerprint_header)` signature and the shared test helpers
in `server/tests/common/mod.rs` (`Db`, `Cli::enrol`, `Cli::revoke`, `RunningServer`, `send`,
`request`, `FP_A`, `FP_B`, `FP_F`, `FP_A_UPPER`, `HEADER`, `now_ms`).

Before the tests stage, #12 must be merged into `main` and `main` merged into this branch (manual
follow-up 1). Every name below that comes from #12 is the one in PR #36; if review renames one, the
code stages use the merged name.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, device API | New `GET /commands/{device}` and `POST /commands/{device}/ack`, behind the shared fingerprint check. |
| Server HTTP, panel | New `POST /locations/{device}/refresh`. No fingerprint handling. |
| Server persistence (SQLite) | New `commands` table in a new migration. |
| Server static files (`server/static/`) | Not affected: no panel UI for refresh in this change (the button on the map is a later change). |
| Locator app (`apps/locator/`) | Not affected: the client that polls and acks is a later change; the formats here are its contract. |
| Agent (`agent/`) | Not affected: `REQUEST_LOCATION` is served by the locator. |

No new dependency: `serde`/`serde_json` for bodies, `axum::Json` for responses, `std::time` for the
clock.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-COMMAND-001 | FR-COMMAND-001, FR-COMMAND-002 | One shared identity check (`identity::authenticate`) serves `POST /telemetry/{device}`, `GET /commands/{device}` and `POST /commands/{device}/ack`. It runs before the body is read and before any command lookup. Every failure returns the one `unauthorized()` response: `401`, `text/plain; charset=utf-8`, body `unauthorized\n`. A `{device}` segment that does not decode gets the same `401`. |
| TS-COMMAND-002 | FR-COMMAND-003, FR-COMMAND-022 | Every state change runs in one `BEGIN IMMEDIATE` transaction that re-checks the fingerprint first (`identity::still_enrolled`); a failed re-check rolls back and returns `401`. A database error at any step returns `503`, body `database unavailable\n`, and the transaction rolls back on drop. |
| TS-COMMAND-003 | FR-COMMAND-004, FR-COMMAND-005, FR-COMMAND-006, FR-COMMAND-007, FR-COMMAND-008 | Refresh, in one `BEGIN IMMEDIATE` transaction: device exists (else `404`); an existing `REQUEST_LOCATION` command in `pending` is returned with `200`; otherwise one is inserted and returned with `201`. The write lock taken before the first read serialises concurrent refreshes. |
| TS-COMMAND-004 | FR-COMMAND-009 | The refresh handler has no body and no header extractor; the panel router never reads the fingerprint header. |
| TS-COMMAND-005 | FR-COMMAND-010, FR-COMMAND-011, FR-COMMAND-012, FR-COMMAND-013, FR-COMMAND-014 | Query, in one `BEGIN IMMEDIATE` transaction: `UPDATE commands SET status = 'sent' WHERE device_id = ? AND status = 'pending' RETURNING id, type, status, created_at`; rows sorted by `(created_at, id)` in Rust; commit, then respond `200` with `{"commands": [...]}`. The response is built only after the commit succeeds. |
| TS-COMMAND-006 | FR-COMMAND-015, FR-COMMAND-016, FR-COMMAND-017, FR-COMMAND-018 | Ack, in one `BEGIN IMMEDIATE` transaction: select the command by `id` **and** `device_id`; none → `404`; `sent` → update to the ack status, `200`; same final status → `200`, no write; `pending` or the other final status → `409`, no write. |
| TS-COMMAND-007 | FR-COMMAND-019 | The ack body is read (64 KiB limit) and parsed into `Ack { id: i64, status: AckStatus }` only after the identity check; a read error, a parse error or `id < 1` returns `400`, body `invalid ack\n`. |
| TS-COMMAND-008 | FR-COMMAND-004, FR-COMMAND-010, FR-COMMAND-015 | A command is serialised as exactly `{"id", "type", "status", "created_at"}`; `created_at` is server Unix ms taken once at the start of the refresh handler. |
| TS-COMMAND-009 | FR-COMMAND-020, FR-COMMAND-021 | `/locations/{device}/refresh` is added to `panel_router` only; `/commands/{device}` and `/commands/{device}/ack` to `device_router` only. The other listener answers `404` by construction. |
| TS-COMMAND-010 | FR-COMMAND-023 | `server/README.md` documents the three routes, the command object, the states and transitions, the ack body and every status code with its cause. |

## Persistence and migration

New file `server/migrations/20261129190000_commands.sql` (after every migration on `main`, the
latest being `20261129180000_fixes_by_device_ts.sql`):

```sql
-- Commands from the server to a device (issue #16).

CREATE TABLE commands (
    id         INTEGER PRIMARY KEY,
    device_id  TEXT NOT NULL REFERENCES devices (id),
    type       TEXT NOT NULL,          -- 'REQUEST_LOCATION' for now
    status     TEXT NOT NULL CHECK (status IN ('pending', 'sent', 'ok', 'error')),
    created_at INTEGER NOT NULL        -- Unix ms, server clock
) STRICT;

CREATE INDEX commands_by_device_status ON commands (device_id, status);
```

- `id` is the rowid. No route deletes commands, so an `id` is never reused and a new command always
  has a new `id` (FR-COMMAND-006).
- `type` has no `CHECK`: a later command type then needs no table rebuild. The server only writes
  `REQUEST_LOCATION`.
- No unique index on pending commands: "at most one pending" is enforced by the serialised refresh
  transaction (TS-COMMAND-003). TC-012 seeds three pending commands directly, which a partial unique
  index would forbid.
- Column names are part of the test contract: TC-012 seeds rows with
  `INSERT INTO commands (id, device_id, type, status, created_at)`.

Rollback: the migration is additive; no existing row is touched. Undoing it means
`DROP TABLE commands;` and deleting version `20261129190000` from `_sqlx_migrations`, by hand, with
the server stopped. An older binary refuses to start on a database that has this migration applied
(sqlx reports the applied migration as missing from its source), so a binary rollback needs the manual
database rollback first. Data at risk: only command rows (no location data, no fingerprints).

## Components

### `server/src/identity.rs` (new, refactor of #12 code)

Moves the identity pieces out of `telemetry.rs` so the three device routes share them byte for byte:

- `DeviceState { pool, fingerprint_header }` and its `FromRef<DeviceState> for SqlitePool`.
- `pub(crate) struct Identity { device: String, fingerprint: String }`.
- `pub(crate) async fn authenticate(state: &DeviceState, device: Result<Path<String>, PathRejection>,
  headers: &HeaderMap) -> Result<Identity, Rejection>`, where `Rejection { Unauthorized,
  DatabaseUnavailable }` is a small `IntoResponse` enum (clippy's `result_large_err` forbids a
  `Response` error): path rejection → `401`; header missing, repeated
  or not visible ASCII (`single_header`) → `401`; `SELECT 1 FROM devices WHERE id = ? AND fingerprint
  = ?` on the pool: no row → `401`, error → `503`.
- `pub(crate) async fn still_enrolled(conn: &mut SqliteConnection, identity: &Identity) ->
  Result<bool, sqlx::Error>`: the same `SELECT`, inside a caller's transaction.
- `pub(crate) fn unauthorized()`, `pub(crate) fn database_unavailable()`, `pub(crate) fn now_ms()`.

Comparison stays SQLite's binary `=` on the value as received: uppercase, a trailing space or an empty
value never match (TC-024 f–h).

### `server/src/telemetry.rs` (refactor)

`receive` calls `identity::authenticate` instead of its inline steps; its `store` keeps its own
`INSERT … SELECT … WHERE id = ? AND fingerprint = ?` re-check. Behaviour unchanged: #12's tests
(`tests/telemetry.rs`, `tests/routes.rs`, the unit tests in `telemetry.rs`) must pass untouched.

### `server/src/commands.rs` (new)

Types:

- `enum CommandType { RequestLocation }`, serialised `REQUEST_LOCATION`, `as_str()` for storage.
- `enum CommandStatus { Pending, Sent, Ok, Error }`, serde `lowercase`, `as_str()` and a parse from
  the stored text (an unknown stored value is a database error → `503`).
- `#[derive(Serialize)] struct Command { id: i64, #[serde(rename = "type")] kind: CommandType,
  status: CommandStatus, created_at: i64 }`.
- `#[derive(Serialize)] struct CommandList { commands: Vec<Command> }`.
- `#[derive(Deserialize)] struct Ack { id: i64, status: AckStatus }` with
  `enum AckStatus { Ok, Error }`, serde `lowercase`. Unknown fields are ignored (serde default).

Handlers:

- `refresh(State<SqlitePool>, Result<Path<String>, PathRejection>) -> Response` (panel).
- `query(State<DeviceState>, Result<Path<String>, PathRejection>, HeaderMap) -> Response` (device).
- `ack(State<DeviceState>, Result<Path<String>, PathRejection>, HeaderMap, Body) -> Response` (device;
  `Body` last).

### `server/src/lib.rs`

`pub mod identity; pub mod commands;`; `use identity::DeviceState`. Routes:

```rust
// device_router
.route("/commands/{device}", get(commands::query))
.route("/commands/{device}/ack", post(commands::ack))
// panel_router
.route("/locations/{device}/refresh", post(commands::refresh))
```

`device_router(pool, fingerprint_header)` and `panel_router(pool)` keep their #12 signatures.

## Data flow

### `POST /locations/{device}/refresh` (panel)

1. `created_at = now_ms()`.
2. Path rejection (segment not UTF-8) → `404 device not found\n`: such a device cannot exist.
3. `BEGIN IMMEDIATE`.
4. `SELECT 1 FROM devices WHERE id = ?` → no row → `404`, body `device not found\n`. Revoked devices
   (`fingerprint IS NULL`) exist and pass.
5. `SELECT id, type, status, created_at FROM commands WHERE device_id = ? AND type = 'REQUEST_LOCATION'
   AND status = 'pending' ORDER BY created_at, id LIMIT 1` → row → commit, `200` with it.
6. `INSERT INTO commands (device_id, type, status, created_at) VALUES (?, 'REQUEST_LOCATION',
   'pending', ?) RETURNING id` → commit → `201` with the new command.
7. Database error at any step → `503`.

The body and headers are never read (TC-009).

### `GET /commands/{device}` (device)

1. `identity::authenticate` → `401` / `503`.
2. `BEGIN IMMEDIATE`; `still_enrolled` false → `401`.
3. `UPDATE commands SET status = 'sent' WHERE device_id = ? AND status = 'pending'
   RETURNING id, type, status, created_at`.
4. Sort by `(created_at, id)`; build `Command`s with `status` `sent`.
5. `COMMIT`; error → `503` and nothing is marked (FR-COMMAND-022).
6. `200`, `Json(CommandList)`. No rows → body `{"commands":[]}`.

The update is scoped by `device_id`, so other devices' commands are neither returned nor changed. It
does not touch `devices.last_contact`.

### `POST /commands/{device}/ack` (device)

1. `identity::authenticate` → `401` / `503` (before the body: TC-026).
2. `axum::body::to_bytes(body, 64 * 1024)` then `serde_json::from_slice::<Ack>`; error or `id < 1` →
   `400 invalid ack\n`. This rejects an empty body, non-JSON, `[]`, `{}`, a missing field, `id` as a
   string, `7.5`, `null`, `0`, `-1`, an integer outside the `i64` range, and `status` `OK`, `done`,
   `pending`, `sent`, `null`.
3. `BEGIN IMMEDIATE`; `still_enrolled` false → `401`.
4. `SELECT type, status, created_at FROM commands WHERE id = ? AND device_id = ?` → no row → `404`,
   body `command not found\n` (one function: unknown and foreign ids are identical).
5. By stored status:
   - `sent` → `UPDATE commands SET status = ? WHERE id = ?`, commit, `200` with the updated command;
   - equal to the ack status → `200` with the command, no write;
   - `pending`, or the other final status → `409`, body `status conflict\n`, no write.
6. Database error at any step → `503`.

## Errors

| Route | Condition | Status | Body |
| --- | --- | --- | --- |
| refresh | Created | `201` | command JSON |
| refresh | Pending one already exists | `200` | command JSON |
| refresh | Unknown device | `404` | `device not found\n` |
| query | Delivered (possibly none) | `200` | `{"commands":[...]}` |
| ack | Applied, or repeated with the same status | `200` | command JSON |
| query, ack | Identity failure | `401` | `unauthorized\n` (same as telemetry) |
| ack | Body unreadable, too large or invalid | `400` | `invalid ack\n` |
| ack | Unknown or foreign `id` | `404` | `command not found\n` |
| ack | Command `pending`, or other final status | `409` | `status conflict\n` |
| all three | Database error | `503` | `database unavailable\n` |
| all three | Wrong listener | `404` | axum default (no route) |
| all three | Other method | `405` | axum default |

JSON responses use `axum::Json` (`content-type: application/json`); text bodies are
`text/plain; charset=utf-8`.

## Concurrency and compatibility

- Every state-changing transaction is `BEGIN IMMEDIATE`, so concurrent refreshes (TC-007) and
  concurrent queries (TC-016) queue on the write lock with #12's 5 s busy timeout instead of reading a
  stale snapshot. The second refresh then sees the first one's pending command; the second query finds
  no `pending` rows.
- The fingerprint re-check inside each transaction makes a replacement or revocation made by the CLI
  meanwhile apply, as telemetry does.
- A query whose response is lost after the commit leaves its commands in `sent`; the spec excludes
  redelivery and expiry.
- Library API: only additions (`identity`, `commands` modules, new routes); `DeviceState` moves from
  `telemetry` to `identity`, an internal change (no test imports it).
- The device listener and the panel listener stay separate; the panel never reads the fingerprint
  header.

## Files to change

| File | Change |
| --- | --- |
| `server/migrations/20261129190000_commands.sql` | New: `commands` table and index. |
| `server/src/identity.rs` | New: `DeviceState`, `Identity`, `authenticate`, `still_enrolled`, shared responses, `now_ms`. |
| `server/src/telemetry.rs` | Use `identity`; remove the moved items. |
| `server/src/commands.rs` | New: types, the three handlers and their SQL. |
| `server/src/lib.rs` | Declare the modules; add the routes. |
| `server/README.md` | Document the routes, the command object and states, the ack body and the status codes; update "Current state". |
| `server/tests/common/mod.rs` | Add command request builders and helpers (below). |
| `server/tests/commands.rs` | New. |
| `server/tests/command_identity.rs` | New. |
| `server/tests/routes.rs` | Add the listener cases. |
| `server/tests/operator_flows.rs` | Add the feature path. |

## Test files

Helpers added to `server/tests/common/mod.rs`:

- `refresh_request(device, headers, body)`, `commands_request(device, fingerprint: Option<&str>)`,
  `ack_request(device, fingerprint: Option<&str>, body)`.
- `json(&[u8]) -> serde_json::Value` and `ids(&Value) -> Vec<i64>` for the `commands` array.
- `send_full(router, request) -> (StatusCode, Option<HeaderValue> /* content-type */, Vec<u8>)` for
  the "identical response" comparisons.
- `seed_command(path, id, device, status, created_at)` for TC-012 (direct `INSERT`).
- `response_over_tcp(addr, method, path, headers, body) -> (String /* status line */, String /* body */)`
  for TC-001; axum sets `content-length` on these responses, so the body is everything after the blank
  line.

Devices are enrolled and revoked with `Db::cli().enrol(...)` / `.revoke(...)` on the temporary file.

| File | Test cases |
| --- | --- |
| `server/tests/operator_flows.rs` | TC-001 (`RunningServer` over TCP) |
| `server/tests/commands.rs` | TC-002–TC-009, TC-011–TC-023, TC-029 |
| `server/tests/routes.rs` | TC-010, TC-028 |
| `server/tests/command_identity.rs` | TC-024–TC-027 |
| none (review inspection of `server/README.md`) | TC-030 |

TC-007 and TC-016 use `#[tokio::test(flavor = "multi_thread", worker_threads = 4)]` with the
file-backed `Db` pool, ten `tokio::spawn`ed `oneshot` calls on router clones, and await every handle.
TC-029 enrols and prepares state, calls `db.pool.close().await`, builds the routers on the closed
pool, then reopens the file with `open_database` to check nothing changed.

## Refactoring

- **Reason**: FR-COMMAND-001 requires the command routes to answer `401` exactly as telemetry does;
  sharing one check is the way to keep that true as routes are added.
- **Scope**: move `DeviceState`, `single_header`, the enrolled check, `unauthorized`,
  `database_unavailable` and `now_ms` from `telemetry.rs` to `identity.rs`; `receive` calls
  `authenticate`. No change to telemetry's SQL, responses or order of checks.
- **Risk**: low; the moved code is covered by #12's telemetry and route tests, which must pass
  unchanged.

## Manual follow-ups

1. **Merge #12 first** (owner): merge PR #36 into `main`, then merge `main` into `ai-dev/issue-16`
   before the tests stage. The code stages cannot do it, and without it the plan above does not
   compile.
2. **Human review and merge** (owner): sensitive change (device identification) with a schema
   migration.

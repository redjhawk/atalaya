# Technical specification: lock schedules and lock state

Functional specification: `functional.md` (this folder). Origin: issue #127 (parent #118), with the owner's answers of
2026-12-21 and 2026-12-22. Test cases: `docs/changes/*-issue-127-*/testcases.md`. Decisions: ADR 0003 (identity by
fingerprint, device listener only; the panel is behind the edge login). No new ADR. Single component: `server`.

Sensitive change (device commands, schema migration): human review and merge (AGENTS.md rule 6).

## Prerequisites on the base branch

- `jiff` 1.1.1 with `tzdb-bundle-always` is in `server/Cargo.toml` and `Cargo.lock` of `main` (PR #181, confirmed by the
  owner). The branch must contain it before the tests stage (manual follow-up 1). No other dependency is added.
- `device-deletion` (#117: `device_deletion.rs`, `PanelState.clock`, `Connections::close_device`) is a dependency of
  FR-LOCK-023. When the base has it, this change reuses its `clock` in `PanelState` and `panel_router_with_clock`; when
  a name differs, the code stages use the merged name.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | New `GET`/`PUT /policies/{device}/lock-schedules`, `POST /policies/{device}/lock`, `POST /policies/{device}/unlock`, `GET /policies/{device}/lock-state`. No fingerprint handling. |
| Server HTTP, device API | New `GET /lock-schedules/{device}` behind the shared `identity::authenticate`. `GET /commands/{device}`, `POST .../ack` and `/ws/{device}` gain the `reason` field and the three command types. |
| Server background | A slot-change tick (every 30 s of the server clock, and once before the listeners accept). |
| Server persistence (SQLite) | New tables `lock_schedules`, `lock_state`, `lock_control`; new column `commands.reason`. |
| Configuration | `ATALAYA_TIMEZONE`, read by `serve` only. |
| Server static files | Not affected: no panel screen (excluded by the functional specification). |
| Locator app, agent | Not affected: what the device does on `LOCK`/`UNLOCK`/`RELOAD_LOCK_SCHEDULES` is excluded. The JSON shapes here are its contract. |
| API contract file | None in this project; the contract is `server/README.md` (FR-LOCK-025). |

## Persistence and migration

New file `server/migrations/20261222100000_lock_schedules.sql` (later than the newest on this branch,
`20261203120000`; the code stages bump the version if `main` already has a later one, e.g. #117's `20261212100000`):

```sql
-- Lock schedules, lock state and the slot-change bookkeeping (issue #127).

ALTER TABLE commands ADD COLUMN reason TEXT;          -- 'schedule' | 'manual', LOCK/UNLOCK only

CREATE TABLE lock_schedules (
    device_id TEXT NOT NULL REFERENCES devices (id),
    position  INTEGER NOT NULL,                       -- order of the PUT body, from 0
    days      TEXT NOT NULL,                          -- 'mon,tue', in body order
    start     TEXT NOT NULL,                          -- 'HH:MM'
    "end"     TEXT NOT NULL,                          -- 'HH:MM'
    enabled   INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    PRIMARY KEY (device_id, position)
) STRICT;

-- What the device confirmed (FR-LOCK-015..020).
CREATE TABLE lock_state (
    device_id          TEXT PRIMARY KEY REFERENCES devices (id),
    state              TEXT NOT NULL CHECK (state IN ('NORMAL', 'LOCKED')),
    origin             TEXT CHECK (origin IN ('SCHEDULE', 'MANUAL')),
    since              INTEGER,                        -- Unix ms, server clock, at the ack
    last_command_at    INTEGER NOT NULL,               -- created_at of the command that set it
    last_command_id    INTEGER NOT NULL
) STRICT;

-- What the server wants (FR-LOCK-030..034, 045..050).
CREATE TABLE lock_control (
    device_id    TEXT PRIMARY KEY REFERENCES devices (id),
    order_type   TEXT CHECK (order_type IN ('LOCK', 'UNLOCK')),  -- manual order in force, or NULL
    order_at     INTEGER,                             -- Unix ms of that order
    desired      TEXT NOT NULL CHECK (desired IN ('NORMAL', 'LOCKED')),  -- last desired state
    evaluated_at INTEGER NOT NULL                     -- last instant the slot changes were evaluated
) STRICT;
```

- A device without a `lock_state` row is `NORMAL`, `null`, `null`; without a `lock_control` row it has no order and
  `desired` `NORMAL`. Rows are created lazily (by the first ack `ok`, the first `PUT`, the first manual order).
- `commands.reason` is nullable and unconstrained, like `type`; existing rows keep `NULL` (they are
  `REQUEST_LOCATION`). The server writes `reason` only for `LOCK`/`UNLOCK`.
- An annulled command is **deleted** (FR-LOCK-035); no route deletes any other command, so ids are never reused.
- Three tables reference `devices (id)`; `device_deletion` must delete `lock_schedules`, `lock_state` and `lock_control`
  before `devices` (FR-LOCK-023, TC-072 reads the schema).
- Rollback: additive. An older binary refuses to start on a database with this migration applied (sqlx reports the
  version as missing). Undo by hand with the server stopped: `DROP TABLE lock_control; DROP TABLE lock_state;
  DROP TABLE lock_schedules; ALTER TABLE commands DROP COLUMN reason;` and delete the version from `_sqlx_migrations`.
  Data at risk: schedules, lock state and orders (no location data, no fingerprints). Pending `LOCK`/`UNLOCK` commands
  would be left without their `reason`.

## Configuration: `ATALAYA_TIMEZONE`

- `config.rs`: `pub const TIMEZONE: &str = "ATALAYA_TIMEZONE"`; `Config.timezone: Zone`; error
  `ConfigError::InvalidTimezone { value }` displayed as `ATALAYA_TIMEZONE must be an IANA time zone name such as
  Europe/Madrid, got "<value>"` (names the variable and the value, FR-LOCK-028).
- `Zone` (in `lock_schedule.rs`) wraps `jiff::tz::TimeZone`. `Zone::parse(name)` uses `jiff::tz::TimeZone::get(name)`
  after rejecting the empty string; any error is `InvalidTimezone`. `Zone::default_madrid()` is `Europe/Madrid`.
  `Config` keeps `PartialEq`/`Eq`: `Zone` stores the name and derives equality from it.
- Unset → `Europe/Madrid`. Set and empty or unknown → error. The names `Madrid` and `+01:00` are not IANA names in the
  bundled database, and `TimeZone::get` rejects them (the owner checked `Europe/Nowhere`); the code stage adds a unit
  test per example of TC-064.
- `main.rs`: `device()` already builds `Config` through `from_lookup` skipping `ATALAYA_RETENTION_HOURS`; it also
  skips `ATALAYA_TIMEZONE`, so the CLI never reads it. `serve()` uses `from_env()`; the error occurs before
  `Server::bind`, so no listener opens (FR-LOCK-028).

## Components

### `server/src/lock_schedule.rs` (new): pure schedule logic

No I/O, no clock. Everything is a function of instants (Unix ms) and a `Zone`.

- `Day { Mon..Sun }` with `parse`/`as_str`; `Hm(u16)` minutes since midnight with `parse("HH:MM")` (exactly five
  characters, two digits each, `00:00`–`23:59`).
- `Schedule { days: Vec<Day>, start: Hm, end: Hm, enabled: bool }` serialised `{days, start, end, enabled}` in this
  order.
- `parse_set(body: &[u8]) -> Result<Vec<Schedule>, InvalidSchedules>`: reads `serde_json::Value`; the body size limit
  (64 KiB) is applied by the handler. Rules and messages (first problem wins, schedules checked in order):
  not JSON → `invalid schedules: body is not JSON`; not an object with an array `schedules` → `invalid schedules:
  schedules must be a list`; more than 50 → `invalid schedules: at most 50 schedules`; per schedule `i` (from 0):
  `schedules[i].days ...`, `.start ...`, `.end ...`, `.enabled ...` naming the field (`days` missing/empty/unknown/
  duplicate, `start`/`end` missing, not a string or not `HH:MM`, `start` equal to `end` → `schedules[i].start must
  differ from end`, `enabled` missing or not a boolean). Unknown fields are ignored. The message is
  `text/plain; charset=utf-8` ending in `\n`; the rejected value is not echoed beyond the field name.
- `covered(schedules, zone, at_ms) -> bool` and `changed_between(schedules, zone, after_ms, up_to_ms) -> bool`
  (a slot change exists in `(after, up_to]`), both over **boundaries**: for each enabled schedule, each day `d` of
  `days` and each local date `D` whose weekday is `d`, a start instant `local(D, start)` and an end instant
  `local(D + (start > end ? 1 : 0), end)`. Local to instant uses `tz.to_ambiguous_timestamp(civil_datetime)`: in an
  overlap `.compatible()` (the first occurrence); in a gap the transition itself (`tz.following(after_offset
  .to_timestamp(dt)).next()`, the 03:00 jump, FR-LOCK-029), because jiff's `compatible()` maps a gap time to the same
  clock reading after the jump (02:30 → 03:30), not to the jump. `covered` checks the local dates of `at`
  minus 1 and `at`: `start <= at < end` for any boundary pair. `changed_between` scans the local dates from the date of
  `after` minus 1 to `min(date of up_to + 1, date of after + 8)`: the pattern repeats weekly, so one week is enough to
  know that a change exists, however long the server was stopped. Disabled schedules never produce a boundary.
- `Zone` lives here too.

### `server/src/lock.rs` (new): store, handlers, tick

Types: `LockKind { Lock, Unlock }`, `Reason { Schedule, Manual }` (serde `lowercase`, `as_str`/`parse`),
`Desired { Normal, Locked }` (serialised `NORMAL`/`LOCKED`), `LockState` response `{state, origin, since, desired}`.

Shared SQL helpers run inside the caller's `BEGIN IMMEDIATE` transaction:

- `create_lock_command(tx, device, kind, reason, now) -> Option<i64>`: if a pending `LOCK`/`UNLOCK` of the same kind
  exists, return `None` without a write (FR-LOCK-036); else `INSERT INTO commands (device_id, type, reason, status,
  created_at) ... 'pending'`, then `DELETE` a pending one of the other kind (FR-LOCK-035), and return the id. The
  insert goes first because `commands` has no `AUTOINCREMENT`: deleting the newest row first would give its id to the
  new command, and the annulled id's ack would not answer `404`. The manual handler uses the same order.
- `create_reload(tx, device, now) -> Option<i64>`: `None` when a `RELOAD_LOCK_SCHEDULES` is pending (FR-LOCK-053);
  else insert one with `reason` `NULL`.
- `current_desired(tx, device, schedules, zone, now) -> Desired`: with `lock_control` row `c`: if `c.order_type` is set
  and `!changed_between(schedules, zone, c.order_at, now)` the order's state; else `covered(...)`. (A lazy end of the
  order: used by `GET lock-state` and by the tick.)

Handlers (panel, `State<PanelState>`): path rejection and a missing device give `404 device not found\n` (the text of
`commands::device_not_found`, which becomes `pub(crate)`); database errors give `identity::database_unavailable()`.
Bodies and headers are never read except the `PUT` body. All write handlers use `pool.begin_with("BEGIN IMMEDIATE")`.

- `get_schedules`: device exists (else `404`); read rows by `position`; `200 {"schedules":[...]}`.
- `put_schedules(State, Path, Body)`: order of checks: path → device exists (`404` wins over a bad body) → body read
  with `axum::body::to_bytes(body, 64 KiB)` (error or too large → `400`, text `invalid schedules: body too large or
  unreadable\n`) → `parse_set` (`400`). Because the `404` check needs the database, the handler checks existence with
  `SELECT 1` on the pool first, then the body, then opens the write transaction; inside it re-checks existence (a
  deletion between the two gives `404`). One transaction: `DELETE FROM lock_schedules WHERE device_id = ?`, insert the
  new rows, upsert `lock_control` clearing `order_type`/`order_at` (FR-LOCK-033), compute
  `new = covered(schedules, zone, now)`, and if it differs from `lock_control.desired` call
  `create_lock_command(.., Schedule)` and store `desired = new`; then `create_reload`. `evaluated_at = now`. Commit;
  any error rolls back everything and answers `503` (FR-LOCK-024, TC-074). After the commit, deliver each created command
  id over the connection (`Connections::deliver`; `RELOAD_LOCK_SCHEDULES` first, then `LOCK`/`UNLOCK`), ignoring the
  outcome: a command that is not sent stays `pending`. Response `200` with the stored set.
- `lock` / `unlock` (`manual(State, Path, kind)`): in one transaction: device exists (`404`); find the pending
  `LOCK`/`UNLOCK`. Same kind → `UPDATE commands SET reason = 'manual'` (response `200`, the same id); opposite kind →
  `DELETE` it and insert the new one (`201`); none → insert (`201`). Upsert `lock_control` with
  `order_type = kind`, `order_at = now`, `desired = state of kind` (FR-LOCK-031, 041), keeping `evaluated_at` (inserted as
  `now` when the row is new). Commit, then `connections.deliver(device, id)` and set the response `status` to `sent`
  (`Delivery::Sent`, or `AlreadyDelivered(status)`) or `pending` (`NotSent`), exactly as `commands::refresh` does
  (FR-LOCK-040). Revoked devices pass. The response is the five-field command.
- `get_state`: device exists (`404`); read `lock_state` (default row), `lock_control`, schedules; `desired =
  current_desired(...)`. `200 {"state","origin","since","desired"}` in this order; `origin` and `since` are `null` when
  absent. Read-only: does not write or end an order.

Device handler:

- `device_schedules(State<DeviceState>, Path, HeaderMap)`: `identity::authenticate` (`401`/`503`, identical to
  telemetry), then the same read as `get_schedules`; the `Identity` device is the one read, so a device never reads
  another's set (FR-LOCK-012). Last contact is not updated (exclusion).

Tick:

- `pub async fn tick(pool: &SqlitePool, clock: &Clock, zone: &Zone, connections: &Connections)`: `SELECT device_id FROM
  lock_control`; for each device, one `BEGIN IMMEDIATE` transaction `evaluate(tx, device, now)`: load schedules and the
  control row; if an order exists and `changed_between(order_at, now)` clear it; `desired = order's state, else
  covered(now)`; if it differs from `control.desired` call `create_lock_command(.., Schedule)` and store the new
  `desired`; set `evaluated_at = now`; commit. After the commit, deliver the created command. A failure on a device
  rolls its transaction back (so the next tick re-evaluates from the same stored `desired`), is written as
  `atalaya-server: lock schedule tick failed for device <id>: <error>` to stderr, and the loop continues with the next
  device (FR-LOCK-059). The tick never reads the HTTP side.
- Why this meets the rules: FR-LOCK-047 (the order ends at the first change; the command is created only if
  the schedules' state differs from the order's state, because `desired` is compared); FR-LOCK-048 (a change inside a
  covered instant leaves `covered` true); FR-LOCK-050 (one evaluation per device after any downtime, so at most one
  command, none when the net state is the same); FR-LOCK-051 (no identity involved); FR-LOCK-045 (a command only when
  `desired` changes, so repeated ticks create one).
- `pub const TICK_EVERY: Duration = 30 s`. `Server::run` runs `tick` once before the listeners accept (as the purge does)
  and then a task `lock::tick_periodically(pool, clock, zone, connections, stopped)` that waits
  `clock.sleep_until(last + 30_000)` and ticks, until the server stops. 30 s plus the transaction time keeps the
  creation within the 1 minute of FR-LOCK-046 and FR-LOCK-059. Tests drive `tick` directly after `Clock::set`/`advance`.
  Because the tick uses the same `Connections` as the device router, a command is pushed at once (TC-034).

### `server/src/commands.rs` (changes)

- `CommandType` gains `Lock`, `Unlock`, `ReloadLockSchedules` (serde names `LOCK`, `UNLOCK`, `RELOAD_LOCK_SCHEDULES`;
  `parse`/`as_str` updated).
- `Command` gains `reason: Option<Reason>` placed between `kind` and `status`, `#[serde(skip_serializing_if =
  "Option::is_none")]`: `LOCK`/`UNLOCK` serialise the five fields `id, type, reason, status, created_at`, the others the
  four (FR-LOCK-013). `Command::from_row` reads the column `reason`; a stored value the server does not know, or a
  `LOCK`/`UNLOCK` without one, is a database fault.
- Every `SELECT`/`RETURNING` that builds a `Command` adds `reason`: `request_location`, `deliver`, `apply_ack` here, and
  `try_send_command` in `command_connection.rs`. `request_location` inserts `NULL`.
- `request_location`'s "pending" lookup stays `type = 'REQUEST_LOCATION'`, unchanged.
- `apply_ack`, in the transaction that moves `sent` → `ok`, also calls `lock::apply_lock_ack(tx, device, &command, now)`
  when the type is `LOCK` or `UNLOCK` and the target is `ok`: load the `lock_state` row; if absent, or
  `(command.created_at, command.id) > (last_command_at, last_command_id)`, upsert `state` (`LOCKED` for `LOCK`,
  `NORMAL` for `UNLOCK`), `origin` (from `reason`), `since = now` only if `state` changed (else keep it, FR-LOCK-017),
  and the two `last_command_*` columns; otherwise write nothing (FR-LOCK-019). `RELOAD_LOCK_SCHEDULES` and `error` acks
  touch nothing. The command update and the lock-state write share one commit, so a failure of the second leaves the
  command `sent` and the answer `503` (FR-LOCK-024, TC-076). Repeated acks return through the existing
  `Unchanged` path with no write. `now` comes from `identity::now_ms()` by default; `apply_ack` takes it from a new
  parameter so the HTTP and WebSocket paths use the same clock (below).
- The same function serves the HTTP ack and the connection ack (FR-LOCK-016, TC-055).

### Clock for acks and for the handlers

`since` (TC-053) and `created_at` of manual orders must be controlled by tests. `PanelState` and `DeviceState` gain
`clock: Clock` (`retention::Clock`), and `identity::now_ms()` callers in `commands.rs` use `state.clock.now_ms()`
(refresh included). The system clock gives the same values as today. `command_connection::receive_ack` receives the
clock from `Session`. New constructor
`pub fn routers_with(pool, fingerprint_header, keep_alive, clock: Clock, zone: Zone) -> Routers` is the test seam;
`routers(pool, header, keep_alive)` calls it with `Clock::system()` and `Zone::default_madrid()`;
`device_router(pool, header)` and `panel_router(pool)` keep their signatures and defaults. `Server` stores `zone` from
`Config` and passes `self.clock` and `zone` to `routers_with` and to the tick, so `Server::with_clock` controls
everything. This item is the same seam as the `clock` in `PanelState` of #117; when that is on the base it is reused.

### `server/src/lib.rs`

`mod lock; mod lock_schedule; pub use lock_schedule::Zone;` (`pub mod` for `lock` so tests can call `lock::tick`).

```rust
// device_routes
.route("/lock-schedules/{device}", get(lock::device_schedules))
// panel_routes
.route("/policies/{device}/lock-schedules", get(lock::get_schedules).put(lock::put_schedules))
.route("/policies/{device}/lock", post(lock::lock))
.route("/policies/{device}/unlock", post(lock::unlock))
.route("/policies/{device}/lock-state", get(lock::get_state))
```

Each route lives in exactly one router, so the other listener answers `404` by construction (FR-LOCK-021, 022). Other
methods answer `405` (axum default).

### `server/src/device_deletion.rs` (from #117)

Adds `DELETE FROM lock_schedules`, `lock_state`, `lock_control` for the device, before `devices` (FR-LOCK-023). The
tick reads `lock_control`, so a deleted device gets no commands. If the base does not have this module, the code
stages report it as missing prerequisite (see above).

## Data flow and errors

| Route | Condition | Status | Body |
| --- | --- | --- | --- |
| lock-schedules `GET` | Device exists | `200` | `{"schedules":[...]}` |
| lock-schedules `PUT` | Valid | `200` | stored set |
| lock-schedules `PUT` | Invalid body | `400` | text naming the first problem |
| `POST lock`/`unlock` | New (also after annulling) | `201` | command, five fields |
| `POST lock`/`unlock` | Same kind pending | `200` | that command, `reason` `manual` |
| lock-state `GET` | Device exists | `200` | `{"state","origin","since","desired"}` |
| all panel routes | No such device (before body validation) | `404` | `device not found\n` |
| `GET /lock-schedules/{device}` | Identity failure (five cases) | `401` | `unauthorized\n` |
| `GET /lock-schedules/{device}` | Device exists, identity correct | `200` | `{"schedules":[...]}` |
| all routes | Database error | `503` | `database unavailable\n` |
| every route | Wrong listener | `404` | axum default |
| `POST /commands/{device}/ack` | Unknown or annulled id | `404` | `command not found\n` |

JSON responses use `axum::Json`; text bodies are `text/plain; charset=utf-8`. The ack of an annulled command is the
existing unknown-id path.

## Concurrency and compatibility

- Every write is `BEGIN IMMEDIATE` (as the other writers), so concurrent `PUT`s (TC-012), concurrent manual orders
  (TC-031, one pending `LOCK`/`UNLOCK`), a `PUT` racing with the tick and an ack racing with a manual order serialise on
  the write lock with the existing 5 s busy timeout. Delivery over the connection is done after the commit; an ack
  cannot precede its command's `sent` mark.
- `Connections::deliver` is called without holding any lock; a failed push leaves the command `pending` for the next
  connection or HTTP query (FR-LOCK-014).
- Library API: additions only (`lock`, `Zone`, `routers_with`, `Config.timezone`). `Config` gains a field: tests that
  build it by struct literal (none in `server/tests/config.rs` besides `from_lookup`) are updated by the tests stage.
- Old clients: `GET /commands/{device}` of a device that only knows `REQUEST_LOCATION` now also receives `LOCK`,
  `UNLOCK` and `RELOAD_LOCK_SCHEDULES` once schedules are used; the locator change is excluded and is the owner's
  sequencing concern.

## Files to change

| File | Change |
| --- | --- |
| `server/migrations/20261222100000_lock_schedules.sql` | New (outside the code stages' paths: manual follow-up 2). |
| `server/src/lock_schedule.rs` | New: days, hours, `Schedule`, `parse_set`, `covered`, `changed_between`, `Zone`. |
| `server/src/lock.rs` | New: handlers, store helpers, `tick`, `tick_periodically`, `apply_lock_ack`. |
| `server/src/commands.rs` | New types and `reason`; ack applies lock state; clock in handlers; `device_not_found` `pub(crate)`. |
| `server/src/command_connection.rs` | `reason` in the `UPDATE ... RETURNING`; clock for acks. |
| `server/src/identity.rs` | `clock` in `DeviceState`. |
| `server/src/config.rs` | `TIMEZONE`, `Config.timezone`, `InvalidTimezone`. |
| `server/src/main.rs` | `device()` skips `ATALAYA_TIMEZONE`. |
| `server/src/lib.rs` | Modules, routes, `PanelState.clock`/`zone`, `routers_with`, tick at start-up and periodically, `Server.zone`. |
| `server/src/device_deletion.rs` | Delete the three new tables (when present on the base). |
| `server/Cargo.toml`, `Cargo.lock` | `jiff` (already on `main`; follow-up 1). |
| `server/README.md` | Document routes, commands, timezone, states, codes (FR-LOCK-025; follow-up 2). |
| `server/tests/common/mod.rs` | Builders and helpers (below). |
| `server/tests/lock_schedules_panel.rs`, `lock_schedules_device.rs`, `lock_commands.rs`, `lock_manual.rs`, `lock_slots.rs`, `lock_replace.rs`, `lock_state.rs`, `lock_timezone.rs`, `lock_restart.rs`, `lock_listeners.rs`, `lock_errors.rs`, `lock_flows.rs`, `lock_readme.rs` | New (map below). |

## Test files

Helpers added to `server/tests/common/mod.rs`: `lock_schedules_request(device, method, body)`, `lock_request(device)`,
`unlock_request(device)`, `lock_state_request(device)`, `device_schedules_request(device, fingerprint)`,
`night()`/`mon_night()`/`allday()` fixtures, `lock_commands(&Value)` (types and reasons of a `commands` array), a
`LockEnv { db, routers: Routers, clock: Clock, zone }` built with `routers_with`, `at_utc("2026-01-05T21:00:00Z") -> i64`
(Unix ms for the winter/summer cases), `Db::reopen()` for TC-066..068, and a trigger helper (`Db::execute`) for
TC-074..076. Dates in tests are fixed instants: 5 January 2026 is a Monday (winter) and 6 July 2026 a Monday (summer);
the last Sundays are 29 March and 25 October 2026.

| Test file | Test cases |
| --- | --- |
| `server/tests/lock_schedules_panel.rs` | TC-001..TC-012 |
| `server/tests/lock_schedules_device.rs` | TC-013..TC-016 |
| `server/tests/lock_commands.rs` | TC-017..TC-023 (TC-019 with a real WebSocket as in `ws_delivery.rs`) |
| `server/tests/lock_manual.rs` | TC-024..TC-032 |
| `server/tests/lock_slots.rs` | TC-033..TC-043 (clock) |
| `server/tests/lock_replace.rs` | TC-044..TC-051 |
| `server/tests/lock_state.rs` | TC-052..TC-061 |
| `server/tests/lock_timezone.rs` | TC-062, TC-063, TC-065 (clock); TC-064 (real binary, `env!("CARGO_BIN_EXE_atalaya-server")`, as `enrolment_cli.rs`) |
| `server/tests/lock_restart.rs` | TC-066..TC-068 |
| `server/tests/lock_errors.rs` | TC-069, TC-073..TC-076 |
| `server/tests/lock_listeners.rs` | TC-070..TC-072 |
| `server/tests/lock_flows.rs` | TC-077..TC-080 (`RunningServer` over TCP, system clock) |
| `server/tests/lock_readme.rs` | TC-081 |

TC-012 and TC-031 use `#[tokio::test(flavor = "multi_thread", worker_threads = 4)]` with the file-backed `Db` pool.
TC-069 makes the database read-only with a trigger that aborts inserts on `commands` (or `PRAGMA query_only` on the
pool's connections) and captures stderr by running the tick in the real binary or by asserting on the returned
`TickReport { failed: Vec<(String, String)> }` that `tick` returns besides logging (the code stage adds it; it is
`pub`). TC-072 enumerates tables from `sqlite_master` and `pragma_table_info`.

## Requirement map

| TS | Covers | Statement |
| --- | --- | --- |
| TS-LOCK-001 | FR-LOCK-001..009 | Panel schedule routes over `lock_schedules`: replace in one transaction, validation in `parse_set`, `404` before `400`, `BEGIN IMMEDIATE`. |
| TS-LOCK-002 | FR-LOCK-010..012, 022 | `GET /lock-schedules/{device}` behind `identity::authenticate`, device router only. |
| TS-LOCK-003 | FR-LOCK-013, 014 | `Command.reason`, three new command types, delivery paths unchanged (HTTP query, connection, queue). |
| TS-LOCK-004 | FR-LOCK-035, 036, 042, 043 | `create_lock_command`: dedupe same kind, delete opposite pending, only `pending` counts. |
| TS-LOCK-005 | FR-LOCK-037..041, 044 | Manual `lock`/`unlock` handlers and the persisted order in `lock_control`. |
| TS-LOCK-006 | FR-LOCK-026..029 | `Zone`, `ATALAYA_TIMEZONE`, `to_ambiguous_zoned_datetime(..).compatible()`. |
| TS-LOCK-007 | FR-LOCK-030..034, 045..051 | `lock_control.desired`, lazy end of orders, `tick`, `PUT` evaluation, start-up tick, revoked devices. |
| TS-LOCK-008 | FR-LOCK-052..054 | `create_reload`, one pending, none on rejection, ack changes nothing. |
| TS-LOCK-009 | FR-LOCK-015..020, 055..058 | `lock_state` updated inside the ack transaction with the late-ack guard; `GET lock-state`. |
| TS-LOCK-010 | FR-LOCK-021 | Routes registered in one router each. |
| TS-LOCK-011 | FR-LOCK-023 | `device_deletion` removes the three tables' rows; the tick reads `lock_control`. |
| TS-LOCK-012 | FR-LOCK-024, 059 | One transaction per write; `503`; per-device tick failure logged and retried in 30 s. |
| TS-LOCK-013 | FR-LOCK-025 | `server/README.md` (manual follow-up). |

## Refactoring

- **Reason**: acks, deliveries and the three handlers need a controlled "now" (TC-053) and the command row needs
  `reason`; `commands.rs` and `command_connection.rs` read `now_ms()` and build `Command` in several places.
- **Scope**: put `clock` in the two states and add `reason` to the four `SELECT`/`RETURNING` lists. No change of
  response or behaviour for `REQUEST_LOCATION`.
- **Risk**: low; the existing command, WebSocket and refresh tests must pass untouched.

## Manual follow-ups

The code stages may edit only `src/**` and `tests/**` of `server/`.

1. **Dependency** (owner): `jiff` 1.1.1 with `tzdb-bundle-always` is on `main` (PR #181); merge `main` into this branch
   before the tests stage. Without it nothing compiles. The same for #117 (`device_deletion`) if it is not yet there.
2. **Migration and README**: `server/migrations/20261222100000_lock_schedules.sql` (text above) and the
   `server/README.md` section (FR-LOCK-025) are outside the editable paths. A human (or a stage with wider rights)
   adds them as specified. Until they land, every test that opens the database and TC-081 fail; they are written
   against the behaviour, so they stay valid.
3. **Human review and merge**: sensitive (device commands, schema migration).

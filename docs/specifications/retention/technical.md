# Technical specification: 24-hour retention of fixes and samples

Functional specification: `functional.md` (this folder). Origin: issue #18 (parent #2, on top of #13). Use cases:
`docs/use-cases/retention/`. Test cases:
`docs/changes/2026-11-28-1828-issue-18-server-retencion-de-24-horas/testcases.md`. Decisions: ADR 0003 (device
identity by fingerprint header on the device listener only); this change touches no identity code.

## Prerequisite: the branch is on current `main`

`ai-dev/issue-18` forked from `main` before #13–#17 merged; its `server/` still has only `/healthz`. This document is
written against `origin/main` at `a974667` (telemetry batch #13, map #14, status #15, command queue #16, command
WebSocket #17). The code stages build on that code: `server/src/{cli,commands,command_connection,devices,identity,
locations,status,telemetry}.rs`, the five migrations up to `20261129200000_samples_by_device_ts.sql`, and the
helpers of `server/tests/common/mod.rs` (`Db`, `Cli`, `ServerProcess`, `RunningServer`, `HeldPorts`, `post`,
`reply`, `refresh`, `query`, `ack`, `post_batch_over_tcp`, `seed_command`, `DEADLINE`, `hex64`, `FP_A`, `FP_B`).
If, when the tests stage starts, `server/src/telemetry.rs` or `server/src/status.rs` is missing, the stage writes
`blocked.md` naming the missing rebase (manual follow-up 1).

## Tiers

| Tier | Change |
| --- | --- |
| Server, background task | New: purge at startup inside `Server::run`, before either listener serves, then at most every hour. |
| Server persistence (SQLite) | `DELETE` on `fixes` and `samples` by `ts`. No new table, column or index; no migration. |
| Server configuration | New `ATALAYA_RETENTION_HOURS`, read by `Config::from_lookup`; hidden from the enrolment CLI. |
| Server HTTP, device API and panel | Not affected: no route added or changed (FR-RETENTION-009). Readers already see only what is stored. |
| Server static files (`server/static/`) | Not affected: the map and the status block draw what the queries return. |
| Locator app (`apps/locator/`) | Not affected: the batch format and its acknowledgement do not change. |
| Agent (`agent/`) | Not affected. |

No new dependency: `tokio` already has `sync` and `time`; `sqlx` already has `sqlite`.

## Technical requirements

| ID | Requirement | FR |
| --- | --- | --- |
| TS-RETENTION-001 | `retention::purge(pool, now_ms, retention)` deletes, in one `BEGIN IMMEDIATE` transaction, every row of `fixes` and of `samples` with `ts < now_ms − retention_ms` (all devices, revoked included), and nothing else. | 001, 002 |
| TS-RETENTION-002 | `Server::run` runs one purge with the server clock and awaits it before starting either `axum::serve`. | 003, 008 |
| TS-RETENTION-003 | `Server::run` spawns a periodic task: after a purge whose clock value was `t`, the next one runs when the clock reaches `t + 1 h`. It stops at shutdown, before the pool closes. | 004 |
| TS-RETENTION-004 | `Config` gains `retention: Duration`; `ATALAYA_RETENTION_HOURS` unset → 24 h; otherwise one or more ASCII digits, parsed as `u32`, in `1..=87600`, else `ConfigError::InvalidRetention { value }`. | 005, 006, 007 |
| TS-RETENTION-005 | `main.rs` reads the configuration of the device commands with `ATALAYA_RETENTION_HOURS` hidden, so the CLI neither validates nor uses it, and never purges. | 007 |
| TS-RETENTION-006 | A failed purge writes one stderr line `atalaya-server: retention purge failed: <sqlx error>` and changes nothing; the server keeps serving and the periodic task keeps its schedule. | 008 |
| TS-RETENTION-007 | A `Clock` value is the purge's only time source; `Clock::manual` lets a test set and advance it, and wakes the periodic task. `Server::purges()` reports each finished purge. | 011 |
| TS-RETENTION-008 | `device_router`, `panel_router` and `routers` never purge; the route tables of `lib.rs` are unchanged. | 009 |
| TS-RETENTION-009 | `server/README.md` documents the variable, the age rule, what is deleted and kept, and when the purge runs; idempotency text says ids are known only while their row is not purged. | 010 |

## Interfaces

### New module `server/src/retention.rs` (`pub mod retention;` in `lib.rs`)

```rust
/// Longest time between two purges while the server runs.
pub const PURGE_INTERVAL: Duration = Duration::from_secs(3600);

/// Rows deleted by one purge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Purged { pub fixes: u64, pub samples: u64 }

/// Deletes the fixes and samples whose age at `now_ms` is strictly greater
/// than `retention`. The age counts from each row's `ts` (device clock).
pub async fn purge(pool: &SqlitePool, now_ms: i64, retention: Duration) -> Result<Purged, sqlx::Error>;

/// Time source of the purge. Cheap to clone; clones share the same time.
#[derive(Clone)]
pub struct Clock(/* enum: System | Manual(Arc<watch::Sender<i64>>) */);

impl Clock {
    pub fn system() -> Self;               // reads SystemTime, sleeps with tokio::time
    pub fn manual(now_ms: i64) -> Self;    // starts at now_ms, moves only when told
    pub fn now_ms(&self) -> i64;
    pub fn set(&self, now_ms: i64);        // manual only; panics on a system clock
    pub fn advance(&self, by: Duration);   // manual only; panics on a system clock
    /// Completes once the clock reads at least `deadline_ms`.
    pub async fn sleep_until(&self, deadline_ms: i64);
}
```

- `purge` computes `cutoff = now_ms.saturating_sub(retention_ms)` with `retention_ms = i64::try_from(
  retention.as_millis()).unwrap_or(i64::MAX)` and runs `DELETE FROM fixes WHERE ts < ?` then
  `DELETE FROM samples WHERE ts < ?` in one `pool.begin_with("BEGIN IMMEDIATE")` transaction, then commits. `ts <
  cutoff` is `now − ts > retention`: equal age is kept, a future `ts` has negative age and is kept (FR-RETENTION-001
  rules). Either both deletes commit or neither does.
- No other table is written: `devices` (enrolment, `last_contact`) and `commands` are untouched (FR-RETENTION-002).
  `commands` has no foreign key to `fixes` or `samples`, so no cascade exists.
- System clock: `now_ms` is the same computation as `identity::now_ms` (move it into `retention` or call it);
  `sleep_until` sleeps `max(deadline − now, 0)` ms with `tokio::time::sleep`.
- Manual clock: holds a `tokio::sync::watch::Sender<i64>`. `set`/`advance` use `send_replace` (works with no
  receiver). `sleep_until` subscribes and `wait_for(|t| *t >= deadline_ms)`. `advance` saturates.
- `identity::now_ms` stays the time of `received_at`, `last_contact` and `created_at`: the retention does not change
  reception times. Tests that need a reception time read it through the panel (`GET /status`) as today.

### `server/src/config.rs`

- `pub const RETENTION_HOURS: &str = "ATALAYA_RETENTION_HOURS";`
- `Config { …, pub retention: Duration }`; `Duration` keeps `Clone, PartialEq, Eq, Debug`.
- `ConfigError::InvalidRetention { value: String }`, displayed as
  `ATALAYA_RETENTION_HOURS must be a whole number of hours from 1 to 87600, got "<value>"` (`{value:?}`, so an empty
  or spaced value is visible).
- Parsing: `None` → `Duration::from_secs(24 * 3600)`. `Some(v)`: reject unless `!v.is_empty() &&
  v.bytes().all(|b| b.is_ascii_digit())` (this refuses `+5`, `-1`, `1.5`, ` 5`, `5 `, `abc`, empty — `str::parse`
  alone would accept `+5`); then `v.parse::<u32>()` (overflow → error); then `1..=87600` → `Duration::from_secs(h *
  3600)`. Checked after the existing variables, so their errors keep precedence.

### `server/src/lib.rs`

- `Server` gains `retention: Duration` (from `config.retention` in `bind`), `clock: Clock` (`Clock::system()` in
  `bind`) and `purges: watch::Sender<u64>` (count of finished purges, failed ones included).
- `pub fn with_clock(self, clock: Clock) -> Self` replaces the clock; used by tests only.
- `pub fn purges(&self) -> watch::Receiver<u64>`: a test takes it before `run`, then awaits
  `wait_for(|n| *n >= k)` to know that the k-th purge finished. This avoids sleeping on real time.
- `run(self, shutdown)`:
  1. `let started = clock.now_ms(); purge_once(&pool, started, retention, &purges).await;` — before both
     `serve` calls. Connections arriving meanwhile wait in the listen backlog: the listeners are bound in `bind` but
     `accept` starts only in `serve` (FR-RETENTION-003, purge before the first request). The startup purge counts as
     purge 1.
  2. Spawn the periodic task with `stopped.clone()`:
     ```text
     let mut last = started;
     loop {
         select! {
             _ = stopped.changed() => break,
             _ = clock.sleep_until(last + PURGE_INTERVAL_MS) => {}
         }
         let now = clock.now_ms();
         purge_once(&pool, now, retention, &purges).await;
         last = now;
     }
     ```
     The deadline comes from the previous purge's clock value, not from when the task resumes, so a test that
     advances the manual clock before the task reaches `sleep_until` still triggers the purge.
  3. After `try_join!(device, panel)` and `connections.close_all()`, await the task's `JoinHandle` (it ends on the
     dropped `stop`), then `pool.close()`.
- `purge_once` calls `retention::purge`; on `Err(e)` writes `eprintln!("atalaya-server: retention purge failed:
  {e}")`; in both cases `purges.send_modify(|n| *n += 1)`. Success writes nothing (TC-005: no error output).
- `device_router`, `panel_router`, `routers` and the route tables do not change (TS-RETENTION-008).

### `server/src/main.rs`

- `serve()` unchanged: `Config::from_env()?` fails on an invalid retention before `Server::bind`, so no listener is
  opened and the process exits `1` with `atalaya-server: ATALAYA_RETENTION_HOURS must be … got "0"`.
- `device()` reads `Config::from_lookup(|name| if name == config::RETENTION_HOURS { None } else {
  std::env::var(name).ok() })`; `cli::run` does not change and never calls `purge`.

## Data flow

Startup: env → `Config` (retention) → `Server::bind` (open + migrate, bind both) → `run`: purge(clock now) → serve
both → hourly: sleep until `last + 1 h` on the clock → purge(now). Panel reads (`/locations`, `/locations/latest`,
`/status`) and device writes (`/telemetry`) are unchanged; a purged row is simply absent. A resent client id whose
row was purged is inserted again by `ON CONFLICT (device_id, client_id) DO NOTHING` (no conflict left), as
FR-RETENTION rules require; the next purge deletes it again if still older than the retention.

## Concurrency

- `BEGIN IMMEDIATE` takes the write lock first; a concurrent `POST /telemetry` or CLI write waits on the existing
  5 s busy timeout, and vice versa. A purge that cannot get the lock fails with `database is locked`, is logged, and
  the next purge retries (FR-RETENTION-008).
- Only one task purges (startup purge finishes before the periodic task is spawned). No shared mutable state besides
  the watch channels.
- Shutdown: the periodic task observes the dropped `stop` sender; a purge in flight completes (or fails) before the
  task ends, and the pool closes after the task is joined.

## Persistence and migrations

No migration. Deletes use a full scan of `fixes`/`samples` filtered by `ts` (the existing indexes start with
`device_id`); at one device and ≤ 24 h of data the tables stay small, so an index is not worth a schema change.

Data deletion is the purpose of this change and is not reversible: on first start after the merge, every fix and
sample older than 24 h (or the configured retention) is deleted. Rollback of the code is reverting the commit; the
deleted rows can only come back from a backup of the database file. Data at risk: all location history and samples
older than the retention. An operator who wants to keep history must back up `ATALAYA_DATABASE_PATH` before
deploying, or start with a large `ATALAYA_RETENTION_HOURS`. Because it deletes data, the factory leaves the merge to
a human.

## Errors

| Situation | Behaviour |
| --- | --- |
| Invalid `ATALAYA_RETENTION_HOURS` on `serve` | `ConfigError::InvalidRetention`; exit 1; no database opened, no listener. |
| Invalid value on a device command | Ignored (hidden from the lookup). |
| Purge fails (lock, trigger, I/O) | Transaction rolled back; one stderr line with the sqlx error text; serving continues; retried at the next tick. |
| Clock before 1970 / overflow | `saturating_sub`/`saturating_add`; never panics. |

## Compatibility

- Panel and device API responses keep their shapes. The only visible change is fewer rows.
- `Config` gains a public field: in-repo struct literals of `Config` (if any in tests) must add `retention`; tests
  build it through `from_lookup`, which needs no change.
- `Server::bind`/`run` keep their signatures; `with_clock` and `purges` are additive.

## Files to change

| File | Change |
| --- | --- |
| `server/src/retention.rs` | New: `purge`, `Purged`, `Clock`, `PURGE_INTERVAL`. |
| `server/src/lib.rs` | `pub mod retention;`, `Server` fields, `with_clock`, `purges`, startup purge and periodic task in `run`. |
| `server/src/config.rs` | `RETENTION_HOURS`, `Config::retention`, `ConfigError::InvalidRetention`, parsing. |
| `server/src/main.rs` | Device commands read the configuration with the retention variable hidden. |
| `server/src/identity.rs` | Only if `now_ms` moves to `retention` (keep `pub(crate)` re-use). |
| `server/README.md` | Retention section, variable row, idempotency sentence (TS-RETENTION-009). |
| `server/tests/common/mod.rs` | Helpers: `RunningServer::start_with(database, lookup, clock)` returning also the `purges` receiver; a `Cli::start_server` variant that keeps all stderr lines; `DELETE_FAULT` trigger (`CREATE TRIGGER fail_purge BEFORE DELETE ON fixes BEGIN SELECT RAISE(ABORT, 'purge fault'); END;`) with install/remove; time constants `T`, `H`, `M`. |

## Tests

| TC | File | Level / how |
| --- | --- | --- |
| TC-001, TC-002, TC-003, TC-004, TC-005, TC-012, TC-019 | `server/tests/retention.rs` | In process: `Db::migrated`, CLI enrolment, `post` to `device_router`, `retention::purge(&pool, T, config.retention)` with `config` from `Config::from_lookup`; reads only through `panel_router` and `device_router`. |
| TC-018 | `server/tests/retention.rs` | In process, both routers, `GET`/`POST`/`DELETE` on the four paths → 404. |
| TC-006, TC-007, TC-008, TC-017 | `server/tests/retention_server.rs` | In process: `Server::bind(..).with_clock(Clock::manual(T))`, `purges()` receiver awaited with `common::DEADLINE` as a bound only; requests over TCP. TC-008 seeds the file with a first `RunningServer`, stops it, then starts the clocked one. TC-017 installs `DELETE_FAULT` through `Db::execute`. |
| TC-009, TC-014, TC-015, TC-016 | `server/tests/retention_binary.rs` | The `atalaya-server` binary via `Cli` (`HeldPorts`, `start_server`, `env`), real clock with `ts` relative to `common::now_ms()`; post-run reads through an in-process `panel_router`. |
| TC-010, TC-011, TC-013 | `server/tests/config.rs` (existing) | Unit: `Config::from_lookup`, compare `config.retention` and `ConfigError` display. |
| TC-020 | — | Review of `server/README.md`; no test code. |

TC-016 note: the fault must exist before the binary starts and must not break migrations; a `BEFORE DELETE` trigger
on `fixes` is inert for `sqlx::migrate` and for inserts.

## Refactoring

None beyond the optional move of `now_ms` into the clock (reason: one time source for the purge; scope: one function;
risk: none, same computation).

## Manual follow-ups

1. Update `ai-dev/issue-18` with current `main` (`a974667` or later) before the tests stage; the code stages cannot
   change the branch base.
2. Deployment: back up the production database before the first start with this change (see Persistence); human
   merge required because it deletes data.

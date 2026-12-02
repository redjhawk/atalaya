# Technical specification: retention of fixes and samples (7 days by default)

Functional specification: `functional.md` (this folder). Origin: issue #18 (parent #2, on top of #13); default raised
from 24 h to 168 h (7 days) by issue #80 (parent #79, decision Q7). Use cases: `docs/use-cases/retention/`. Test
cases: `docs/changes/2026-11-28-1828-issue-18-server-retencion-de-24-horas/testcases.md`, extended and partly
redefined by `docs/changes/2026-12-02-1834-issue-80-79-server-retencion-de-7-dias-por-defec/testcases.md`. Decisions:
ADR 0003 (device identity by fingerprint header on the device listener only); this feature touches no identity code.

## Change of #80

Only the value used when `ATALAYA_RETENTION_HOURS` is unset changes: `24 h` → `168 h`. Validation, the age rule, the
purge (startup, hourly, `BEGIN IMMEDIATE`), the clock and every route stay as #18 built them. The code change is one
constant in `server/src/config.rs`; the rest is tests and documentation.

| Tier | Change in #80 |
| --- | --- |
| Server configuration | Default retention 168 h (TS-RETENTION-004). |
| Server, background task | Not affected: purge schedule and code unchanged. |
| Server persistence (SQLite) | Not affected: no migration; the same `DELETE … WHERE ts < ?` with a later cutoff deletes less. |
| Server HTTP, device API and panel | Not affected: no route added or changed; readers return what is stored. |
| Server static files (`server/static/`) | Not affected: the map draws the range it asks for; more rows may be stored. |
| Server README | Default `168` (7 days) in the variable table and the retention section (TS-RETENTION-009). |
| Locator app (`apps/locator/`) | Not affected: its offline queue keeps its own 24 h drop (`locator-offline-queue`), unrelated. |
| Agent (`agent/`) | Not affected. |

No new dependency.

## Technical requirements

| ID | Requirement | FR |
| --- | --- | --- |
| TS-RETENTION-001 | `retention::purge(pool, now_ms, retention)` deletes, in one `BEGIN IMMEDIATE` transaction, every row of `fixes` and of `samples` with `ts < now_ms − retention_ms` (all devices, revoked included), and nothing else. | 001, 002 |
| TS-RETENTION-002 | `Server::run` runs one purge with the server clock and awaits it before starting either `axum::serve`. | 003, 008 |
| TS-RETENTION-003 | `Server::run` spawns a periodic task: after a purge whose clock value was `t`, the next one runs when the clock reaches `t + 1 h`. It stops at shutdown, before the pool closes. | 004 |
| TS-RETENTION-004 | `Config` has `retention: Duration`; `ATALAYA_RETENTION_HOURS` unset → **168 h** (`Duration::from_secs(168 * 3600)`, #80); otherwise one or more ASCII digits, parsed as `u32`, in `1..=87600`, else `ConfigError::InvalidRetention { value }`. | 005, 006, 007 |
| TS-RETENTION-005 | `main.rs` reads the configuration of the device commands with `ATALAYA_RETENTION_HOURS` hidden, so the CLI neither validates nor uses it, and never purges. | 007 |
| TS-RETENTION-006 | A failed purge writes one stderr line `atalaya-server: retention purge failed: <sqlx error>` and changes nothing; the server keeps serving and the periodic task keeps its schedule. | 008 |
| TS-RETENTION-007 | A `Clock` value is the purge's only time source; `Clock::manual` lets a test set and advance it, and wakes the periodic task. `Server::purges()` reports each finished purge. | 011 |
| TS-RETENTION-008 | `device_router`, `panel_router` and `routers` never purge; the route tables of `lib.rs` are unchanged. | 009 |
| TS-RETENTION-009 | `server/README.md` documents the variable with default `168` (7 days) and range `1`–`87600`, the age rule, what is deleted and kept, and when the purge runs; it says nowhere that the default is 24 hours; idempotency text says ids are known only while their row is not purged. | 010 |

## Interfaces

### `server/src/retention.rs` (unchanged by #80)

```rust
pub const PURGE_INTERVAL: Duration = Duration::from_secs(3600);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Purged { pub fixes: u64, pub samples: u64 }
pub async fn purge(pool: &SqlitePool, now_ms: i64, retention: Duration) -> Result<Purged, sqlx::Error>;
#[derive(Clone)]
pub struct Clock(/* System | Manual(Arc<watch::Sender<i64>>) */);
impl Clock {
    pub fn system() -> Self;
    pub fn manual(now_ms: i64) -> Self;
    pub fn now_ms(&self) -> i64;
    pub fn set(&self, now_ms: i64);
    pub fn advance(&self, by: Duration);
    pub async fn sleep_until(&self, deadline_ms: i64);
}
```

- `cutoff = now_ms.saturating_sub(retention_ms)`; `DELETE FROM fixes WHERE ts < ?` then `DELETE FROM samples WHERE ts
  < ?` in one transaction. `ts < cutoff` is `now − ts > retention`: equal age is kept, a future `ts` is kept.
- `devices` and `commands` are never written by the purge.

### `server/src/config.rs` (#80)

- In `fn retention`, the `None` branch returns `Duration::from_secs(DEFAULT_RETENTION_HOURS * 3600)` with a new
  `const DEFAULT_RETENTION_HOURS: u64 = 168;` next to `MAX_RETENTION_HOURS`, documented as "seven days". No other line
  of the parser changes: `Some(v)` keeps the digit check, `u32` parse and `1..=87600` range, and the error text stays
  `ATALAYA_RETENTION_HOURS must be a whole number of hours from 1 to 87600, got "<value>"`.
- The `Config::retention` doc comment does not name a default; it needs no change.

### `server/src/lib.rs`, `server/src/main.rs`

Unchanged by #80. `Server::bind` takes `config.retention`; `run` purges at startup, then every hour on the clock;
`with_clock` and `purges` serve the tests; device commands read the configuration with the variable hidden.

## Data flow

Startup: env → `Config` (retention, now 168 h when unset) → `Server::bind` → `run`: purge(clock now) → serve both →
hourly purge. Panel reads and device writes are unchanged. With the new default, a fix with `ts` up to 168 h old
stays visible in `GET /locations/{device}?from=&to=` and the map.

## Concurrency

Unchanged: `BEGIN IMMEDIATE` and the 5 s busy timeout serialise the purge with `POST /telemetry` and CLI writes; one
task purges; the periodic task ends at shutdown before the pool closes. A larger retention keeps more rows, so each
purge scans larger tables; at one device that is a few thousand rows per day, well within a full scan.

## Persistence and migrations

No migration, no schema change. The change deletes less data than before, never more: on first start after the
deploy, rows between 24 h and 168 h old are no longer deleted. Rows already purged under the 24 h default do not come
back. Rollback is reverting the commit; after a rollback the next purge deletes everything older than 24 h again
(data at risk only on rollback: the rows between 24 h and 168 h old). An operator who set
`ATALAYA_RETENTION_HOURS` explicitly sees no change.

## Errors

Unchanged.

| Situation | Behaviour |
| --- | --- |
| Invalid `ATALAYA_RETENTION_HOURS` on `serve` | `ConfigError::InvalidRetention`; exit 1; no database opened, no listener. |
| Invalid value on a device command | Ignored (hidden from the lookup). |
| Purge fails (lock, trigger, I/O) | Transaction rolled back; one stderr line; serving continues; retried at the next tick. |
| Clock before 1970 / overflow | `saturating_sub`/`saturating_add`; never panics. |

## Compatibility

- API responses keep their shapes; the panel may now return up to 7 days of fixes for a range that asks for them.
- A deployment that relies on the 24 h default and wants to keep it must set `ATALAYA_RETENTION_HOURS=24`.
- `Config` keeps its fields; `Config::from_lookup` keeps its signature.

## Files to change (#80)

| File | Change |
| --- | --- |
| `server/src/config.rs` | `DEFAULT_RETENTION_HOURS = 168`; the unset branch uses it. |
| `server/README.md` | Variable row: default `168` (7 days). Retention section: say the default is 7 days (168 hours). No `24` as default anywhere (TS-RETENTION-009). |
| `server/tests/config.rs` | TC-010 redefined: rename `tc_010_retention_defaults_to_24_hours` and expect 604800 s. |
| `server/tests/retention.rs` | TC-001, TC-002 redefined; TC-021, TC-022 new; TC-003, TC-004, TC-019 pinned to `ATALAYA_RETENTION_HOURS=24`. |
| `server/tests/retention_server.rs` | TC-006, TC-007, TC-008, TC-017 pinned to `ATALAYA_RETENTION_HOURS=24` through the `vars` of `RunningServer::start_with`. |
| `server/tests/retention_binary.rs` | TC-009 redefined (169 h and 72 h, range over 10 days and over the UTC day of `now − 72h`); TC-016 pinned to `24` through `Cli::env`. |
| `server/tests/retention_readme.rs` | TC-020 redefined: requires `168` and `87600`; refuses a variable row with default `24` and a sentence saying the default retention is 24 hours. |

No change to `server/tests/common/mod.rs` is required: `config(vars)` in `retention.rs`, `RunningServer::start_with
(…, vars, …)` and `Cli::env` already carry the pin. Time literals not yet defined in a test file (`T − 240h`,
`T − 192h`, `T − 169h`, `T − 168h`, `T − 167h`, `T − 144h`, `T − 24h1m`, `T − 23h59m`, `T + 2h`, `T + 48h`,
`T + 170h1m`) are declared as `const` in the file that uses them, with the values of the #80 test cases, or computed
from `T`, `H` and `M` of `common`.

## Tests

| TC | File | Level / how |
| --- | --- | --- |
| TC-001, TC-002, TC-021 | `server/tests/retention.rs` | In process: `config(&[])` (no variable), `post` to `device_router`, `retention::purge(&db.pool, now, config.retention)`; reads through `panel_router` only. TC-021 enrols `dev-2` as well. |
| TC-022 | `server/tests/retention.rs` | As above with `config(&[("ATALAYA_RETENTION_HOURS", "24")])`. |
| TC-003, TC-004, TC-019 | `server/tests/retention.rs` | Unchanged from #18 except the purge uses `config(&[("ATALAYA_RETENTION_HOURS", "24")])`. |
| TC-005, TC-012, TC-018 | `server/tests/retention.rs` | Unchanged. |
| TC-006, TC-007, TC-008, TC-017 | `server/tests/retention_server.rs` | Unchanged except `RunningServer::start_with(&db.path, &[("ATALAYA_RETENTION_HOURS", "24")], clock)`. |
| TC-009 | `server/tests/retention_binary.rs` | The binary via `Cli`, real clock: first flow without the variable, ages `[169, 72]` through `send_then_restart`; range over `[now − 240h, now + 1h)` → `[now − 72h]`; range over the UTC day containing `now − 72h` (`day_start = (now − 72h) − (now − 72h).rem_euclid(24h)`, `[day_start, day_start + 24h)`) → the one fix with `lat`, `lon`, `ts` as sent; status sample `ts = now − 72h`. Second flow (`2` h, ages `[3, 1]`) unchanged. |
| TC-016 | `server/tests/retention_binary.rs` | Unchanged except `cli.env("ATALAYA_RETENTION_HOURS", "24")`. |
| TC-014, TC-015 | `server/tests/retention_binary.rs` | Unchanged. |
| TC-010 | `server/tests/config.rs` | Unit: `Config::from_lookup(lookup(&[]))`, `retention == Duration::from_secs(604_800)`. |
| TC-011, TC-013 | `server/tests/config.rs` | Unchanged. |
| TC-020 | `server/tests/retention_readme.rs` | Reads `server/README.md`: contains `ATALAYA_RETENTION_HOURS`, `168` and `87600`; the table line starting with `` | `ATALAYA_RETENTION_HOURS` `` does not contain `` `24` ``; the lower-cased text contains no `24 hours` / `24-hour` default wording; it does not contain `forever`. |

`range_over_tcp` in `retention_binary.rs` reads a 48 h window today; TC-009 needs a `from`/`to` argument (or a second
helper) for the 10-day and the calendar-day windows. Feature path (`feature-path.md`): covered by TC-009's
calendar-day query on the running binary.

## Refactoring

Name the default as `DEFAULT_RETENTION_HOURS` instead of the inline `24 * 3600`. Reason: the value is now a product
decision (Q7 of #79) and the constant names it. Scope: one constant in `config.rs`. Risk: none.

## Manual follow-ups

1. `docs/OPERATIONS.md` (outside the code stages' paths): decision rule 2 of #80 asks it to say 7 days. It does not
   mention the server retention today; add to section 4 or section 3 one sentence such as "El server conserva los
   fixes y las muestras 7 días (168 h, `ATALAYA_RETENTION_HOURS`); lo anterior se purga al arrancar y cada hora."
2. Deployment (out of scope of #80): the owner decides whether the T310 keeps the new default or sets
   `ATALAYA_RETENTION_HOURS`. History purged under the old 24 h default is not recovered.

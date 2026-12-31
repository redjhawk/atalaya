# Technical specification: 30-day retention of capture bursts (issue #157)

Functional specification: `functional.md` (same folder). Origin: #157 (parent #141), blocked by #155 (burst intake,
merged: `server/src/bursts.rs`, tables `bursts` and `burst_files`) and building on #156 (burst panel) and `retention`
(`docs/specifications/retention/technical.md`). Test cases: `docs/changes/2026-12-31-1802-issue-157-141-purgar-las-capturas-del-server-a-lo/testcases.md`.
Decisions respected: ADR 0003 (identity by forwarded fingerprint, device listener only); this change touches no identity code.
Sensitive change (anti-theft captures): human review of the pull request.

## Components

| Tier | Status |
| --- | --- |
| `server`: purge (`server/src/retention.rs`) | Changed: the existing purge transaction also deletes old bursts. |
| `server`: `lib.rs`, `config.rs`, `main.rs`, HTTP routes (both listeners) | Not affected: `purge_once`, the startup purge, the hourly task, `Clock` and the log line are reused as they are; no route added (FR-BURSTRET-007). |
| `server`: persistence | Not affected: no migration, no schema change; only `DELETE` on existing tables. |
| `server`: panel pages and static files | Not affected: readers already return what is stored (`burst-panel`); a purged burst simply is not there. |
| `server`: README | Changed (FR-BURSTRET-008). |
| Android app (locator component) | Not affected: no file of it changes; it neither deletes nor learns of the purge. |
| Magisk module (agent component) | Not affected. |
| API contract | None (no API change). The whole change is inside the server component: no `contract.md`. |

No new dependency.

## Design

`retention::purge(pool, now_ms, retention)` keeps its signature and its one `BEGIN IMMEDIATE` transaction. After the
`fixes` and `samples` deletes, and before `commit`, it deletes the old bursts in the same transaction:

```rust
/// Fixed retention of capture bursts: 30 days. Not configurable.
pub const BURST_RETENTION: Duration = Duration::from_secs(30 * 24 * 3600);
```

```sql
-- burst_cutoff = now_ms.saturating_sub(millis(BURST_RETENTION))
DELETE FROM burst_files WHERE EXISTS (
    SELECT 1 FROM bursts
    WHERE bursts.device_id = burst_files.device_id
      AND bursts.id = burst_files.burst_id
      AND bursts.ts < ?);
DELETE FROM bursts WHERE ts < ?;
```

- Files go first: `burst_files` has a composite foreign key to `bursts` and foreign keys are on, so the parent row
  cannot be deleted before its children.
- `ts < cutoff` is `now − ts > 720 h`: exactly 720 h is kept, a future `ts` (negative age) is kept (FR-BURSTRET-001).
- The age is the burst's own `ts` column (device clock), not `fix_ts` and not `received_at` (rules of the functional spec).
- No `WHERE device_id`: every device, revoked ones included. The key `(device_id, id)` makes the same burst id in two
  devices be judged by each own `ts` (TC-005).
- The cutoff of the bursts is computed from `BURST_RETENTION` only; the `retention` argument (from
  `ATALAYA_RETENTION_HOURS`) feeds the `fixes` and `samples` cutoff alone (FR-BURSTRET-005). A burst's fix is in
  `bursts` (`FR-BURST-007`), so the trace retention never reaches it.
- `Purged` gains `bursts: u64` (rows of `bursts` deleted) and `burst_files: u64`. Existing tests that build
  `Purged { fixes, samples }` by literal must add the fields; they compare `fixes` and `samples` only through
  the returned struct, so the tests stage updates them (see Tests). Alternatively the new counters can stay out of the
  struct if no test needs them; the simplest version that compiles with the tests is acceptable. The decision is the
  tests stage's, provided `fixes` and `samples` keep their meaning.

### Atomicity (FR-BURSTRET-006)

One transaction covers the four deletes. An error in any of them (including the injected failure of TC-014 on
`DELETE FROM bursts`) drops `tx` without commit, which rolls back: the files of the first burst come back, so no
burst is left with part of its files. The purge also leaves `fixes` and `samples` untouched on that failure, as before
(TS-RETENTION-006 already says a failed purge changes nothing).

### Schedule and failure

Unchanged and reused: `Server::run` awaits `purge_once` before serving either listener (startup, FR-BURSTRET-004);
`purge_periodically` runs it again when the clock reaches `t + 1 h`; a failure prints one line
`atalaya-server: retention purge failed: <sqlx error>` and the server keeps serving and retries (FR-BURSTRET-006). The
message names retention, not bursts, because fixes, samples and bursts share the purge; the database error text
(from the trigger in TC-013) is in the line, which is what the functional spec requires.

### Concurrency

`BEGIN IMMEDIATE` with the 5 s busy timeout serialises the purge with burst registration and upload
(`bursts::register`/`upload`, both `BEGIN IMMEDIATE` and re-checking the burst row). An upload racing a purge either
commits before it (then the file is deleted with its burst if old) or after it, finding no burst: `404`
(FR-BURST-012; TC-011). A late-registered old burst (`ts` 31 days ago) is accepted and deleted by the next purge
(TC-010); the registration is not changed.

### Errors

| Situation | Behaviour |
| --- | --- |
| Any delete fails (lock, trigger, I/O) | Transaction rolled back; one stderr line; serving continues; retried at the next purge. |
| Clock before 1970 / overflow | `saturating_sub`; never panics; nothing is deleted when the cutoff is below every `ts`. |
| No burst over 30 days | The deletes affect 0 rows; nothing visible changes. |

### Persistence and migrations

No migration. The change deletes data that was kept until now: on the first start after the deploy, every burst
older than 30 days (and its photos and audio) is deleted and cannot be recovered (the file bytes exist only in the
database; nothing overwrites freed space, FR exclusions). Rollback is reverting the commit; deleted bursts do not come
back. Data at risk: bursts and files older than 30 days, by design. The deletion is the feature the owner asked for;
it is not a schema change, so no human merge is required by the migration rule, but the PR is reviewed by a human
(sensitive change). An operator who wants a copy takes a database backup before deploying.

### Compatibility

API responses keep their shapes. `retention::purge` keeps its signature and the `fixes`/`samples` behaviour
(TS-RETENTION-001 gains the bursts clause). `Config` is unchanged: there is no variable for the burst retention.

## Files to change

| File | Change |
| --- | --- |
| `server/src/retention.rs` | `BURST_RETENTION`; the two burst deletes inside `purge`; `Purged` counters; module doc says fixes, samples and bursts. |
| `server/README.md` | `## Retention` section: bursts older than 30 days are deleted with all their files, age from the burst `ts`, not configurable and independent of `ATALAYA_RETENTION_HOURS`, runs at startup and at most an hour apart; the variable row says it covers fixes and samples only; no sentence says that bursts are kept until the device is deleted. |
| `server/tests/burst_retention.rs` | New: TC-001 to TC-007, TC-010 to TC-012, TC-014, TC-015 (in process). |
| `server/tests/burst_retention_server.rs` | New: TC-008, TC-009, TC-013 (server in process, controlled clock). |
| `server/tests/burst_retention_binary.rs` | New: TC-018 (binary, real clock). |
| `server/tests/burst_retention_readme.rs` | New: TC-016. |
| `server/tests/retention.rs`, `server/tests/retention_*.rs` | Only if a `Purged { .. }` literal fails to compile with the new fields. |

TC-017 is review plus convention: the new files use `Clock::manual` and the fake values below; no extra file.
Not changed: `server/src/lib.rs`, `server/src/bursts.rs`, `server/src/device_deletion.rs`, `server/tests/routes.rs`
(TC-015 asserts the unchanged inventory by sending the purge-like paths; it does not edit the inventory). The helpers
of `server/tests/common/bursts.rs` (`post_burst`/`put_file`-style requests, `read_bursts`, `count_bursts`, raw-store
snapshot, fault triggers) and `common` (`Clock::manual`, `RunningServer::start_with`, `Cli`) are reused; a missing
helper is added to `server/tests/common/` (inside `tests/**`). Test files are `.rs`, so the factory regex does not lock
them; the tests stage owns them.

## Technical IDs

| ID | Content | FR |
| --- | --- | --- |
| TS-BURSTRET-001 | `retention::purge` deletes, in its transaction, `burst_files` of bursts with `ts < now_ms − BURST_RETENTION` and then those `bursts` rows, for all devices; equal age and future `ts` are kept; files first because of the composite FK. | 001, 002 |
| TS-BURSTRET-002 | The panel readers are not changed: a deleted burst is absent from the query and the page, and its files answer `404` through the existing code. | 002 |
| TS-BURSTRET-003 | The new deletes touch only `bursts` and `burst_files`; no other table is written. | 003 |
| TS-BURSTRET-004 | The purge is the existing `purge_once` (startup before serving, then hourly on the clock); no new task. | 004 |
| TS-BURSTRET-005 | `BURST_RETENTION` is a constant; `Config` and `ATALAYA_RETENTION_HOURS` do not reach the burst cutoff. | 005 |
| TS-BURSTRET-006 | One transaction for all deletes; error → rollback → no partial burst; the existing stderr line and retry. | 006 |
| TS-BURSTRET-007 | No change to `device_routes`/`panel_routes` in `lib.rs`. | 007 |
| TS-BURSTRET-008 | `server/README.md` retention section as listed above. | 008 |
| TS-BURSTRET-009 | Tests use `Clock::manual` (`T = 1768046400000`), the purge function with an explicit `now_ms`, and fake ids and bytes. | 009 |

## Test-case mapping

| TC | Test file | How |
| --- | --- | --- |
| TC-001 to TC-007 | `server/tests/burst_retention.rs` | In process: `device_router` registers bursts and uploads files; `retention::purge(&db.pool, now, config.retention)` with `now` given; reads through `panel_router` and the raw store of `common::bursts`. TC-006 snapshots the other tables before and after. TC-007 builds `config(&[("ATALAYA_RETENTION_HOURS", "24")])`, absent and `87600`. |
| TC-010, TC-011, TC-012 | `server/tests/burst_retention.rs` | As above; TC-012 also reads the captures page. |
| TC-014 | `server/tests/burst_retention.rs` | A trigger `BEFORE DELETE ON bursts` that raises on the second old burst (`WHEN old.id = ...`); the purge returns `Err`; the raw store still holds every row and byte. |
| TC-015 | `server/tests/burst_retention.rs` | Both routers in process, purge-like paths and methods `{GET, POST, PUT, DELETE}`; every status is `404` or `405`; a burst remains. `routes.rs` runs unchanged. |
| TC-008, TC-009, TC-013 | `server/tests/burst_retention_server.rs` | `RunningServer::start_with` with `Clock::manual`, over TCP on both listeners; `Server::purges()` to await each purge; the trigger of TC-013 (`BEFORE DELETE ON bursts` raising) created with the server stopped or through a second connection, and captured stderr as in the failure case of `retention_server.rs`. |
| TC-016 | `server/tests/burst_retention_readme.rs` | Reads `server/README.md`: contains `30 days`, the age-from-`ts` rule, "not configurable"/`ATALAYA_RETENTION_HOURS` independence, "at startup" and "hour"; contains no sentence that bursts are kept until the device is deleted. |
| TC-017 | the files above | Review: no `sleep` for the retention period, no `SystemTime` to decide age, fake values. |
| TC-018 | `server/tests/burst_retention_binary.rs` | The `atalaya-server` binary through `Cli`: enrol `dev-1`, register bursts with `ts = now − 31d` and `now − 29d` plus one file each, stop, start again (and again with `ATALAYA_RETENTION_HOURS=1`), query the panel. Feature path: this case. |

## Refactoring

None. The purge function grows by two statements; it does not need splitting.

## Manual follow-ups

1. `docs/OPERATIONS.md` (outside the code stages' paths): if it describes what the server retains, add one sentence:
   "El server conserva las ráfagas del modo antirrobo 30 días (fijo; se borran con sus archivos al arrancar y cada
   hora)." It does not need `ATALAYA_RETENTION_HOURS`.
2. Deployment (production device deployment, human re-entry): take a database backup before the first start with this
   version, because the first purge deletes every burst older than 30 days.

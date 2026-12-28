# Technical specification: anti-theft mode cycle

Functional specification: `functional.md` (this folder). Origin: issue #145 (part of #122). Test cases:
`docs/changes/2026-12-25-2342-issue-145-122-registrar-el-ciclo-del-modo-antirro/testcases.md` (TC-001 to TC-045).
Sensitive change (SOS-adjacent): human review required. Builds on `device-enrolment`, `telemetry-intake`
(identity), `device-deletion` (FR-DELETE-012), `retention` (`Clock`) and the lock tick (`lock::tick_periodically`),
all on `main`. ADR 0003 applies.

No prerequisite issue is missing. No new dependency. The change is inside one component, `server`, so no
`contract.md` is needed: the HTTP shapes are in `functional.md` and in the interfaces below.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | Five new routes under `/anti-theft/{device}`. |
| Server HTTP, device API | One new route `GET /anti-theft-status/{device}`, identity as telemetry. |
| Server persistence (SQLite) | One migration: two tables. |
| Server background | A periodic expiry task and an expiry pass at startup. |
| Server static files | Not affected (no page). |
| Locator app | Not affected (nothing calls the new route yet). |
| Magisk agent | Not affected. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-ANTITHEFT-001 | 001-003, 025 | Migration (below): `anti_theft_activations` with `ends_at INTEGER NOT NULL`, so an activation without end cannot be stored; a partial unique index on `device_id WHERE ended_at IS NULL` allows at most one unclosed activation per device. |
| TS-ANTITHEFT-002 | 001, 004, 007, 024 | New module `server/src/anti_theft.rs`. Every mutating route runs in one `BEGIN IMMEDIATE` transaction (as `device_deletion::delete_device`): device check, expiry of this device's due activation (activate only), state change and event insert commit together or roll back. A `sqlx::Error` is `503` via `identity::database_unavailable`. |
| TS-ANTITHEFT-003 | 001-003, 021 | `activate`: in the transaction, (1) `SELECT 1 FROM devices WHERE id = ?`; none → `commands::device_not_found()` (`404`, nothing written). (2) `expire_device(tx, device, now)` closes this device's unclosed activation whose `ends_at <= now` (TS-ANTITHEFT-007), needed so the unique index admits a new one. (3) Select the vigente one (`ended_at IS NULL AND ends_at > now`): found → `200` with it, no write. (4) Else insert activation (`started_at = now`, `ends_at = now + HOUR_MS`) and the `ACTIVATED`/`panel` event → `201`. Body and headers are never read. |
| TS-ANTITHEFT-004 | 004-006, 012 | `renew`: device check; select the vigente one; none → `409` with body `no hay activación vigente\n` and no write (a past-due unclosed one is not expired here; the job does it, so history stays as the view shows it, TS-ANTITHEFT-009); found → `UPDATE ... SET ends_at = now + HOUR_MS WHERE id = ? AND ended_at IS NULL AND ends_at > now`, insert `RENEWED`/`panel` at `now`, `200`. Exactly `now`: `ends_at = now` is not vigente. |
| TS-ANTITHEFT-005 | 007, 008, 013 | `deactivate`: as renew; found → `UPDATE ... SET ended_at = now, end_reason = 'DEACTIVATED'` (`ends_at` untouched), insert `DEACTIVATED`/`panel` at `now`, `200` with the closed activation; none → the same `409` text. |
| TS-ANTITHEFT-006 | 014-016, 021 | Panel reads: `GET /anti-theft/{device}` → `{"activation": <view or null>}`; `GET /anti-theft/{device}/history` → `{"activations": [...]}` ordered `started_at DESC, id DESC`, each with its events `ORDER BY at, id` (event id breaks ties, FR-ANTITHEFT-015, TC-027). Unknown device `404`. Reads write nothing and ignore every header. They run on one connection; a database error is `503`. Actions and reads build the response with the same `view` function (TC-024). |
| TS-ANTITHEFT-007 | 009-013, 031 | `pub async fn expire_due(pool, now) -> Result<usize, sqlx::Error>`: one `BEGIN IMMEDIATE` transaction; for every row `WHERE ended_at IS NULL AND ends_at <= now`: `UPDATE ... SET ended_at = ends_at, end_reason = 'EXPIRED'` and insert `EXPIRED`/`server` with `at = ends_at` (never `now`, so a restart or a late tick records the end). Idempotent: closed rows are never selected, so no second `EXPIRED` (TC-018). The same statements, limited to one device, are `expire_device` used by `activate`. A deactivated row has `ended_at` set and is never selected: at most one closing event (FR-013). |
| TS-ANTITHEFT-008 | 010, 011, 031 | `pub async fn tick(pool, clock)`: `expire_due(pool, clock.now_ms())`; on `Err(e)` prints `atalaya-server: anti-theft expiry failed: {e}` to stderr (one line, cause included) and returns; the transaction rolled back, so the next tick retries. `pub(crate) async fn tick_periodically(pool, clock, mut last, stopped)` copies `lock::tick_periodically`, with `EXPIRY_TICK = 30 s` (twice per minute, so the end is recorded at most 1 minute late with margin). `Server::run` calls `anti_theft::tick` once before the listeners accept (restart across the end, FR-011) and spawns the periodic task with the same `stopped` receiver, awaited at shutdown like `ticking`. A failing tick never panics or stops the task. |
| TS-ANTITHEFT-009 | 009, 014, 015, 018, 031 | Vigente-ness is computed from the clock, not from the job. `view(row, now)`: a stored unclosed row with `ends_at <= now` is shown as closed (`ended_at = ends_at`, `end_reason = "EXPIRED"`, plus a final `{EXPIRED, server, ends_at}` event if the stored events lack it). So no response shows it vigente before the job (or while the job fails, TC-019), and `GET /anti-theft/{device}` and the status route filter `ends_at > now`. After the job persists it, the view equals the stored data (no change in output). |
| TS-ANTITHEFT-010 | 017-020 | `GET /anti-theft-status/{device}` on the device router: `identity::authenticate(&state, device, &headers)` first (all five failures are the shared `unauthorized()`, so identical to telemetry, TC-030; DB failure `503`). Then `SELECT ends_at ... WHERE device_id = ? AND ended_at IS NULL AND ends_at > now` with `state.clock`. Response struct `{active: bool, ends_at: Option<i64>}` only (`ends_at` serialised as `null`, never omitted). It does not update `last_contact`, does not touch other tables, and never sends events or ids. Device id comes from the authenticated identity, so a device never sees another's state. |
| TS-ANTITHEFT-011 | 026, 027 | `lib.rs::panel_routes` adds the five routes; `device_routes` adds only `/anti-theft-status/{device}`. Because axum matches by router, the panel routes are `404` on the device listener and the status route is `404` on the panel; nothing else is needed. |
| TS-ANTITHEFT-012 | 022 | Every query is scoped by `device_id`; no query reads or writes another device's rows. |
| TS-ANTITHEFT-013 | 023 | Concurrency is the `BEGIN IMMEDIATE` write lock plus the partial unique index: the second of two `activate`s sees the first's row and returns `200` with the same `id`; renew/deactivate serialise, the later one re-reads and finds the row closed (`409`). The UPDATEs repeat the `ended_at IS NULL` guard as defence in depth. |
| TS-ANTITHEFT-014 | 028 | `device_deletion.rs::CHILD_DELETES` gains, before the `devices` delete and with events first because of the foreign key: `DELETE FROM anti_theft_events WHERE activation_id IN (SELECT id FROM anti_theft_activations WHERE device_id = ?)` and `DELETE FROM anti_theft_activations WHERE device_id = ?`; the array length goes from 8 to 10. A vigente one is deleted too. Foreign keys are enabled (`open_database`), so a missed table fails the delete instead of leaving orphans. |
| TS-ANTITHEFT-015 | 029 | `retention::purge` is not changed and does not mention the new tables (TC-041 guards it). |
| TS-ANTITHEFT-016 | 030 | `server/README.md` documents the routes with their listener, the activation object, the status object, the 1 hour rule, expiry (periodic and after restart), events with `by`, and codes `200 201 401 404 409 503` with causes, using obvious example values. |

## Interfaces

All times are Unix ms of the server clock (`PanelState.clock`, `DeviceState.clock`). `HOUR_MS = 3_600_000`.

| Route | Listener | Success | Errors |
| --- | --- | --- | --- |
| `POST /anti-theft/{device}/activate` | panel | `201` new, `200` existing vigente; body: activation | `404` unknown device (`device not found`), `503` |
| `POST /anti-theft/{device}/renew` | panel | `200` activation | `404`, `409` `no hay activación vigente`, `503` |
| `POST /anti-theft/{device}/deactivate` | panel | `200` closed activation | `404`, `409` `no hay activación vigente`, `503` |
| `GET /anti-theft/{device}` | panel | `200` `{"activation": {…} \| null}` | `404`, `503` |
| `GET /anti-theft/{device}/history` | panel | `200` `{"activations": [{…}]}` | `404`, `503` |
| `GET /anti-theft-status/{device}` | device | `200` `{"active": bool, "ends_at": int \| null}` | `401` (identical to telemetry), `503` |

Activation (exactly six fields; each event exactly `type`, `by`, `at`):

```json
{ "id": 7, "started_at": 1700000000000, "ends_at": 1700003900000, "ended_at": null, "end_reason": null,
  "events": [ { "type": "ACTIVATED", "by": "panel", "at": 1700000000000 } ] }
```

Types: `id`, `started_at`, `ends_at`: integer, `ended_at`: integer or null, `end_reason`: `"DEACTIVATED"`,
`"EXPIRED"` or null, `events`: array ordered by `at`, then insertion. Plain-text error bodies end in `\n`. A path
segment that does not decode on the panel is `404` (as `device_deletion::delete`). Compatibility: only additions.

## Persistence and migration

New file `server/migrations/20261225120000_anti_theft.sql` (later than `20261223170000_call_policy_panel.sql`, the
newest in `server/migrations/`):

```sql
CREATE TABLE anti_theft_activations (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id  TEXT NOT NULL REFERENCES devices (id),
    started_at INTEGER NOT NULL,
    ends_at    INTEGER NOT NULL,
    ended_at   INTEGER,
    end_reason TEXT CHECK (end_reason IN ('DEACTIVATED', 'EXPIRED')),
    CHECK ((ended_at IS NULL) = (end_reason IS NULL))
) STRICT;
CREATE UNIQUE INDEX anti_theft_one_open ON anti_theft_activations (device_id) WHERE ended_at IS NULL;
CREATE INDEX anti_theft_by_device ON anti_theft_activations (device_id, started_at);

CREATE TABLE anti_theft_events (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    activation_id INTEGER NOT NULL REFERENCES anti_theft_activations (id),
    type          TEXT NOT NULL CHECK (type IN ('ACTIVATED', 'RENEWED', 'DEACTIVATED', 'EXPIRED')),
    by            TEXT NOT NULL CHECK (by IN ('panel', 'server')),
    at            INTEGER NOT NULL
) STRICT;
CREATE INDEX anti_theft_events_by_activation ON anti_theft_events (activation_id, at, id);
```

AUTOINCREMENT keeps ids unique across activations of a deleted and re-enrolled device (FR-ANTITHEFT-001 `id` unique
in the server). Additive: two new tables, no existing data touched. Rollback: older binaries ignore the tables;
redeploying the previous binary is enough, and `DROP TABLE anti_theft_events; DROP TABLE anti_theft_activations;`
removes the feature's data (the only data at risk: activation history). Not a hard-to-undo change.

## Concurrency

Writes are serialised by `BEGIN IMMEDIATE` plus the 5 s busy timeout. The expiry task and a request contend for the
same lock; either order is consistent: the request's `ends_at > now` guards and the task's `ends_at <= now` select are
disjoint for one clock reading, and a renewal committed before the task sees the new `ends_at` (FR-012, TC-009). The
task reads `clock.now_ms()` per pass; a renewal at `ends_at - 1 ms` wins because the renew checks `ends_at > now`.

## Errors

| Case | Result |
| --- | --- |
| Unknown device, panel routes | `404 device not found`, nothing created (also on a path that does not decode). |
| Renew or deactivate without vigente | `409 no hay activación vigente`. |
| Device route identity failure | `401 unauthorized` (shared `identity::unauthorized`). |
| Database fault in a route | `503 database unavailable`, transaction rolled back (TC-036). |
| Database fault in the expiry | stderr line, task keeps running, retry at the next tick; the view already shows it closed. |

## Files to change

Paths from the repository root.

| File | Change |
| --- | --- |
| `server/migrations/20261225120000_anti_theft.sql` | New, TS-ANTITHEFT-001. |
| `server/src/anti_theft.rs` | New: handlers, `view`, `expire_due`, `tick`, `tick_periodically`. |
| `server/src/lib.rs` | `pub mod anti_theft;`, five panel routes, one device route, startup `tick` and the periodic task in `Server::run`. |
| `server/src/device_deletion.rs` | `CHILD_DELETES` (TS-ANTITHEFT-014). |
| `server/README.md` | TS-ANTITHEFT-016. |
| `server/tests/anti_theft.rs` | TC-001 to TC-014, TC-021 to TC-039. |
| `server/tests/anti_theft_expiry.rs` | TC-009, TC-015 to TC-020, TC-044 (routers in process; `Server::run` with a manual `Clock` for TC-016, TC-017; TC-019 injects a failing trigger on `anti_theft_events` and captures stderr by running the real binary or the tick's return path, as `retention_binary.rs` does). |
| `server/tests/anti_theft_deletion.rs` | TC-040, TC-041, TC-045. |
| `server/tests/anti_theft_feature_path.rs` | TC-043. |
| `server/tests/anti_theft_readme.rs` | TC-042, as `lock_readme.rs`. |

Test mapping by TS: TS-001 TC-001, 034, 037; TS-002 TC-036; TS-003 TC-001-005, 037; TS-004 TC-006-010; TS-005
TC-011-014; TS-006 TC-021-027; TS-007 TC-013, 015, 018, 020; TS-008 TC-016, 017, 019, 044; TS-009 TC-008, 019, 029;
TS-010 TC-028-032; TS-011 TC-038, 039; TS-012 TC-033; TS-013 TC-034, 035; TS-014 TC-040, 045; TS-015 TC-041;
TS-016 TC-042.

## Refactoring

None. `lock::tick_periodically` is copied in shape, not shared, to keep the diff small (a shared helper would touch
the lock code, an unrelated sensitive area).

## Manual follow-ups

1. The code stages may edit only `src/**` and `tests/**` (relative to `server/`), but this change also needs
   `server/migrations/20261225120000_anti_theft.sql` and `server/README.md`. A human must allow those paths or apply
   those files; `server/tests/anti_theft_readme.rs` (TC-042) fails until the README is updated.
2. Test files are not matched by the locking regex of the factory (Rust tests); lock them by convention.
3. The feature path is checked on the running server by a human; expiry in real time takes up to an hour, so it is
   covered by the controlled-clock tests.
4. Human review (SOS-adjacent): the one-hour bound (FR-ANTITHEFT-025) and listener separation.

---

# Amendment of issue #146: the `ANTI_THEFT_CHANGED` notice

Functional requirements: FR-ANTITHEFT-032 to FR-ANTITHEFT-039 (`functional.md`, "Aviso al device"). Origin: issue #146
(part of #122), owner's answer 1 of 2026-12-28 (which corrects the exclusion "commands to the device" of this file's
first version, the Tiers row "Locator app: not affected" and TS-ANTITHEFT-009's silence on commands). Test cases:
`docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/testcases.md`, server group TC-001 to
TC-015 and TC-024 to TC-026 (the numbers repeat those of #145's list; in this section "TC-n" means the #146 list).
Wire contract shared with the locator: `../locator-anti-theft-tracking/contract.md` (sections 2 and 3); the locator side
is `../locator-anti-theft-tracking/technical.md`, built against that contract only. Prerequisite #145 is on `main`.

No new dependency. No migration for this part (the `commands.type` column has no `CHECK`, `20261129190000_commands.sql`).
The change in this file is inside the `server` component.

## Tiers (amendment)

| Tier | Change |
| --- | --- |
| Server HTTP, panel | `activate`, `renew` and `deactivate` also create the command, in their transaction, and push it after the commit. Responses, status codes and bodies unchanged. |
| Server HTTP, device API | Not affected: the command travels by the existing `GET /commands/{device}`, `POST /commands/{device}/ack` and `/ws/{device}`; `GET /anti-theft-status/{device}` is unchanged. |
| Server persistence | Not affected: a row of `commands` with `type = 'ANTI_THEFT_CHANGED'`. |
| Server background | Not affected: the expiry pass and the start-up pass create no command (FR-ANTITHEFT-035). |
| Locator app | Affected, in its own change (`../locator-anti-theft-tracking/technical.md`). |
| Magisk agent | Not affected. |

## Technical requirements (amendment)

| ID | FR | Requirement |
| --- | --- | --- |
| TS-ANTITHEFT-017 | 032, 036 | `commands.rs::CommandType` gains `AntiTheftChanged`, serialised and stored as `ANTI_THEFT_CHANGED`: `ALL` becomes `[Self; 6]`, `as_str` and `parse` follow (so `Command::from_row` and the command connection read the new rows). A `Command` of this type has exactly the four fields `id`, `type`, `status`, `created_at` (`reason` stays `None`, so it is not serialised). |
| TS-ANTITHEFT-018 | 032 to 034, 037 | In `anti_theft.rs::change`, after the state change and the event insert and before `load`/`commit`, for `Activate` with a new activation (`201`), for `Renew` and for `Deactivate`: `notice(&mut tx, device, now)`. For `Activate` with an existing vigente one (`200`) nothing is called. `notice` runs `SELECT 1 FROM commands WHERE device_id = ? AND type = 'ANTI_THEFT_CHANGED' AND status = 'pending' LIMIT 1`; if there is one it returns `None`; else `INSERT INTO commands (device_id, type, status, created_at) VALUES (?, 'ANTI_THEFT_CHANGED', 'pending', ?) RETURNING id` with `created_at = now` (the panel's clock) and returns `Some(id)`. It runs in the same `BEGIN IMMEDIATE` transaction as the activation and the event, so both or neither commit (a database error is `503` with nothing written, FR-ANTITHEFT-037), and concurrent actions of one device serialise on the write lock: at most one `pending` exists. |
| TS-ANTITHEFT-019 | 036 | `Outcome::Done` carries `(StatusCode, Activation, Option<i64>)`. In `act`, after `change` returned and the transaction committed, when the id is `Some`: `state.connections.deliver(&device, id).await` (as `commands::refresh` and `call_policy::change`; its result is ignored). With the connection open the command is sent over it in less than 1 s and becomes `sent`; without it, it stays `pending` and is delivered when the connection opens or in `GET /commands/{device}`. The body of the action is the activation view, unchanged (no command in it). |
| TS-ANTITHEFT-020 | 035 | No other code path creates the command: `expire_rows`, `expire_due`, `tick`, the startup pass, `show`, `history`, `device_status` and every rejected outcome (`NoDevice`, `NoActive`, `Err`) do not call `notice`. Nothing is added to `view`. |
| TS-ANTITHEFT-021 | 038 | The `pending` look-ups of the other commands are unchanged and filter by type (`commands.rs::request_location`, `call_policy.rs::has_pending_update`), so an `ANTI_THEFT_CHANGED` never blocks nor satisfies them, and `notice` ignores their rows. Deletion is unchanged: `device_deletion.rs` already deletes every `commands` row of the device (FR-ANTITHEFT-028, FR-DELETE). Rows are per `device_id`; the transaction touches only that device. |
| TS-ANTITHEFT-022 | 039 | `server/README.md` documents `ANTI_THEFT_CHANGED`: created by activate (new activation, `201`), renew and deactivate; not by the `200` activate, a rejected request, a read, the device's query or the expiry (also the one at start); not created while one is `pending`; four fields; the device then reads `GET /anti-theft-status/{device}`; delivered by the connection, the handshake and `GET /commands/{device}`; acked like any command. The command table of the README lists the new type. |

## Interfaces (amendment)

No new route, field or status code. The panel routes keep their codes (`201`, `200`, `404`, `409`, `503`). The device
sees one more command type; its shape, delivery and ack are in `contract.md` (sections 2 and 3). A `409` or `404` of a
panel action creates no command, and the `503` leaves no event and no command.

## Persistence (amendment)

Only rows in the existing `commands` table (`id`, `device_id`, `type`, `status`, `created_at`, `acked_at`). Not affected:
the migration, retention (`commands` are not purged), deletion. Data at risk: none.

## Concurrency (amendment)

`BEGIN IMMEDIATE` already serialises the actions; the `pending` look-up and the insert are inside it, so ten concurrent
activates plus five renewals leave one activation, one `ACTIVATED` and one `pending` command (TC-006). The push happens
after the commit, outside the lock, as the other commands do; two pushes cannot send one command twice because
`Connections::deliver` moves it `pending` → `sent` once (FR-WS-008).

## Errors (amendment)

| Case | Result |
| --- | --- |
| Database fault while inserting the command | `503 database unavailable`, the activation change and its event rolled back (TC-007). |
| Push fails (no connection, connection closing) | The command stays `pending`; the response is unchanged. |
| A `pending` command exists | No second one; the response is unchanged. |

## Files to change (amendment)

Paths from the repository root.

| File | Change |
| --- | --- |
| `server/src/commands.rs` | `CommandType::AntiTheftChanged` (TS-ANTITHEFT-017). |
| `server/src/anti_theft.rs` | `notice`, `Outcome::Done` with the command id, push in `act` (TS-ANTITHEFT-018, -019); module comment. |
| `server/README.md` | TS-ANTITHEFT-022 (and `anti_theft` of `../tracking-status/technical.md`). |
| `server/tests/anti_theft_notice.rs` (new) | TC-001 to TC-014 (routers in process, controlled `Clock`, temporary SQLite; TC-007 breaks the `commands` table with a trigger that raises on insert; TC-011 and TC-012 use the in-process WebSocket client of `ws_delivery.rs`; TC-006 runs 15 concurrent requests as `anti_theft.rs` does). |
| `server/tests/anti_theft_notice_expiry.rs` (new) | TC-008 (rejections, reads), TC-009, TC-010 (controlled clock, restart over the same database). |
| `server/tests/anti_theft_notice_readme.rs` (new) | TC-015 and TC-020, as `anti_theft_readme.rs`. |
| `server/tests/anti_theft_notice_feature_path.rs` (new) | TC-023 to TC-026: the three parts of `feature-path.md` over both routers in process (activate, device lists, status, ack, batch with four fixes and a sample, panel reads; renew; deactivate). |

Test mapping by TS: TS-ANTITHEFT-017 TC-001, TC-012; TS-ANTITHEFT-018 TC-001 to TC-007, TC-024 to TC-026;
TS-ANTITHEFT-019 TC-011, TC-012; TS-ANTITHEFT-020 TC-008, TC-009, TC-010; TS-ANTITHEFT-021 TC-013, TC-014;
TS-ANTITHEFT-022 TC-015.

Existing tests that assume "no commands after an anti-theft action" (`anti_theft.rs`, `anti_theft_feature_path.rs`,
`anti_theft_deletion.rs`: the command table counts) must be updated by the tests stage; the table of `commands` in
`server/tests/commands.rs` listing the types too. They are not locked.

## Refactoring

None. `notice` is a small private function in `anti_theft.rs`; `call_policy.rs` keeps its own check (a shared helper
would touch the call-policy code, unrelated and sensitive).

## Manual follow-ups (amendment)

1. `server/README.md` is outside `src/**` and `tests/**`: a human must allow it or apply it; `anti_theft_notice_readme.rs`
   (TC-015, TC-020) fails until then.
2. Human review (SOS-adjacent): the atomicity of the action and its command, and that expiry never notifies.

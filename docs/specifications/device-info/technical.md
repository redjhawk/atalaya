# Technical specification: device information in the anti-theft mode

Functional specification: `functional.md` (this folder, `FR-DEVINFO-001` to `FR-DEVINFO-040`). Origin: issue #204 (part of
#143). Test cases: `docs/changes/2026-12-31-0844-issue-204-143-pedir-y-mostrar-la-informacion-del/testcases.md`
(TC-001 to TC-067). **Sensitive change** (adjacent to the anti-theft mode, a new device-facing command, IMEI and SIM
data): human review required. Scope check (`SCOPE.md`): inside "telemetría de estado" and "modo antirrobo"; no capture,
no SMS, no call, no contact data; the device answers only when the server asks.

Prerequisite: #145 (`anti-theft-mode`) is on `main`. No other issue is missing; this change does not use the alarm
tables or `alarm_id` of #199 (a separate, unmerged change). No new dependency: `axum`, `serde`, `serde_json` and `sqlx`
are already in `server/Cargo.toml`. The phone's answer is the next use case of #143, so tests simulate the device (ack
over `POST /commands/{device}/ack` or the command WebSocket, reply over the device API).

One component, `server`. The only device-facing shapes are the new command (`request_id`) and the reply route; both are
written completely in `contract.md` (this folder); the locator change of the next use case builds against it. Only the
`server` component is changed here.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | Three routes: `POST /anti-theft/{device}/device-info/request`, `GET /anti-theft/{device}/device-info`, `GET /anti-theft/{device}/device-info/replies`. |
| Server HTTP, device API | One route `POST /device-info/{device}/replies`; one command type `REQUEST_DEVICE_INFO`. |
| Server persistence (SQLite) | One migration: two tables and one column on `commands`. |
| Server background | Not affected: nothing expires (FR-DEVINFO-011); the expiry pass creates no request. |
| Server static files | Block «Información del device» in `anti_theft.{html,js,css}`. |
| Locator app, Magisk agent | Not affected: the phone side is the next use case of #143. An installed locator that gets the unknown command acks `error` (see Compatibility). |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-DEVINFO-001 | 001, 002, 003, 024, 025, 027 | New module `server/src/device_info.rs`. `struct Request` (serde, exactly `id`, `status`, `requested_by`, `requested_at`, `ended_at`) and `struct Reply` (exactly `id`, `request_id`, `activation_id`, `received_at`, `battery {level, charging}`, `network {type, generation}`, `operator`, `sim {inserted, iccid, number}`, `imei`; every `Option` serialised as `null`, never skipped; `network.type` is the JSON key `type`). Loaded by `load_request(conn, id)`, `current_request(conn, device)` (`ORDER BY requested_at DESC, id DESC LIMIT 1`), `reply_for(conn, request_id)` and `last_reply(conn, device)` (`ORDER BY received_at DESC, id DESC LIMIT 1`). The `Activation` struct of `anti_theft.rs` is not touched. |
| TS-DEVINFO-002 | 004, 007, 008, 009, 010, 013 | `pub(crate) async fn ensure_request(conn, device, requested_by, now) -> Result<Ensured, sqlx::Error>` with `enum Ensured { Created { request: Request, command: i64 }, Existing(Request) }`. Runs inside the caller's `BEGIN IMMEDIATE`: if `current_request` is `pending` → `Existing`; else `INSERT INTO device_info_requests (device_id, status, requested_by, requested_at) VALUES (?, 'pending', ?, ?) RETURNING id` and `INSERT INTO commands (device_id, type, request_id, status, created_at) VALUES (?, 'REQUEST_DEVICE_INFO', ?, 'pending', ?) RETURNING id`, both with `now`. A partial unique index (below) makes a second `pending` per device impossible even without the lock. |
| TS-DEVINFO-003 | 007–010, 028, 030, 031 | Panel `request(State<PanelState>, Path)`: `now = state.clock.now_ms()`; undecodable path → `device_not_found()`; one `BEGIN IMMEDIATE`: `anti_theft::device_exists` (no → `404`, nothing written); `anti_theft::vigente(conn, device, now)` (none → `409` with text `el modo antirrobo no está activo\n`, nothing written, checked before the pending look-up, FR-008); `ensure_request(.., "panel", now)`; commit. `Created` → `201` with the request, then after the commit `state.connections.deliver(&device, command)` (result ignored, delivery never changes the answer); `Existing` → `200`. Body and headers are never read. A `sqlx::Error` is `503` via `identity::database_unavailable`. |
| TS-DEVINFO-004 | 004, 005, 006, 022 | In `anti_theft.rs::change`, in the `(Action::Activate, None)` arm (the new activation, `201`), after `insert_event` and before `load`: `device_info::ensure_request(&mut tx, device, "server", now)`; the command id of `Created` is added to the commands `Outcome::Done` carries, so `deliver` pushes it after the commit (currently `[Option<i64>; 2]` becomes `[Option<i64>; 3]`; if #199 changed it to `Vec<i64>` first, push into the vector). Same transaction as the activation and its event: any error rolls back all, so the answer is `503` with no activation, request or command (FR-006). `Existing` (a request already `pending`) creates nothing. The `200` activate, renew, deactivate, `expire_rows`, `expire_due`, `tick`, reads and rejected paths do not call it. Both the panel `activate` and `device_activate` go through `change`, so FR-004's device activation is covered. |
| TS-DEVINFO-005 | 011, 012, 014, 015 | Nothing expires or changes a pending request: no code path other than TS-006, TS-007 and TS-008 updates `device_info_requests`. `anti_theft::change` (deactivate), `expire_rows` and `retention::purge` do not mention it. The command is a normal `commands` row: delivery (`commands::deliver`, `command_connection::try_send_command`, `flush_pending`, `GET /commands`) is unchanged and keeps working after the mode ends and after a restart. The look-ups of the other commands filter by `type` (`commands::request_location`, `call_policy::has_pending_update`, `anti_theft::notice`, `anti_theft_alerts`), so `REQUEST_DEVICE_INFO` never blocks or satisfies them. Rows carry `device_id`; the command is created for the request's device only. |
| TS-DEVINFO-006 | 013 | `commands.rs`: `CommandType::RequestDeviceInfo` (`REQUEST_DEVICE_INFO`; `ALL` grows by one; `as_str`, `parse`). `Command` gains `request_id: Option<i64>` with `#[serde(skip_serializing_if = "Option::is_none")]`, declared after `reason`, so the JSON fields are `id, type, request_id, status, created_at` for this type and unchanged for every other. `Command::from_row` reads the `request_id` column (`try_get`), so every `SELECT`/`RETURNING` that feeds it lists it: `commands.rs` (`request_location` select, `deliver` `RETURNING`, `apply_ack` select), `command_connection.rs::try_send_command` `RETURNING`, `lock.rs::pending_lock` and `lock.rs` line ~696 (`LastCommand`) selects. Struct literals (`commands.rs::request_location`, `lock.rs::insert_command`) set `request_id: None`. |
| TS-DEVINFO-007 | 021 | `commands::apply_ack`, after the `UPDATE commands` and before `commit`, when `target == CommandStatus::Error` and `command.request_id` is `Some`: `device_info::apply_ack_error(&mut tx, request_id, now)` = `UPDATE device_info_requests SET status = 'error', ended_at = ? WHERE id = ? AND status = 'pending'` (an `answered` or `error` request never changes). The ack `ok` does nothing to the request. The ack and the request change commit together (FR-030); the `Unchanged`, `Conflict` and `NotFound` outcomes are untouched. The WebSocket ack uses the same `apply_ack`. |
| TS-DEVINFO-008 | 016–020 | Device `post_reply(State<DeviceState>, Path, HeaderMap, Body)` on the device router: `identity::authenticate` first (shared `401`, no `last_contact` write); then `axum::body::to_bytes(body, 64 KiB)`; the bytes are parsed with `serde_json::from_slice::<serde_json::Value>`, and the validation is by hand over the `Value` (not a derived struct: serde would accept arrays for structs and nested objects). Any failure → `400` text `invalid reply\n`: not JSON or too large; not an object (also `battery`, `network`, `sim` present but neither an object nor `null`); `request_id` not an integer (`as_i64`, so `1.5`, `"9"`, `9.0`, `null` fail) or `< 1`; `level` not an integer in 0..=100; `charging`, `inserted` not boolean; `type` not `wifi`/`mobile`; `generation` not `2G`/`3G`/`4G`/`5G`; `generation` non-null with `type` not `mobile`; `operator`, `iccid`, `number`, `imei` not a string of 1..=limit **characters** (`chars().count()`; 64 for `operator`, 32 for the others); `iccid` or `number` non-null with `inserted == false`. `null` and absent are the same. Unknown fields are ignored. Validation runs before any look-up (FR-020). |
| TS-DEVINFO-009 | 016, 017, 018, 020, 023, 030 | After validation, one `BEGIN IMMEDIATE`: `still_enrolled` (no → `401` `unauthorized()`); `SELECT ... FROM device_info_requests WHERE id = ? AND device_id = ?` — none, or another device's → `404` text `request not found\n` (one code path, identical bodies). `answered` → `200` with `reply_for(request)` and no write. `error` → `409` `status conflict\n`. `pending` → `activation_id = anti_theft::vigente(conn, device, now).map(id)` (`now = state.clock.now_ms()`, the request time); `INSERT INTO device_info_replies (...) RETURNING id`; `UPDATE device_info_requests SET status = 'answered', ended_at = now WHERE id = ? AND status = 'pending'`; `DELETE FROM commands WHERE request_id = ? AND status = 'pending'` (an undelivered command is void, its ack gets `404`, as FR-LOCK-039 / FR-ALARM); commit; `201` with the reply. A command already `sent` stays, and its later ack follows the ack rules without touching the request (TS-007 only changes `pending`). `devices.last_contact`, status, samples and fixes are never written (FR-023). A `sqlx::Error` is `503`, rolled back: no reply without its `answered`, and the reverse. |
| TS-DEVINFO-010 | 024, 025, 026, 028, 030 | Panel `show(State<PanelState>, Path)` → `{"request": <current_request or null>, "reply": <last_reply or null>}` and `replies(...)` → `{"replies": [...]}` ordered `received_at DESC, id DESC`. Both: `device_exists` first (no → `404 device not found`); read on one acquired connection; headers ignored; nothing written; `503` on a database error. Replies are read with the same `Reply` loader as the device route, so the query equals the route response (FR-026). |
| TS-DEVINFO-011 | 031, 032 | `lib.rs::panel_routes` adds `/anti-theft/{device}/device-info/request` (post), `/anti-theft/{device}/device-info` (get) and `/anti-theft/{device}/device-info/replies` (get); `device_routes` adds only `post("/device-info/{device}/replies", device_info::post_reply)`. Axum matches by router, so each is `404` on the other listener, with or without the header. |
| TS-DEVINFO-012 | 029 | Every query is scoped by `device_id`; the reply route also checks `device_id` on the request. |
| TS-DEVINFO-013 | 033 | `device_deletion.rs::CHILD_DELETES` gains, before the `anti_theft_activations` delete (replies reference activations) and replies first because of the foreign key: `DELETE FROM device_info_replies WHERE device_id = ?` and `DELETE FROM device_info_requests WHERE device_id = ?`; the array length grows by two. `commands` rows are already deleted by the existing statement. `retention::purge` is not changed (TC-053 guards it). |
| TS-DEVINFO-014 | 034–038 | `anti_theft.html/js/css` get block `#device-info` «Información del device» (outside `src`, see follow-ups). `anti_theft.js`: `loadDeviceInfo()` reads `GET base + '/device-info'` with the existing `read()`; it is an independent load (as `loadAlerts`): a failure shows «No se pudo cargar la información del device» in its own status line and touches nothing else, and the next successful load clears it. The button `#device-info-request` «Pedir información» is hidden unless the last rendered mode state was active (`renderState` records `modeActive`; the block re-renders after each `loadState`). A click disables it (and ignores further clicks) until the `POST base + '/device-info/request'` ends; `200`/`201` → render the returned request with the already shown reply; `409` → show its response text; `404` → `setUnknown()`; other failure or exception → «No se pudo pedir la información»; the shown state is unchanged on failures. Text from pure functions `requestText(request)` (`null` «Información: sin pedir», `pending` «Información: pendiente», `answered` «Información: recibida», `error` «Información: el device no pudo darla») and `replyLines(reply)` (FR-036: «Sin información recibida», or «Recibida el dd/mm/aaaa a las hh:mm:ss» in the browser zone and one line per datum with «no disponible» for `null`; `sim.inserted` true/false → «SIM: insertada»/«SIM: no insertada»). Everything is set with `textContent` (never `innerHTML`). `loadDeviceInfo` joins the `Promise.all` of `refresh()` (10 s visible-tab poll) and of `act()` after a successful action and of the first load. The block is laid out in one column that fits 360 px without horizontal scroll. |
| TS-DEVINFO-015 | 039, 040 | `server/README.md` section «Información del device»: when a request is created (activation, `Pedir información`), no expiry, no duplicate while `pending`, the states, `REQUEST_DEVICE_INFO` with `request_id`, the reply route with its fields and rules, the stored reply with `activation_id`, the three panel routes with their listener, no SMS/call, codes `200 201 400 401 404 409 503` with causes. Values: `dev-a`, `fp-a`, IMEI `000000000000000`, ICCID `8900000000000000000`, number `+15555550101`, time `1700000000000`. |

## Interfaces

All times are Unix ms of the server clock (`PanelState.clock`, `DeviceState.clock`). Plain-text error bodies end in `\n`.

| Route | Listener | Success | Errors |
| --- | --- | --- | --- |
| `POST /anti-theft/{device}/device-info/request` | panel | `201` request (new) / `200` request (already `pending`) | `409` `el modo antirrobo no está activo`, `404 device not found`, `503` |
| `GET /anti-theft/{device}/device-info` | panel | `200` `{"request": {…} \| null, "reply": {…} \| null}` | `404`, `503` |
| `GET /anti-theft/{device}/device-info/replies` | panel | `200` `{"replies": [{…}]}` | `404`, `503` |
| `POST /device-info/{device}/replies` | device | `201` reply (stored) / `200` reply (already answered) | `400 invalid reply`, `401` (identical to telemetry), `404 request not found`, `409 status conflict`, `503` |

Examples (all fake):

```text
POST /anti-theft/dev-a/activate (panel, clock 1700000000000)   -> 201 activation
GET  /anti-theft/dev-a/device-info
  -> {"request":{"id":9,"status":"pending","requested_by":"server","requested_at":1700000000000,"ended_at":null},"reply":null}
GET  /commands/dev-a (fp-a)
  -> {"commands":[...,{"id":12,"type":"REQUEST_DEVICE_INFO","request_id":9,"status":"sent","created_at":1700000000000}]}
POST /device-info/dev-a/replies (fp-a) at 1700000060000
  {"request_id":9,"battery":{"level":57,"charging":true},"network":{"type":"mobile","generation":"4G"},
   "operator":"Operador de ejemplo","sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},
   "imei":"000000000000000"}
  -> 201 {"id":4,"request_id":9,"activation_id":7,"received_at":1700000060000,"battery":{"level":57,"charging":true},
          "network":{"type":"mobile","generation":"4G"},"operator":"Operador de ejemplo",
          "sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},"imei":"000000000000000"}
POST /device-info/dev-a/replies {"request_id":9}  -> 200, the stored reply above (first wins)
POST /device-info/dev-a/replies {"request_id":9,"battery":{"level":101}}  -> 400 invalid reply
POST /device-info/dev-a/replies {"request_id":99999}  -> 404 request not found
POST /anti-theft/dev-a/device-info/request (mode inactive)  -> 409
```

Compatibility: only additions. The activation object keeps its six fields (FR-027); the JSON of every other command is
unchanged (`request_id` is skipped when absent). An old locator that receives `REQUEST_DEVICE_INFO` acks `error`, which
leaves the request `error` (the panel shows «el device no pudo darla» and can ask again): harmless until the phone side
ships. Retried replies are idempotent (`200`, first wins).

## Persistence and migration

New file `server/migrations/20261231100000_device_info.sql` (later than `20261228140000_anti_theft_alerts.sql`, the
newest in `server/migrations/`, and later than the `20261231090000` of the unmerged #199, so the order holds in either
merge order):

```sql
CREATE TABLE device_info_requests (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id    TEXT NOT NULL REFERENCES devices (id),
    status       TEXT NOT NULL CHECK (status IN ('pending', 'answered', 'error')),
    requested_by TEXT NOT NULL CHECK (requested_by IN ('server', 'panel')),
    requested_at INTEGER NOT NULL,
    ended_at     INTEGER,
    CHECK ((status = 'pending') = (ended_at IS NULL))
) STRICT;
CREATE UNIQUE INDEX device_info_one_pending ON device_info_requests (device_id) WHERE status = 'pending';
CREATE INDEX device_info_requests_by_device ON device_info_requests (device_id, requested_at, id);

CREATE TABLE device_info_replies (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    request_id         INTEGER NOT NULL UNIQUE REFERENCES device_info_requests (id),
    device_id          TEXT NOT NULL REFERENCES devices (id),
    activation_id      INTEGER REFERENCES anti_theft_activations (id),
    received_at        INTEGER NOT NULL,
    battery_level      INTEGER CHECK (battery_level BETWEEN 0 AND 100),
    battery_charging   INTEGER CHECK (battery_charging IN (0, 1)),
    network_type       TEXT CHECK (network_type IN ('wifi', 'mobile')),
    network_generation TEXT CHECK (network_generation IN ('2G', '3G', '4G', '5G')),
    operator           TEXT,
    sim_inserted       INTEGER CHECK (sim_inserted IN (0, 1)),
    sim_iccid          TEXT,
    sim_number         TEXT,
    imei               TEXT
) STRICT;
CREATE INDEX device_info_replies_by_device ON device_info_replies (device_id, received_at, id);

ALTER TABLE commands ADD COLUMN request_id INTEGER;   -- REQUEST_DEVICE_INFO only
```

`commands.request_id` has no foreign key on purpose: commands are deleted by device deletion and by annulment (the reply).
The unique `request_id` of the replies is the second guard of "one reply per request". AUTOINCREMENT keeps ids unique
across a deleted and re-enrolled device. Additive: no existing data is touched. Rollback: older binaries ignore the
tables and the column, but a stored `REQUEST_DEVICE_INFO` row is unknown to an old `Command::from_row` and makes its
command routes fail, so roll back only with `DELETE FROM commands WHERE type = 'REQUEST_DEVICE_INFO'; DROP TABLE
device_info_replies; DROP TABLE device_info_requests;` (the column can stay). Data at risk: the stored device
information (battery, SIM, IMEI, ICCID, number) and its history. Not hard to undo; sensitive because of the personal
data, which the retention purge never removes (FR-033) and only device deletion does.

## Concurrency

Every write is `BEGIN IMMEDIATE`: the panel request, the activation (which now also creates the request), the reply and
the ack. Two requests, or a request and an activation, serialise on the write lock; the second sees the first's
`pending` and returns it (`200`, or no new command on an activation), so at most one `pending` request and one new
command exist (FR-010); the partial unique index enforces it as defence in depth. A reply and an ack of the same request
serialise: the reply voids a `pending` command or leaves a `sent` one; an `error` ack that wins first makes the reply
`409`, and a reply that wins first makes the `error` ack leave the request `answered` (`WHERE status = 'pending'`). The
push after the commit moves the command `pending` → `sent` once (`Connections::deliver`, FR-WS-008). Annulment deletes
`commands` rows and `commands` has no `AUTOINCREMENT` (as `LOCK`): a later command may reuse a freed id and a stale ack
of the old id could hit it; accepted as for `LOCK`.

## Errors

| Case | Result |
| --- | --- |
| Unknown device, panel routes | `404 device not found`, nothing created (also for a path that does not decode). |
| Request with no vigente activation | `409` `el modo antirrobo no está activo`, nothing created (checked before the pending look-up). |
| Reply with an invalid body | `400 invalid reply`, nothing changed (before the request look-up). |
| Reply to an unknown or foreign request | `404 request not found`, identical bodies. |
| Reply to a request in `error` | `409 status conflict`. |
| Identity failure on the reply route | `401`, identical to telemetry, before the body is read. |
| Database failure | `503 database unavailable`, transaction rolled back; the activation, the request and its command are all or nothing. |

## Files to change

Paths from the repository root; the code stages may edit only `server/src/**` and `server/tests/**`.

| File | Change |
| --- | --- |
| `server/src/device_info.rs` | New: TS-001 to TS-003, TS-007 (`apply_ack_error`), TS-008 to TS-010. |
| `server/src/commands.rs` | `RequestDeviceInfo`, `request_id`, selects list the column, hook in `apply_ack` (TS-006, TS-007). |
| `server/src/command_connection.rs` | `try_send_command` `RETURNING` lists `request_id`. |
| `server/src/lock.rs` | `pending_lock` and `LastCommand` selects list `request_id`; `insert_command` builds `request_id: None`. |
| `server/src/anti_theft.rs` | `change` calls `device_info::ensure_request` on a new activation; `Outcome::Done` carries the extra command (TS-004). |
| `server/src/lib.rs` | `pub mod device_info;`, three panel routes, one device route. |
| `server/src/device_deletion.rs` | `CHILD_DELETES` (TS-013). |
| `server/migrations/20261231100000_device_info.sql` | New (manual follow-up 1). |
| `server/static/anti_theft.html`, `anti_theft.js`, `anti_theft.css` | Block «Información del device» (manual follow-up 1). |
| `server/README.md` | TS-015 (manual follow-up 1). |

## Test files that implement each TC

All in `server/tests/` (routers in process, controlled `Clock`, temporary SQLite; browser tests through
`tests/browser/mod.rs` as `anti_theft_alert_browser.rs` does). New helper `common/device_info.rs` (activate, request,
simulated device ack and reply, reads) next to `common/anti_theft.rs`.

| File | TCs |
| --- | --- |
| `device_info_shapes.rs` | TC-001 to TC-005 |
| `device_info_activation.rs` | TC-006 to TC-011 (TC-011 breaks `device_info_requests`/`commands` with a trigger that raises on insert) |
| `device_info_request.rs` | TC-012 to TC-019 (TC-018, TC-019 with concurrent requests, repeated) |
| `device_info_pending.rs` | TC-020 to TC-025 (TC-021 restarts the server over the same file; TC-023 uses the in-process WebSocket client of `ws_delivery.rs`) |
| `device_info_reply.rs` | TC-026 to TC-035 |
| `device_info_ack.rs` | TC-036 to TC-038 |
| `device_info_no_alerts.rs` | TC-039, TC-040 |
| `device_info_queries.rs` | TC-041 to TC-046 |
| `device_info_devices.rs` | TC-047 to TC-053 (TC-049 one trigger per write step; TC-052 with `device_deletion`; TC-053 with the retention purge) |
| `device_info_browser.rs` | TC-054 to TC-061, TC-065 |
| `device_info_feature_path.rs` | TC-062 to TC-064 |
| `device_info_readme.rs` | TC-066, TC-067 (as `anti_theft_readme.rs`) |

Test mapping by TS: TS-001 TC-001–005, 041–046; TS-002 TC-006–009, 012, 013, 018; TS-003 TC-012–019, 047, 064; TS-004
TC-006–011, 019; TS-005 TC-020–025, 053; TS-006 TC-006, 023, 024, 025; TS-007 TC-036–038, 049; TS-008 TC-005, 032–035,
064; TS-009 TC-002–004, 026–031, 049, 062, 063; TS-010 TC-041–047, 050; TS-011 TC-050, 051, 064; TS-012 TC-048;
TS-013 TC-052, 053; TS-014 TC-054–061, 065; TS-015 TC-066, 067. Spread over TC-039, 040 (no alerts, no contact change):
TS-004, TS-009.

Existing tests that count commands after an activation (`anti_theft.rs`, `anti_theft_notice*.rs`,
`anti_theft_alert_*.rs`, `anti_theft_deletion.rs`, `anti_theft_feature_path.rs`, `commands.rs` type table) must be
updated by the tests stage to include the one `REQUEST_DEVICE_INFO` an activation now creates. They are not locked.

## Refactoring

None beyond what the feature needs: `Command` gains one optional field (every command select lists the column; risk: a
select that forgets it fails at run time, covered by the existing command, lock and WebSocket tests), and
`Outcome::Done` carries one more command. `anti_theft::notice` and `call_policy` keep their own checks.

## Manual follow-ups

1. The code stages may edit only `src/**` and `tests/**` of the component. This change also needs, outside them: the
   migration `server/migrations/20261231100000_device_info.sql`, `server/static/anti_theft.{html,js,css}` and
   `server/README.md`. A human must allow those paths or apply them; every test that needs the tables, the browser tests
   (TC-054 to TC-061, TC-065) and the README test (TC-066) fail until then.
2. Schema change with new tables holding personal data (IMEI, ICCID, number): review the migration (additive, rollback
   above) before deploying.
3. Human review is required (anti-theft mode, a new device command, SOS-adjacent). The device side is the next use case
   of #143; until then an installed locator acks `error` to `REQUEST_DEVICE_INFO`.
4. If #199 merges first, `Command` and `Outcome::Done` change there too (`alarm_id`, `Vec<i64>`): whichever is built
   second merges both fields and the extra select column; the migrations do not conflict (different columns and tables).
5. Rust test files are not in the factory's lock regex; they are locked by convention.

# Technical specification: anti-theft alarm (sound and stop from the panel)

Functional specification: `functional.md` (this folder, `FR-ALARM-001` to `FR-ALARM-049`). Origin: issue #199 (part of
#142). Test cases: `docs/changes/2026-12-31-0827-issue-199-142-hacer-sonar-y-parar-la-alarma-desde/testcases.md`
(TC-001 to TC-054; in the tables, `FR-nnn` is `FR-ALARM-nnn`). **Sensitive change** (adjacent to the SOS and to the
anti-theft mode, new device-facing commands): human review required. Scope check (`SCOPE.md`): inside "modo antirrobo";
no capture, no SMS, no call, no contact data; every alarm is recorded in the mode's history.

Prerequisite: #145 (`anti-theft-mode`) and #151 (`anti-theft-alerts`) are on `main`. No other issue is missing. No new
dependency: `axum`, `serde`, `serde_json`, `sqlx` are already in `server/Cargo.toml`. The siren on the phone is a later
use case, so the device is simulated by the tests (ack over `POST /commands/{device}/ack` or the command WebSocket, and
reports over the device API).

One component, `server`; no other component changes in this issue. The device-facing shapes (commands, report body and
answers) are written completely in `contract.md` (this folder) for the later locator and agent changes to build against.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | Four routes: `POST /anti-theft/{device}/alarm/sound`, `POST .../alarm/stop`, `GET /anti-theft/{device}/alarm`, `GET .../alarms`. |
| Server HTTP, device API | One route: `POST /anti-theft-alarm/{device}/reports`; two commands `SOUND_ALARM`, `STOP_ALARM`. |
| Server persistence (SQLite) | One migration: two tables and one column on `commands`. |
| Server background | The existing expiry pass also expires undelivered sound orders and, on closing an activation, handles its alarm. |
| Server static files | Block «Alarma» in `anti_theft.{html,js,css}`. |
| Locator app, Magisk agent | not affected: the siren and the device side are the next use case of #142. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-ALARM-001 | 001, 034–037 | New module `server/src/anti_theft_alarm.rs`. `struct Alarm` (serde, field order as FR-001): `id`, `activation_id`, `status` (`pending`/`ringing`/`stopped`/`error`), `requested_by`, `requested_at`, `started_at`, `ends_at` (computed `started_at + 900_000`), `ended_at`, `stop_reason`, `stop_request: Option<{by, at, status}>`, `pin_failures: Vec<{at}>`. One `load(conn, id)` and one `current(conn, device)` (`ORDER BY requested_at DESC, id DESC LIMIT 1`) build it; `stop_request.status` is `COALESCE(c.status, 'pending')` of `LEFT JOIN commands c ON c.id = a.stop_command_id AND c.alarm_id = a.id AND c.type = 'STOP_ALARM'` (the extra conditions defeat a reused command id). The anti-theft `Activation` struct is not touched (FR-037). |
| TS-ALARM-002 | 002–006, 040 | `sound`: `now = state.clock.now_ms()`; undecodable path → `device_not_found()`; then one `BEGIN IMMEDIATE`: device exists (else `404`), `expire_device_in(tx)` (TS-005), `anti_theft::vigente` (none → `409` text `el modo antirrobo no está activo\n`), `current` in `pending`/`ringing` → `200` with it, else `INSERT` alarm (`pending`, `requested_by` `panel`, `requested_at` now, `activation_id` the vigente one) and its `SOUND_ALARM` command (TS-004), commit, `201`. After the commit `state.connections.deliver(device, command)`; the answer is the alarm as stored (delivery never changes it). The write lock serialises concurrent calls (FR-006). A `sqlx::Error` is `503` via `database_unavailable()`. Body and headers are never read. |
| TS-ALARM-003 | 013–016, 040 | `stop`, same shape: `409` `el modo antirrobo no está activo\n` without vigente; `409` `no hay alarma que parar\n` when `current` is not `pending`/`ringing`. Then: alarm `pending` and its `SOUND_ALARM` still `pending` → `DELETE` that command, `finish(stopped, panel, now)` (TS-006), no `STOP_ALARM`; otherwise when the alarm has a `STOP_ALARM` (`stop_command_id`) in `pending`/`sent` → no change; otherwise insert a `STOP_ALARM` (TS-004), `UPDATE` the alarm `stop_by='panel', stop_at=now, stop_command_id=<id>`. All `200` with the alarm; the new `STOP_ALARM` is pushed after the commit. |
| TS-ALARM-004 | 007, 030, 031 | `CommandType::SoundAlarm` (`"SOUND_ALARM"`) and `StopAlarm` (`"STOP_ALARM"`) in `commands.rs` (`ALL` 7 → 9). `Command` gains `alarm_id: Option<i64>`, serialised after `type`/`reason` and only when present, so the fields are `id, type, alarm_id, status, created_at`; `from_row` reads the `alarm_id` column, so every `SELECT`/`RETURNING` that feeds `Command::from_row` (`commands.rs` three places, `command_connection::try_send_command`, `lock::pending_lock`) lists it, and `lock::insert_command` builds `alarm_id: None`. New `anti_theft_alarm::insert_command(conn, device, kind, alarm_id, now)` inserts with the `alarm_id` column. Delivery, `GET /commands`, the WebSocket and the ack response are the existing code. |
| TS-ALARM-005 | 008, 009, 031 | Expiry of the undelivered sound order. `pub(crate) async fn expire_in(conn, device: Option<&str>, now)`: select alarms `status='pending'` whose `SOUND_ALARM` is still `pending` and `requested_at + 900_000 <= now` (instant included); for each `DELETE` the command and `finish(stopped, expired_undelivered, ended_at = requested_at + 900_000)`. `pub(crate) async fn expire_device(pool, device, now)`: a read-only existence check of any due row first, and only then `BEGIN IMMEDIATE` + `expire_in` + commit; it is called before the transaction of `commands::deliver`, `command_connection::try_send_command` (so `flush_pending` and pushes are covered; `now` comes from the connection's `Clock`, the `send_command`/`flush_pending` signatures gain it) and `commands::apply_ack` (so a late ack of an expired order is `404`), and by the four panel routes' transaction and the report route (via `expire_in`). `anti_theft::expire_rows` calls `expire_in(conn, device, now)` first, unconditionally, so the periodic pass (every 30 s, within the 1 min of FR-009), the pass at startup and the pass inside `change` expire the order at its own time (not as `mode_ended`, not at the boot time). `anti_theft::change` also calls it after the device check for every action. |
| TS-ALARM-006 | 017, 018, 022, 023 | `finish(conn, alarm_id, status, reason, ended_at)`: `UPDATE anti_theft_alarms SET status, stop_reason, ended_at WHERE id = ? AND status IN ('pending','ringing')` (a terminal alarm never changes, FR-023), and only when a row changed, `DELETE FROM commands WHERE alarm_id = ? AND status = 'pending'` (voids, FR-022). Every transition to `stopped`/`error` goes through it. `commands::apply_ack`, after the `UPDATE commands` and before `commit`, calls `anti_theft_alarm::apply_ack(tx, &command, target, now)` when `command.alarm_id` is `Some`: `SOUND_ALARM` + `ok` and alarm `pending` → `status='ringing', started_at=now`; `SOUND_ALARM` + `error` and alarm `pending` → `finish(error, NULL, now)`; `STOP_ALARM` + `ok` → `finish(stopped, <'panel' if stop_by='panel' else 'mode_ended'>, now)`; `STOP_ALARM` + `error`, and any ack of a terminal alarm → alarm unchanged. The ack and the alarm change commit together (FR-040). The `Unchanged`/`Conflict`/`NotFound` outcomes are untouched. |
| TS-ALARM-007 | 019–021, 028 | `pub(crate) async fn on_close(conn, device, activation_id, ended_at, now) -> Result<Option<i64>, sqlx::Error>` called in `anti_theft::expire_rows` (after the `UPDATE` of the activation) and in `change` for `Deactivate`, in the closing transaction. It takes `current(device)`; if it belongs to `activation_id` and is `pending`/`ringing`: `pending` with `SOUND_ALARM` `pending` → delete it, `finish(stopped, mode_ended, ended_at)`; otherwise, with no `STOP_ALARM` in `pending`/`sent`, insert a `STOP_ALARM` and set `stop_by='server', stop_at=ended_at, stop_command_id`; return its id. `expire_rows` returns it in the `(device, command)` list (the expiry still creates no `ANTI_THEFT_CHANGED`); `change`'s third `Outcome::Done` field becomes `Vec<i64>` (notice, reload, expiry commands of an activate, stop) pushed by `deliver`, because `change` now has up to four commands; `tick` pushes the list as before. A failed statement rolls back the whole transaction, so closing and alarm effect are together. |
| TS-ALARM-008 | 024–029 | `device_report` on the device router (`State<DeviceState>`): `identity::authenticate` first (shared `401`, no `last_contact` write); body ≤ 64 KiB parsed with `serde_json` into `#[serde(tag = "type")] enum Report { STOPPED { alarm_id: i64, reason: StopReason }, PIN_FAILED { alarm_id: i64, at: i64 } }` with `StopReason` = `timeout`/`pin`/`mode_ended` (so `panel`, `expired_undelivered`, other texts, non-integer `alarm_id`/`at`, unknown `type`, missing fields are `400` `invalid report\n`); then `alarm_id >= 1` and `at >= 0` (else `400`). Then one `BEGIN IMMEDIATE`: `still_enrolled` (no → `401`), `expire_in(device)`, alarm `WHERE id = ? AND device_id = ?` (none, or another device's → the same `404` `alarm not found\n`). `STOPPED`: `ringing`, or `pending` with `SOUND_ALARM` not `pending` → `finish(stopped, reason, now)`; `stopped` → no change; `error`, or `pending` with the order still `pending` → `409` `status conflict\n`. `PIN_FAILED`: `409` only for `pending` with the order still `pending`; otherwise `INSERT OR IGNORE` into `anti_theft_alarm_pin_failures (alarm_id, at)`. Answer `200` `{"alarm_id": <id>, "status": "<alarm status after>"}`. `503` on a database error, rolled back. |
| TS-ALARM-009 | 038, 041, 042 | Routing in `lib.rs`: `panel_routes` adds the four panel routes (`.route("/anti-theft/{device}/alarm/sound", post(..))`, `/alarm/stop`, `get /alarm`, `get /alarms`); `device_routes` adds `post("/anti-theft-alarm/{device}/reports", ..)`. Axum matches by router, so each is `404` on the other listener with or without the header. `GET /alarm` and `/alarms` answer `404 device not found` for an unknown device, `{"alarm": null}` / `{"alarms": []}` otherwise; they run `expire_in` in a `BEGIN IMMEDIATE` (so a stored-late expiry shows at once, TC-012) and write nothing else. `/alarms` selects ids `ORDER BY requested_at DESC, id DESC` and loads each. |
| TS-ALARM-010 | 032, 033, 039 | `ANTI_THEFT_CHANGED`, `RELOAD_ANTI_THEFT`, force-update, `UPDATE_CALL_POLICY` and `LOCK`/`UNLOCK` look for their own pending command by type (existing queries), so alarm commands never count for them and vice versa; nothing new is needed beyond using distinct types. The alarm routes never call `notice`, `create_reload`, `insert_event` or any notifier, and filter every query by `device_id`. |
| TS-ALARM-011 | 043 | `device_deletion::CHILD_DELETES` grows to 16, before the `anti_theft_activations` delete (foreign keys): `DELETE FROM anti_theft_alarm_pin_failures WHERE alarm_id IN (SELECT id FROM anti_theft_alarms WHERE device_id = ?)` and `DELETE FROM anti_theft_alarms WHERE device_id = ?`. `commands` is already deleted by the existing statement. `retention::purge` is not changed (it only touches `fixes` and `samples`). `AUTOINCREMENT` keeps alarm ids unique across a re-added device. |
| TS-ALARM-012 | 044–047 | `anti_theft.html/js/css` get block `#alarm` «Alarma» (outside `src`, see follow-ups). `anti_theft.js`: a fourth independent load `GET /anti-theft/{device}/alarm`; buttons `#alarm-sound` «Hacer sonar» and `#alarm-stop` «Parar» shown only while the mode state is active; one in-flight request disables both; the answer replaces the shown alarm; a `409` shows its response text, a network/`5xx` failure «No se pudo hacer sonar» / «No se pudo parar», shown state unchanged. Text from one pure function `alarmText(alarm, nowMs)`: none → «Sin alarma»; `pending` → «Pendiente: esperando a que el device la reciba»; `ringing` → «Sonando, quedan N min» with `N = Math.ceil((ends_at - now) / 60000)` while `ends_at > now`, else «Sonando: debía pararse a las HH:MM»; `stopped` → «Parada: <motivo>» + `ended_at` time with `panel`→«desde el panel», `timeout`→«a los 15 minutos», `pin`→«con el PIN en el móvil», `mode_ended`→«por fin del modo», `expired_undelivered`→«caducada sin entregar»; `error` → «Error: el device no pudo hacerla sonar»; with `stop_request.status` `pending`/`sent` and alarm `pending`/`ringing` the extra line «Parada pedida, esperando al device», with `error` «El device no pudo pararla». The alarm joins the existing `setInterval(10000)` visible-tab poll and the reload after activate/renew/deactivate; a failed load shows «No se pudo cargar la alarma» without touching the other regions. Times through `Intl`/`Date` in the browser zone. |
| TS-ALARM-013 | 048, 049 | `server/README.md` section «Alarma del modo antirrobo»: the four panel routes and the report route with listener, the alarm object, statuses, the five stop reasons, `SOUND_ALARM`/`STOP_ALARM` with `alarm_id`, the 15 min order expiry and the 15 min siren, the `STOP_ALARM` on closing, the report bodies, no SMS/call, codes `200 201 400 401 404 409 503` with causes. Examples use `dev-a`, `fp-a`, `1700000000000`. |

## Interfaces

Panel routes (listener: panel; no body, no header read; `404 device not found\n` for an unknown device):

| Route | Success | Errors |
| --- | --- | --- |
| `POST /anti-theft/{device}/alarm/sound` | `201` alarm (new) / `200` alarm (already `pending`/`ringing`) | `409` mode not active, `404`, `503` |
| `POST /anti-theft/{device}/alarm/stop` | `200` alarm | `409` mode not active / no alarm to stop, `404`, `503` |
| `GET /anti-theft/{device}/alarm` | `200` `{"alarm": {…} \| null}` | `404`, `503` |
| `GET /anti-theft/{device}/alarms` | `200` `{"alarms": [{…}]}` | `404`, `503` |

Device API (listener: device; mTLS identity as every device route):

| Route | Success | Errors |
| --- | --- | --- |
| `POST /anti-theft-alarm/{device}/reports` | `200` `{"alarm_id": 3, "status": "stopped"}` | `400 invalid report`, `401`, `404 alarm not found`, `409 status conflict`, `503` |

Examples (all fake):

```text
POST /anti-theft/dev-a/alarm/sound            -> 201
{"id":3,"activation_id":7,"status":"pending","requested_by":"panel","requested_at":1700000001000,
 "started_at":null,"ends_at":null,"ended_at":null,"stop_reason":null,"stop_request":null,"pin_failures":[]}
GET /commands/dev-a (fp-a)                    -> {"commands":[{"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"sent","created_at":1700000001000}]}
POST /commands/dev-a/ack {"id":12,"status":"ok"} at 1700000005000
                                              -> {"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"ok","created_at":1700000001000}
   alarm: status "ringing", started_at 1700000005000, ends_at 1700000905000
POST /anti-theft-alarm/dev-a/reports {"alarm_id":3,"type":"STOPPED","reason":"timeout"}  -> {"alarm_id":3,"status":"stopped"}
POST /anti-theft-alarm/dev-a/reports {"alarm_id":3,"type":"PIN_FAILED","at":1700000100000} -> {"alarm_id":3,"status":"ringing"}
```

Compatibility: only additions. The activation object keeps its six fields; the command JSON of the other types is
unchanged (`alarm_id` is skipped when absent); an old locator that gets `SOUND_ALARM`/`STOP_ALARM` acks `error`, which
leaves the alarm `error` (`SOUND_ALARM`) or unchanged (`STOP_ALARM`): harmless until the siren use case ships.

## Persistence and migration

New file `server/migrations/20261231090000_anti_theft_alarms.sql` (later than `20261228140000_anti_theft_alerts.sql`):

```sql
CREATE TABLE anti_theft_alarms (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id       TEXT NOT NULL REFERENCES devices (id),
    activation_id   INTEGER NOT NULL REFERENCES anti_theft_activations (id),
    status          TEXT NOT NULL CHECK (status IN ('pending', 'ringing', 'stopped', 'error')),
    requested_by    TEXT NOT NULL CHECK (requested_by IN ('panel')),
    requested_at    INTEGER NOT NULL,
    started_at      INTEGER,
    ended_at        INTEGER,
    stop_reason     TEXT CHECK (stop_reason IN
        ('panel', 'timeout', 'pin', 'mode_ended', 'expired_undelivered')),
    stop_by         TEXT CHECK (stop_by IN ('panel', 'server')),
    stop_at         INTEGER,
    stop_command_id INTEGER
) STRICT;

CREATE INDEX anti_theft_alarms_by_device ON anti_theft_alarms (device_id, requested_at, id);

CREATE TABLE anti_theft_alarm_pin_failures (
    alarm_id INTEGER NOT NULL REFERENCES anti_theft_alarms (id),
    at       INTEGER NOT NULL,
    PRIMARY KEY (alarm_id, at)
) STRICT;

ALTER TABLE commands ADD COLUMN alarm_id INTEGER;   -- SOUND_ALARM / STOP_ALARM only
```

Additive. `stop_command_id` and `commands.alarm_id` carry no foreign key on purpose: commands are deleted by device
deletion and by annulment. Rollback: older binaries ignore the tables and the column (a stored `SOUND_ALARM` row would
be unknown to an old `Command::from_row` and make its command routes fail, so roll back only with
`DELETE FROM commands WHERE type IN ('SOUND_ALARM','STOP_ALARM'); DROP TABLE anti_theft_alarm_pin_failures; DROP TABLE
anti_theft_alarms;`; the column can stay). Data at risk: the alarm history and its PIN-failure times. Not hard to undo.

## Concurrency

Every write is `BEGIN IMMEDIATE`: sound, stop, the three ack paths, the report, the expiry, and the closing of an
activation. The alarm and its command, a `STOP_ALARM` and its `stop_*` columns, and an ack and its alarm change commit
together (FR-040). Ten simultaneous sounds serialise on the write lock; the first creates, the others see `pending`.
The expiry check before a delivery is a separate short transaction, so a command could in theory be delivered in the
instant between the check and the delivery transaction; with the controlled test clock that cannot happen, and in
production it means at most one delivery per race at the 15 minutes edge. Accepted. Annulment deletes `commands` rows
and `commands` has no `AUTOINCREMENT` (as FR-LOCK-039): a later command may reuse a freed id, and a stale ack of the
old id could then hit it. Accepted as for `LOCK`; `stop_request` is guarded by the `alarm_id`/`type` join conditions.

## Errors

| Case | Result |
| --- | --- |
| Unknown device (panel routes of this change) | `404 device not found`, nothing created. |
| Mode not active (sound, stop) | `409` `el modo antirrobo no está activo`, nothing created. |
| Nothing to stop | `409` `no hay alarma que parar`. |
| Invalid report body | `400 invalid report`, nothing changed. |
| Report on an unknown or foreign alarm | `404 alarm not found`, identical bodies. |
| Report that cannot apply (`error`, undelivered) | `409 status conflict`. |
| Identity failure on the report route | `401`, identical to telemetry, before the body is read. |
| Database failure | `503 database unavailable`, rolled back. |

## Files to change

Paths from the repository root; the code stages may edit only `server/src/**` and `server/tests/**`.

| File | Change |
| --- | --- |
| `server/src/anti_theft_alarm.rs` | New: TS-001 to TS-008 (routes, `finish`, `apply_ack`, `on_close`, `expire_in`, `expire_device`, report). |
| `server/src/commands.rs` | Two command types, `alarm_id`, selects list the column, hooks in `deliver` and `apply_ack` (TS-004–006). |
| `server/src/command_connection.rs` | `try_send_command`/`send_command`/`flush_pending` take the clock; selects list `alarm_id`; call `expire_device`. |
| `server/src/lock.rs` | `pending_lock` select and `insert_command` build `alarm_id`. |
| `server/src/anti_theft.rs` | `expire_rows` and `change` call `expire_in`/`on_close`; `Outcome::Done` carries `Vec<i64>`; `deliver` pushes them. |
| `server/src/lib.rs` | `pub mod anti_theft_alarm`, five routes. |
| `server/src/device_deletion.rs` | `CHILD_DELETES` (TS-011). |
| `server/migrations/20261231090000_anti_theft_alarms.sql` | New (manual follow-up 1). |
| `server/static/anti_theft.html`, `anti_theft.js`, `anti_theft.css` | Block «Alarma» (manual follow-up 1). |
| `server/README.md` | TS-013 (manual follow-up 1). |

## Test files that implement each TC

All in `server/tests/` (run in process; browser tests through `tests/browser/mod.rs`); new helper `common/alarm.rs`
(activate, sound, stop, simulated device ack/report, alarm reads) next to `common/anti_theft.rs`.

| File | TCs |
| --- | --- |
| `anti_theft_alarm_sound.rs` | TC-001 to TC-006 |
| `anti_theft_alarm_delivery.rs` | TC-007 to TC-015 |
| `anti_theft_alarm_stop.rs` | TC-016 to TC-022 |
| `anti_theft_alarm_close.rs` | TC-023 to TC-029 |
| `anti_theft_alarm_reports.rs` | TC-030 to TC-035 |
| `anti_theft_alarm_commands.rs` | TC-036 to TC-038 |
| `anti_theft_alarm_queries.rs` | TC-039 to TC-043 |
| `anti_theft_alarm_listeners.rs` | TC-044 to TC-046 |
| `anti_theft_alarm_browser.rs` | TC-047 to TC-052 |
| `anti_theft_alarm_readme.rs` | TC-053, TC-054 |

Test mapping by TS: TS-001 TC-001, 039–041; TS-002 TC-001–006, 042, 043; TS-003 TC-016–019, 021; TS-004 TC-001, 007, 008,
036; TS-005 TC-007–012; TS-006 TC-013–015, 020, 022, 029, 043; TS-007 TC-023–028; TS-008 TC-030–035; TS-009 TC-042,
044, 045; TS-010 TC-036–038; TS-011 TC-046; TS-012 TC-047–052; TS-013 TC-053, 054.

## Refactoring

Two, both needed by the feature. (1) `anti_theft::Outcome::Done` carries `Vec<i64>` instead of `[Option<i64>; 2]`:
closing an activation can now create more commands than the fixed pair; risk: callers `act` and `device_activate`,
covered by the existing anti-theft tests (#145, #151), which must pass unchanged. (2) `Command::from_row` gains the
`alarm_id` column, so the commands selects list it; risk: a select that forgets it fails at run time, covered by the
existing command, lock and websocket tests. Nothing else is refactored.

## Manual follow-ups

1. The code stages may edit only `src/**` and `tests/**` of the component. This change also needs, outside them: the
   migration `server/migrations/20261231090000_anti_theft_alarms.sql`, `server/static/anti_theft.{html,js,css}` and
   `server/README.md`. A human must allow those paths or apply them; the browser tests (TC-047 to TC-052), the README
   test (TC-053) and every test that needs the tables fail until then.
2. Schema change with new tables: review the migration (additive, rollback above) before deploying.
3. Human review is required (anti-theft mode, device commands, SOS-adjacent). The device side (siren, PIN) is #142's
   next use cases; until then an installed locator acks `error` to `SOUND_ALARM`.
4. Rust test files are not in the factory's lock regex; they are locked by convention.

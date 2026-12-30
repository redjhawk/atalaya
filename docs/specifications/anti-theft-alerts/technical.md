# Technical specification: anti-theft alerts

Functional specification: `functional.md`; shared device API contract: `contract.md` (this folder). Origin: issue #151
(part of #122). Test cases: `docs/changes/2026-12-26-2339-issue-151-122-avisar-por-sms-con-ubicacion-y-llam/testcases.md`
(TC-001 to TC-073; in the tables, `FR-nnn` is `FR-ANTIALERT-nnn`). Decision: ADR 0008 (the locator sends the alerts).
**Sensitive change** (SMS, calls, new permissions, adjacent to the SOS): human review required. Scope check
(`SCOPE.md`): inside "modo antirrobo ... se avisa por SMS y llamada a los números configurados"; no message is read, no
call log is kept beyond the alert's own calls to the alert numbers.

Prerequisite: #145 (`anti-theft-mode`) is on `main` (`server/src/anti_theft.rs`). No other issue is missing. No new
dependency: Rust uses `serde`, `sqlx`, `axum` already in `server/Cargo.toml`; the locator uses `kotlinx.serialization`,
OkHttp and the Android SDK (`SmsManager`, `TelecomManager`); the agent is shell.

The change spans three components with one shared contract (`contract.md`): `server`, `locator` (`apps/locator/`),
`agent`. Each is built and tested in its own change against the contract only.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | Four routes: `GET`/`PUT /anti-theft/{device}/alert-numbers`, `GET /anti-theft/{device}/alerts`, page `GET /anti-theft-mode/{device}`. |
| Server HTTP, device API | Two routes: `GET /anti-theft-alerts/{device}`, `POST /anti-theft-alerts/{device}/results`; new command `RELOAD_ANTI_THEFT`. |
| Server persistence (SQLite) | One migration: three tables and one column. |
| Server background | Expiry pass also records recipients and creates and delivers `RELOAD_ANTI_THEFT`. |
| Server static files | New page `anti_theft.{html,js,css}`; links in the device list and the map page. |
| Locator app | New package `alerts`: query, store, alert engine, SMS and dialer adapters; command `RELOAD_ANTI_THEFT`; call-policy bypass; manifest. |
| Magisk agent | Grants three more permissions. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-ANTIALERT-001 | 001, 004, 005, 006 | Migration (below). Numbers table keyed `(device_id, position)`; `UNIQUE (device_id, number)`. `device_deletion::CHILD_DELETES` gains, before the `anti_theft_events` delete (foreign keys): `DELETE FROM anti_theft_event_recipients WHERE event_id IN (SELECT e.id FROM anti_theft_events e JOIN anti_theft_activations a ON a.id = e.activation_id WHERE a.device_id = ?)` and `DELETE FROM anti_theft_alert_numbers WHERE device_id = ?` (array 12 → 14). `retention::purge` is not changed. |
| TS-ANTIALERT-002 | 002, 011 | `pub fn parse_number(text: &str) -> Option<String>` in new `server/src/anti_theft_alerts.rs`. Remove every space, `.` and `-`; anything left that is not `+` first or an ASCII digit → `None`. Then: starts `+34` or `0034` → ES, rest must match `[6-9][0-9]{8}`; `+33` or `0033` → FR, rest `[1-9][0-9]{8}`; no prefix: 9 digits → ES rule; 10 digits starting `0` → drop it, FR rule; else `None`. Result `+34…`/`+33…`. A `+` elsewhere, other prefixes, a `0` after the prefix, letters → `None`. |
| TS-ANTIALERT-003 | 012, 013, 014, 015, 017, 018 | `PUT` body read as bytes (limit 64 KiB), parsed with `serde` `deny_unknown_fields` into `{numbers: Vec<{name, number}>}` (both keys required, strings). Validation in list order, first problem wins: name trimmed length (chars) 1–50, number via `parse_number`, then count ≤ 5, then duplicates in E.164. `400` body `invalid alert numbers: <cause>\n` in Spanish naming the position (1-based) and the typed text (`número 2 no válido: «+49 30 000000»`, `nombre 1 vacío o de más de 50 caracteres: «…»`, `más de 5 números`, `número 2 repetido: «600 000 000»`, `cuerpo no válido`). Nothing is written on `400`. |
| TS-ANTIALERT-004 | 016, 017, 019, 020 | `GET` reads rows `ORDER BY position`. `PUT` in one `BEGIN IMMEDIATE` transaction: device check (`404` via `commands::device_not_found`), `DELETE` the device's rows, `INSERT` the new ones with `position` 0.., create `RELOAD_ANTI_THEFT` (TS-007), commit; then `connections.deliver`. A `sqlx::Error` is `503` and rolls back, so the list is never half. Answer `200` `{"numbers": [...]}`. |
| TS-ANTIALERT-005 | 021, 022, 007, 009 | `anti_theft::insert_event` gains the device id and, in the same transaction, snapshots recipients: `INSERT INTO anti_theft_event_recipients (event_id, position, name, number) SELECT :event, position, name, number FROM anti_theft_alert_numbers WHERE device_id = :device`, then creates the `RELOAD_ANTI_THEFT`. It is called by activate (new only, from the panel or from `device_activate` of #150, which also delivers the command after the commit), renew, deactivate and `expire_rows` (so the periodic, startup and activate-time expiry all record). `expire_rows` returns the `(device, command id)` pairs created; `expire_due` keeps returning the count; `tick(pool, clock, connections)` and `tick_periodically(.., connections, ..)` deliver them as `lock::tick` does. A repeated activate with a vigente activation inserts no event. Response codes and the six-field activation are unchanged. |
| TS-ANTIALERT-006 | 007, 008 | No request field, header or query of any route reads or skips alerts; the body of the three lifecycle routes is still never read. Nothing in the device API creates numbers or events. |
| TS-ANTIALERT-007 | 020, 022, 027, 028 | `CommandType::ReloadAntiTheft` (`"RELOAD_ANTI_THEFT"`, in `ALL`, whose length grows by one; no reason, so `Command` serialises four fields). `pub(crate) async fn create_reload(conn, device, now) -> Option<i64>` in `anti_theft_alerts.rs`: `SELECT id FROM commands WHERE device_id = ? AND type = 'RELOAD_ANTI_THEFT' AND status = 'pending'`; none → insert (as `lock::create_reload`, which needs `lock::insert_command` to become `pub(crate)`). Delivery, ack and the websocket are the existing code. |
| TS-ANTIALERT-008 | 023, 024 | `GET /anti-theft/{device}/alerts`: device check, then the activation `ORDER BY started_at DESC, id DESC LIMIT 1` (any state); events `ORDER BY at, id`; recipients `ORDER BY position`. A stored unclosed activation past its end is shown with the `EXPIRED` event as `view` does (TS-ANTITHEFT-009), with no recipients (the server has not recorded it yet). JSON exactly as `functional.md`; no activation → `{"activation_id": null, "events": []}`. One connection, read-only; `503` on a database error. |
| TS-ANTIALERT-009 | 029, 030, 031 | `GET /anti-theft-alerts/{device}` on the device router: `identity::authenticate` first (shared `401`), then reads without writing (no `last_contact`). `active`/`ends_at`/`activation_id` use the same query as `device_status` with `state.clock`. `pending` = events of this device with `results_received = 0` and at least one recipient row, `ORDER BY at, id`. `device_name` from `devices.name`. |
| TS-ANTIALERT-010 | 032–035 | `POST /anti-theft-alerts/{device}/results`: `authenticate` first; body ≤ 64 KiB parsed with `deny_unknown_fields`; validation per `contract.md` (`400` text `invalid result: <cause>\n`); in one `BEGIN IMMEDIATE`: find the event by `(device, activation_id, type, at)` — several matches pick the lowest id; none → `404 event not found\n`; per element `UPDATE` the matching recipient's `sms_*`/`call_*` columns for the keys brought, else `INSERT` a new recipient at `MAX(position)+1` with `pending` in the other key; `UPDATE anti_theft_events SET results_received = 1`; commit; `200` with the event JSON of FR-023 from the same read function as TS-008. Rolls back on any error (`503`). |
| TS-ANTIALERT-011 | 025, 026 | Routing: `panel_routes` adds the four panel routes; `device_routes` the two device routes. Axum matches by router, so each is `404` on the other listener, with or without the fingerprint header. |
| TS-ANTIALERT-012 | 057, 058, 064 | `panel_assets::anti_theft_mode_page` serves `static/anti_theft.html` through `page()` (same CSP and headers as `map_page`); assets `anti_theft.js`, `anti_theft.css` in `ASSETS`. Route `GET /anti-theft-mode/{device}`. `devices.js` adds an `a.anti-theft` «Modo antirrobo» link per entry (as `lock`), `map.html`/`map.js` an `id="anti-theft-link"` link, the page a «← Mapa» link to `/map/{device}`. |
| TS-ANTIALERT-013 | 059–068 | `anti_theft.js` (no inline script, CSP `script-src 'self'`): loads `GET /anti-theft/{device}` (state), `/alert-numbers`, `/alerts` independently (one failing shows its own message, the rest render); buttons call `POST …/activate\|renew\|deactivate`, all disabled while one request is in flight, then reload state and alerts (`409` → «No hay activación vigente»); the numbers form is a client-side list of rows (Subir/Bajar/Quitar/Añadir, max 5) sent whole by `PUT`, text of `400` shown after «No se guardaron los números:»; a fixed notice while the saved list is empty (driven by the last saved list, not by the rows being edited); `setInterval(10000)` polls state and alerts only while `document.visibilityState === 'visible'`, with an immediate poll on `visibilitychange` to visible; polling rewrites only the state and alerts regions, never the form. Texts exactly as FR-059, 060–068. Times in the browser zone via `Intl`/`Date`. Element ids and visible labels are the ones the browser tests use. |
| TS-ANTIALERT-014 | 069, 010 | `server/README.md` documents routes with their listener, objects, number conversion, `RELOAD_ANTI_THEFT`, response codes with causes. Examples use only `+34600000000`, `+33600000000`. |
| TS-ANTIALERT-015 | 036–038, 051 | Locator `alerts.AlertsHttp` (blocking OkHttp, like `LockSchedulesHttp`): `fetch(api, id): AlertQuery?` (`GET /anti-theft-alerts/{id}`; `null` on non-200 or IOException; `200` bodies parsed with `ignoreUnknownKeys`) and `postResult(api, id, body): PostOutcome` (`STORED` on 200, `NOT_REGISTERED` on 404, `REJECTED` on 400, `RETRY` on anything else or IOException). |
| TS-ANTIALERT-016 | 037, 038, 051, 056 | `alerts.AlertStore(dir)`: one file `anti-theft-alerts.json` replaced atomically with `writeAtomically`: `{device_name, activation: {id, ends_at, closed_locally}?, numbers[{name,number}], alerted[{activation_id,type,at}], unsent[ResultBody]}`. `alerted` is capped to the 200 newest. Nothing else is stored; never logged. Unreadable file = empty store. |
| TS-ANTIALERT-017 | 036, 039–043, 044, 048, 049, 051, 052 | `alerts.AlertEngine` (the deep module; no Android types): inputs `Clock`, `DeviceZone`, `LastFix` (`fun interface LastFix { fun latest(): Fix? }`), `SmsSender`, `Dialer`, `Pause` (`suspend fun until(clock, atMs)`), `AlertsApi`, `AlertStore`, `CoroutineScope`. A single `Mutex` serialises query handling, alert rounds and result flushing, so alerts never overlap and are processed in `at` order. `onQuery(query)`: store name, activation and numbers; drop `closed_locally` results per FR-052; compute new events = `pending` minus `alerted`; if none, flush; if more than one, alert only the latest (unless TS-018) and mark the others `not_sent_offline` results; mark all as alerted before sending (so a restart never repeats). `AlertRound(event, numbers)`: all SMS in list order, then calls in list order, each call hung up at `startMs + 30_000` by `Pause.until`, next call after hang-up; each SMS/call result posts at once through `ResultQueue` (TS-019). Text and location are built by pure functions in `alerts.AlertTexts` (TS-020). |
| TS-ANTIALERT-018 | 041 | Nothing-sent rule: when the latest new event is `DEACTIVATED` or `EXPIRED` and the `ACTIVATED` of the same `activation_id` is also new in this query, no SMS or call is made and every new event of that activation goes out `not_sent_offline`. Otherwise the older new events go out `not_sent_offline`, recipients being the locator's stored numbers (a number not among the server's snapshot is appended by FR-034). |
| TS-ANTIALERT-019 | 051, 052, 064, 066, 067 | `alerts.ResultQueue`: the `unsent` list of the store. `add(result)` stores then tries `postResult`; `STORED` or `REJECTED` removes it; `NOT_REGISTERED` and `RETRY` keep it. `flush()` runs after every successful query, at network availability and at service start, oldest first, stopping at the first `RETRY`. After a query, `unsent` bodies of the locally ended activation are dropped when the query shows that activation closed or renewed without an `EXPIRED` in its events (the server shows `active` with a different `ends_at`, or `activation_id` null and no `EXPIRED` pending) — see TS-021. |
| TS-ANTIALERT-020 | 045, 046, 047 | `alerts.AlertTexts.sms(type, atMs, endsAtMs?, device, zone, fix, nowMs)` returns line 1 + `\n` + line 2 exactly as FR-045/046: `HH:MM` and `dd/mm HH:MM` through `java.time` with the device zone, `Locale.ROOT` and `String.format` with `Locale.ROOT` for `%.5f` (decimal point), accuracy `Math.round(acc)` clamped ≥ 0, `RENEWED` shows `atMs + 3_600_000`. No new fix is requested: `LastFix` returns the newest of the last tracking point (`onPoint`) and the last one-shot `Report` fix, kept in a `@Volatile` holder in `LocatorApplication` fed by `LocationServiceCore`'s existing `onPoint`/`onReport`. |
| TS-ANTIALERT-021 | 042, 043, 052 | End alert: `AlertEngine.armEnd()` computes the earliest stored `ends_at` of a vigente, not `closed_locally` activation and arms `EndAlarm` (`interface EndAlarm { fun arm(atMs: Long); fun cancel() }`; Android adapter `AndroidEndAlarm` copies `AndroidChangeAlarm`: exact `AlarmManager` alarm to a `BroadcastReceiver` that calls `engine.onEndDue()`, re-armed at boot and service start). `onEndDue()`: when `clock.nowMs() >= ends_at` and the activation is not `closed_locally`: mark it `closed_locally`, mark `EXPIRED/at=ends_at` as alerted, run an `AlertRound` with the stored numbers (network or not). When later a query lists that `EXPIRED` in `pending`, the engine only flushes the stored results. When a query brings new events of that activation (e.g. a `RENEWED` the device did not know), they are alerted by TS-017 and the stored activation is replaced by the query's. |
| TS-ANTIALERT-022 | 036 | Triggers. `CommandChannel` gains `interface AntiTheftCommandHandler { suspend fun reload(): Boolean }`, `var antiTheft`, the constant `RELOAD_ANTI_THEFT` and a `when` branch (`antiTheft?.reload() ?: false`). `reload()` = `fetch` + `onQuery`, `true` only on a `200`. `LocationService.onCreate` sets `antiTheft = app.alerts` and runs `app.alerts.onServiceStarted()` (query, flush, arm), as the kiosk and the call policy do; the connectivity `onAvailable` callback calls `app.alerts.networkAvailable()` (query if the last one failed, flush). |
| TS-ANTIALERT-023 | 044, 047, 055 | `alerts.SmsSender { fun send(number: String, text: String): SendOutcome }` with `SendOutcome = Sent(atMs) \| Failed(reason)` and `Reason = NO_SERVICE, RADIO_OFF, NO_PERMISSION, ERROR`. `AndroidSmsSender`: `SmsManager.divideMessage`, `sendMultipartTextMessage` with a sent-intent per part; waits (timeout 60 s) for all parts; `RESULT_ERROR_NO_SERVICE` → `NO_SERVICE`, `RESULT_ERROR_RADIO_OFF` → `RADIO_OFF`, `SecurityException` → `NO_PERMISSION`, others/timeout → `ERROR`. `Sent` only when every part is accepted. |
| TS-ANTIALERT-024 | 048, 049, 055 | `alerts.Dialer { fun dial(number: String): DialOutcome; fun hangUp() }`, `DialOutcome = Dialing(startMs) \| Failed(reason)`. `AndroidDialer`: `TelecomManager.placeCall(Uri.fromParts("tel", number, null), null)`; `SecurityException` → `NO_PERMISSION`; airplane mode (`Settings.Global.AIRPLANE_MODE_ON`) → `RADIO_OFF`; no service (checked through the `placeCall` failure only, no `READ_PHONE_STATE`) → `NO_SERVICE`; other → `ERROR`. `hangUp()`: `TelecomManager.endCall()`; a `SecurityException` (no `ANSWER_PHONE_CALLS`) is swallowed: the call stays `done` (FR-055). |
| TS-ANTIALERT-025 | 050 | `calls.CallScreener` gains `fun allowAlertCall(e164: String)` / `fun clearAlertCall()` (volatile single value). `decide(OUTGOING, number)` returns `ALLOW` first when the normalised number equals the allowed one; every other call, including an incoming one, is decided as before. `AlertEngine` sets it just before `Dialer.dial` and clears it after `hangUp` (also on failure). Wiring through a small `AlertCallGuard` interface (`allow(number)`, `clear()`) so the engine does not depend on `calls`. |
| TS-ANTIALERT-026 | 053, 056 | `AndroidManifest.xml` adds `SEND_SMS`, `CALL_PHONE`, `ANSWER_PHONE_CALLS`; no other permission, no `phoneCall` service type. Logging: the alerts package logs nothing, or fixed texts without number, name, text or coordinate. |
| TS-ANTIALERT-027 | 054 | `agent/module/lib/agent.sh`: `LOCATOR_PERMISSIONS` gains `android.permission.SEND_SMS android.permission.CALL_PHONE android.permission.ANSWER_PHONE_CALLS` (the three are runtime permissions `pm grant` accepts). `wanted_permissions` and `permissions_missing` already filter by what the installed locator declares and regrant on revocation; the fallback "all of them" becomes eight. No new command, so no new fake. |
| TS-ANTIALERT-028 | 069 | READMEs: `apps/locator/README.md` (texts, order, 30 s, offline, permissions with grant command `pm grant <package> android.permission.SEND_SMS` etc., call policy not cutting alerts, SIM fixed dialing `FR-FDN`, manual checklist, `ANSWER_PHONE_CALLS` missing → call not hung up), `agent/README.md` (eight permissions), `server/README.md` (TS-014). |

## Interfaces

Device API and the command: `contract.md`. Panel routes (listener: panel; all `404` for an unknown device):

| Route | Success | Errors |
| --- | --- | --- |
| `GET /anti-theft/{device}/alert-numbers` | `200` `{"numbers": [{"name","number"}]}` | `404`, `503` |
| `PUT /anti-theft/{device}/alert-numbers` | `200` same shape, normalised; creates `RELOAD_ANTI_THEFT` | `400` (TS-003), `404`, `503` |
| `GET /anti-theft/{device}/alerts` | `200` `{"activation_id", "events": [...]}` as in `functional.md` | `404`, `503` |
| `GET /anti-theft-mode/{device}` | `200` HTML | — (same page for every id; the script reports an unknown device) |

Path segments that do not decode are `404` as in `device_deletion::delete`. Compatibility: only additions; existing
routes, the six-field activation and the four-field command keep their shape. An old locator acks the unknown command
`error`, which is harmless.

## Persistence and migration

New file `server/migrations/20261228140000_anti_theft_alerts.sql` (later than `20261227120000_anti_theft_event_by_device.sql` of #150, which rebuilds `anti_theft_events`, and
`20261228120000_samples_tracking_anti_theft.sql` of #146):

```sql
CREATE TABLE anti_theft_alert_numbers (
    device_id TEXT NOT NULL REFERENCES devices (id),
    position  INTEGER NOT NULL,
    name      TEXT NOT NULL,
    number    TEXT NOT NULL,
    PRIMARY KEY (device_id, position),
    UNIQUE (device_id, number)
) STRICT;

CREATE TABLE anti_theft_event_recipients (
    event_id    INTEGER NOT NULL REFERENCES anti_theft_events (id),
    position    INTEGER NOT NULL,
    name        TEXT NOT NULL,
    number      TEXT NOT NULL,
    sms_status  TEXT NOT NULL DEFAULT 'pending'
        CHECK (sms_status IN ('pending', 'sent', 'failed', 'not_sent_offline')),
    sms_at      INTEGER,
    sms_reason  TEXT CHECK (sms_reason IN ('no_service', 'radio_off', 'no_permission', 'error')),
    call_status TEXT NOT NULL DEFAULT 'pending'
        CHECK (call_status IN ('pending', 'done', 'failed', 'not_sent_offline')),
    call_at     INTEGER,
    call_reason TEXT CHECK (call_reason IN ('no_service', 'radio_off', 'no_permission', 'error')),
    PRIMARY KEY (event_id, position),
    UNIQUE (event_id, number)
) STRICT;

ALTER TABLE anti_theft_events ADD COLUMN results_received INTEGER NOT NULL DEFAULT 0;
```

Additive. Events registered before the migration have no recipients, so they are never `pending`. The update of a
result is a single `UPDATE` per recipient, so "sms stays when only call arrives" holds by leaving the other columns
alone. Rollback: older binaries ignore the new tables and the column; `DROP TABLE anti_theft_event_recipients; DROP
TABLE anti_theft_alert_numbers;` removes the data at risk (alert numbers, results of alerts); the column can stay. The
numbers are personal data (ADR/`FR-ANTIALERT-010`): only fake ones in tests and docs. Not hard to undo.

Locator persistence: `files/anti-theft-alerts.json` (TS-016); the only persistent addition, kept in app-private storage.

## Concurrency

Server: every write is a `BEGIN IMMEDIATE` transaction (`PUT`, lifecycle actions, expiry pass, `POST results`); event,
recipient snapshot and command commit together, so a `GET` of the device never sees an event without its recipients. The
`RELOAD_ANTI_THEFT` is created in the same transaction as the change it announces. Two `PUT`s serialise; the later one
replaces the former. The partial effect of a recipient update never leaks: results are one transaction.

Locator: one `Mutex` in `AlertEngine` for queries, rounds and flushes. `onEndDue` and `onQuery` may race at the end:
whoever takes the mutex first marks the event alerted, the other finds it in `alerted` and does nothing (FR-038). Calls
wait on the device clock, so a clock jump never shortens them below 30 s of device time. `CallScreener.allowAlertCall`
is a single volatile value because rounds never overlap.

## Errors

| Case | Result |
| --- | --- |
| Invalid number list | `400` text naming the problem; list unchanged. |
| Unknown device (panel routes of this change) | `404 device not found`, nothing created. |
| Unknown event in `results` | `404 event not found`. |
| Invalid result body | `400 invalid result: …`, nothing changed. |
| Identity failure on a device route | `401 unauthorized`, identical to telemetry. |
| Database failure | `503 database unavailable`, rolled back. |
| Locator query fails | Last stored data kept; retried at the next connectivity/command; ack `error` for a command. |
| SMS/call cannot be made | Result `failed` with `no_service`, `radio_off`, `no_permission` or `error`; the round goes on. |

## Files to change

Paths from the repository root.

Server (component `server`):

| File | Change |
| --- | --- |
| `server/migrations/20261228140000_anti_theft_alerts.sql` | New (TS-001). |
| `server/src/anti_theft_alerts.rs` | New: `parse_number`, alert-number routes, alerts view, device query, results, `create_reload`. |
| `server/src/anti_theft.rs` | `insert_event` records recipients and the command; `expire_rows`, `tick`, `tick_periodically` take and return what delivery needs. |
| `server/src/commands.rs` | `CommandType::ReloadAntiTheft`. |
| `server/src/lock.rs` | `insert_command` becomes `pub(crate)`. |
| `server/src/lib.rs` | `mod anti_theft_alerts`, six routes, `tick` call with `connections`. |
| `server/src/device_deletion.rs` | `CHILD_DELETES` (TS-001). |
| `server/src/panel_assets.rs` | Page and assets (TS-012). |
| `server/static/anti_theft.html`, `anti_theft.js`, `anti_theft.css`; `devices.js`, `map.html`, `map.js` | New page and links (TS-012, 013). |
| `server/README.md` | TS-014. |

Locator (component `locator`): `apps/locator/app/src/main/java/com/jorge/locator/alerts/` (`AlertsHttp.kt`,
`AlertStore.kt`, `AlertEngine.kt`, `ResultQueue.kt`, `AlertTexts.kt`, `SmsSender.kt`, `Dialer.kt`, `EndAlarm.kt`,
`AndroidSmsSender.kt`, `AndroidDialer.kt`, `AndroidEndAlarm.kt` with `EndReceiver`, `ClockPause.kt`), `…/commands/CommandChannel.kt`,
`…/calls/CallScreener.kt`, `…/calls/LocatorCallScreeningService.kt` (the presentation constant is a local value, so the
`calls` package names no telephony manager, TC-062), `…/LocatorApplication.kt`, `…/LocationService.kt`, `…/foreground/LocationServiceCore.kt`
(feeds the last fix; no behaviour change), `apps/locator/app/src/main/AndroidManifest.xml`, `apps/locator/README.md`.

Agent (component `agent`): `agent/module/lib/agent.sh`, `agent/tests/run.sh`, `agent/README.md`.

## Test files that implement each TC

Server (`server/tests/`, run in process; `common/anti_theft.rs` gets helpers for numbers and results; its `tick` call
takes the connections):

| File | TCs |
| --- | --- |
| `anti_theft_alert_numbers.rs` | TC-001 to TC-013 (TC-003 as a table over `parse_number` and through `PUT`) |
| `anti_theft_alert_events.rs` | TC-014 to TC-022 |
| `anti_theft_alert_device.rs` | TC-023 to TC-031 |
| `anti_theft_alert_lifecycle.rs` | TC-032, TC-033 |
| `anti_theft_alert_page.rs` | TC-034 |
| `anti_theft_alert_browser.rs` | TC-035 to TC-047 (headless Chrome through `tests/browser/mod.rs`, fake panel API) |
| `anti_theft_alert_feature_path.rs` | TC-048, TC-049 |
| `anti_theft_alert_readme.rs` | TC-072 (server sources, README), TC-073 (server README) |

Locator (`apps/locator/app/src/test/java/com/jorge/locator/alerts/`, JVM with fakes, MockWebServer, temp dir store):
`AlertsHarness.kt` (fakes: `SmsSender`, `Dialer`, `LastFix`, `Clock`, `Pause`, `EndAlarm`), `AlertCommandTest.kt`
(TC-050), `AlertStoreTest.kt` (TC-051, TC-052), `AlertQueueTest.kt` (TC-053), `AlertOfflineTest.kt` (TC-054, TC-055,
TC-064), `AlertRoundTest.kt` (TC-056, TC-060, TC-061, TC-062 with the real `CallScreener`, TC-063), `AlertTextsTest.kt`
(TC-057, TC-058), `AlertSmsTest.kt` (TC-059, TC-068), `AlertEndTest.kt` (TC-065, TC-066, TC-067), `AlertPrivacyTest.kt`
(TC-069), `AlertDocsTest.kt` (TC-072 locator, TC-073 locator README); the existing `ManifestTest.kt` is updated
(TC-070: `SEND_SMS`, `CALL_PHONE` leave the forbidden list and join the allowed one with `ANSWER_PHONE_CALLS`).

Agent: `agent/tests/run.sh` (TC-071; `agent/README.md` grep for TC-073).

Test mapping by TS: TS-001 TC-032, 033; TS-002 TC-003; TS-003 TC-004–009; TS-004 TC-001, 002, 008–012; TS-005 TC-014–017,
019; TS-006 TC-013, 018; TS-007 TC-012, 030; TS-008 TC-020–022; TS-009 TC-023–025; TS-010 TC-026–029; TS-011 TC-013, 031,
049; TS-012 TC-034, 035; TS-013 TC-036–047; TS-014 TC-072, 073; TS-015 TC-050; TS-016 TC-051, 052; TS-017 TC-053, 054, 056;
TS-018 TC-055; TS-019 TC-063, 064, 066; TS-020 TC-057, 058; TS-021 TC-065–067; TS-022 TC-050; TS-023 TC-059, 068;
TS-024 TC-060, 061, 068; TS-025 TC-062; TS-026 TC-069, 070; TS-027 TC-071; TS-028 TC-073.

## Refactoring

One: `anti_theft::insert_event` takes the device and records the alert (reason: every event must snapshot recipients and
create the command in its own transaction, and there are four call sites; risk: the `expire_rows` query also selects
`device_id`, covered by the existing anti-theft tests TC-001 to TC-045 of #145 which must still pass unchanged).
`tick`/`tick_periodically` gain a `Connections` parameter like `lock::tick`. Nothing else is refactored.

## Manual follow-ups

1. The code stages may edit only `src/**` and `tests/**`. This change also needs paths outside them: the migration
   `server/migrations/20261228140000_anti_theft_alerts.sql`, `server/static/*`, the three READMEs,
   `agent/module/lib/agent.sh` and `agent/tests/run.sh`. A human must allow those paths or apply them; the README
   tests (TC-073) and the migration-dependent tests fail until then.
2. The `FR-FGSERVICE-007/008`, `FR-AGENTPERM-001/004/005` texts are already annotated in their functional specs; the
   old manifest and agent tests listing `SEND_SMS`/`CALL_PHONE` as forbidden are updated by this change (TC-070, TC-071).
3. Human review is required (SMS, calls, permissions, SOS-adjacent). Verify on the reference device with the manual
   checklist: SMS received with the link, call hung up at 30 s, end alert without data. Check that the SIM's fixed
   dialing (`FR-FDN`) contains the alert numbers, or the SMS/calls will fail.
4. Rust test files and Kotlin test files outside the factory lock regex are locked by convention.
5. Alert numbers are personal data: nobody commits real ones; the server database and the locator's `files/` hold them.

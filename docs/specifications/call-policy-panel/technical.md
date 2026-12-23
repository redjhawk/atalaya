# Technical specification: call policy in the panel (server)

Functional specification: `functional.md` (this folder). Origin: issue #135 (parent #118). Builds on #131
(`docs/specifications/contact-sync/technical.md`, merged: `contacts`, `call_policies`, `call_policy.rs`,
`contact_sync.rs`, `CommandType::UpdateCallPolicy`). Test cases: `docs/changes/*-issue-135-*/testcases.md`. Decisions:
ADR 0003 (device identity only on the device listener; the panel routes never read the fingerprint header). No new
ADR. `SCOPE.md`: the page only reads the agenda photo; no call log exists. Single component: `server`; no
`contract.md` (no cross-component change; the locator's use of the routes is another issue).

## Tiers

| Tier | Change |
| --- | --- |
| Database | One additive migration: `commands.acked_at` and `devices.contacts_synced_at`. No new table. |
| Server (Rust) | `call_policy::show` (panel `GET`), new module `call_policy_panel` (state and photo reads), `contact_sync::sync` records the time, `commands::apply_ack` records the ack time, page handler and assets in `panel_assets`. |
| Device API | `GET /policies/{device}/call` unchanged; `POST /contacts/{device}/sync` also stores `synced_at`; the ack routes also store the ack time. No new device route, no response change. |
| Panel | New: `GET /call-policy/{device}` (page), `GET /policies/{device}/call`, `GET /policies/{device}/call-state`, `GET /contacts/{device}`. Link on the map page. |
| Browser (static JS/HTML/CSS) | New `call_policy.html`, `call_policy.js`, `call_policy.css`; one link in `map.html`/`map.js`. |
| Android app, agent | Not affected: the panel is server-only. |
| API contract | None in the repo; routes documented in `server/README.md` (FR-CALLPANEL-043). |

## Persistence and migration

New `server/migrations/20261223170000_call_policy_panel.sql` (later than the newest on `main`,
`20261222120000_contacts_and_call_policies.sql`):

```sql
-- Times the panel shows for the call policy (issue #135). NULL = unknown (before this change).
ALTER TABLE devices ADD COLUMN contacts_synced_at INTEGER;  -- Unix ms, server clock, last accepted contact sync
ALTER TABLE commands ADD COLUMN acked_at INTEGER;           -- Unix ms, server clock, when the ack was applied
```

- Both columns are nullable with no default: existing rows keep `NULL`, which the code reads as "not known"
  (FR-CALLPANEL-010, "Nunca"). Nothing is back-filled (no invented times).
- Why columns, not tables: one value per device and one per command; the device row and its commands are already
  deleted by `CHILD_DELETES`/the device deletion, so FR-CALLPANEL-042 holds with no change to `CHILD_DELETES`. `devices`
  is deleted last; a `device add` afterwards creates a fresh row with `NULL`.
- Migration is additive; rollback: the previous binary ignores both columns (it names its columns in every query; the
  implementer checks that no `SELECT *` on `devices` or `commands` breaks). Data at risk: none. No deletion.
- `last_contact` is never written by the new code (FR-CALLPANEL-017): the new `UPDATE`s name only the new columns.

## Server

### Recording the times

- `contact_sync::replace`: inside the existing `BEGIN IMMEDIATE` transaction, after the inserts and before `commit`,
  `UPDATE devices SET contacts_synced_at = ? WHERE id = ?` with `state.clock.now_ms()` (the `DeviceState` clock, same
  source as acks). `sync` passes `now` to `replace`. Same transaction: a failed sync changes neither the photo nor the
  time (FR-CALLPANEL-013). An empty list also sets it. Validation failures return before any write.
- `commands::apply_ack`: in the branch that moves `sent` → `ok`/`error` (`UPDATE commands SET status = ?`), set
  `acked_at = ?` (`now`) in the same statement, for every command type (the reads filter by type). `Unchanged`,
  `Conflict`, `NotFound`, `NotEnrolled` return before the write, so repeated and rejected acks never touch it
  (FR-CALLPANEL-009). The HTTP ack and the command connection both call `apply_ack` (`command_connection::receive_ack`
  passes `now`), so both record the time with no change in `command_connection.rs`.

### `GET /policies/{device}/call` (panel) — `call_policy::show`

`State<PanelState>`, `Result<Path<String>, PathRejection>`. Headers are never read. Undecodable path or no `devices`
row → `device_not_found()` (`404`). Otherwise `Json(stored(..))` (stored or default; the existing private `stored`).
Pool error or undecodable row → `database_unavailable()` (`503`). Writes nothing. Registered with
`get(call_policy::show).put(call_policy::change)` on the panel; the device router keeps `get(call_policy::query)` only,
so `PUT` there stays `405` (FR-CALLPOLICY-016, FR-CALLPANEL-040). Revoked devices have a row, so they answer `200`.

### `GET /policies/{device}/call-state` (panel) — `call_policy_panel::state`

1. Device existence as above (`404`).
2. Latest command:
   `SELECT status FROM commands WHERE device_id = ? AND type = 'UPDATE_CALL_POLICY' ORDER BY created_at DESC, id DESC LIMIT 1`.
   None → `NONE`; `pending`/`sent` → `PENDING`; `ok` → `APPLIED`; `error` → `ERROR`. Any other stored value is a
   database fault (`503`), as `CommandStatus::parse` elsewhere.
3. Last ack:
   `SELECT status, acked_at FROM commands WHERE device_id = ? AND type = 'UPDATE_CALL_POLICY' AND acked_at IS NOT NULL AND status IN ('ok','error') ORDER BY acked_at DESC, id DESC LIMIT 1`
   → `{"status", "at"}`, else `null`. A command acked before this change has `acked_at NULL` and is skipped
   (FR-CALLPANEL-010); the latest-command rule still counts it (TC-017).
4. `200` `{"state": ..., "last_ack": ...}` with exactly these fields (a `#[derive(Serialize)]` struct; `last_ack` is
   `Option<LastAck>` serialised as `null`). Both queries run in one read transaction (`pool.begin()`), so they see one
   snapshot. Writes nothing; `last_contact` untouched.

### `GET /contacts/{device}` (panel) — `call_policy_panel::contacts`

Device existence (`404`), then `SELECT contacts_synced_at FROM devices` and
`SELECT name, number FROM contacts WHERE device_id = ? ORDER BY position`, in one read transaction. `200`
`{"synced_at": <i64|null>, "contacts": [{"name","number"}]}` (structs derive `Serialize` with that field order). A
device that never synced has no rows and `NULL` → `{"synced_at":null,"contacts":[]}`. Registered with `get(..)` only:
another method gives `405` (FR-CALLPANEL-041). `POST /contacts/{device}/sync` stays unregistered on the panel (`404`).
Queries filter by `device_id`, so no other device's data is returned (FR-CALLPANEL-014).

### Page `GET /call-policy/{device}` — `panel_assets::call_policy_page`

Same shape as `map_page`: `Path(_device)` ignored, the same static `page(...)` with the same security headers
(`script-src 'self'`, no inline script; `connect-src 'self'` covers the fetches), `200` also for a device that does
not exist (the script reports it, FR-CALLPANEL-020). `ASSETS` gains `call_policy.js` and `call_policy.css`;
`CALL_POLICY_PAGE = include_bytes!("../static/call_policy.html")`. Not registered on the device router (`404`,
FR-CALLPANEL-040).

### Errors

| Route | Case | Response |
| --- | --- | --- |
| `GET /policies/{device}/call` (panel) | no such device / undecodable id | `404 device not found` |
| | ok (also revoked) | `200` policy |
| | database | `503 database unavailable` |
| `GET /policies/{device}/call-state` | same three | `404`, `200`, `503` |
| `GET /contacts/{device}` | same three | `404`, `200`, `503` |
| Page | any | `200` HTML (the device is checked by the script) |
| Any of the four on the device router (new three), `POST /contacts/{device}/sync` on the panel | | `404` |

Concurrency: reads are plain SELECTs in WAL; the writes added to `sync` and `apply_ack` ride on the existing
`BEGIN IMMEDIATE` transactions. Compatibility: no existing response changes; `PUT /policies/{device}/call` is
unchanged; an old locator is unaffected.

## Browser page

`server/static/call_policy.html` (Spanish, `lang="es"`, no inline script or style): header with the back link
`#back` (`← Mapa`, href set by the script to `/map/{device}`), `h1` «Política de llamadas», `#device`, and sections:
`#load-status` (loading / not found / load error; `role="status"`), `<form id="policy" hidden>` holding the three
radios (`name="mode"`, values `OFF`/`ALL_CONTACTS`/`EXPLICIT_LIST`, labels per FR-CALLPANEL-022), `#region`
(`maxlength` not set so invalid text can be typed and rejected by the script), `#contacts` list, `#agenda-note`,
`#others` list («Otros números permitidos») with remove buttons, `#number` + `#add` («Añadir»), `#mode-note`,
`#message`, `#save` («Guardar»); and `#apply-state`, `#synced`, `#last-ack` outside the form's `hidden` only after load.
`call_policy.js` (one IIFE, as `map.js`; device id from `location.pathname.slice('/call-policy/'.length)` decoded):

- Load: `Promise.all` of the three `GET`s (`/policies/{id}/call`, `/contacts/{id}`, `/policies/{id}/call-state`,
  `cache: 'no-store'`). Any `404` → «El device no existe», no form; other non-2xx or a network error → error message,
  no form (FR-CALLPANEL-019..021). Form and state stay hidden until all three arrive.
- Model: `allowed` = ordered array of numbers (from the policy, no duplicates), `contacts` from the photo (rows keep
  order). Row checkbox checked iff `allowed` has its number; toggling a row adds/removes the number and re-renders
  every row with that number (FR-CALLPANEL-025). «Otros» = `allowed` entries not in the photo, in `allowed` order.
  Added numbers append to `allowed`. Save sends `allowed` in that order (TC-056: checked Ana first, then added
  number). Validation `^\+[1-9][0-9]{1,14}$` (the `is_e164` rule), region `^[A-Z]{2}$`, maximum `1000`.
- Save: `PUT` once, `Content-Type: application/json`, body `{"mode","allowed_numbers","default_region"}`; the button
  is disabled until the request settles (FR-CALLPANEL-036). On `200` show «Política guardada» (the text contains
  «guardó» as the flow says: «La política se guardó.»), render the returned policy, `GET` call-state again and render.
  On other status or network error show «No se guardó…» and keep the form state.
- Dates: `new Date(ms)` local fields formatted `DD/MM/YYYY HH:MM` (zero padded). Texts per FR-CALLPANEL-037..039,
  «Nunca», «Ninguno», «N contactos» (`1 contacto` singular allowed; the tests use 0 and 2).
- No control edits contacts; the only non-GET request is the `PUT` (FR-CALLPANEL-031).
- All DOM text set with `textContent`, never `innerHTML` (names come from the device).

`map.html` gains `<a id="call-policy" href="/call-policy/">Política de llamadas</a>`; `map.js` sets its href to
`/call-policy/` + `encodeURIComponent(deviceId)` next to its existing id handling. `map.css`/`call_policy.css` style
them; no script in markup.

## Documentation

`server/README.md`: add a section for the page and the three panel routes: listener (panel; `GET /policies/{device}/call`
also on the device API), fields `state`, `last_ack`, `synced_at`, `contacts` and when each is `null`, the four states
and when each is given, codes `200`, `404` (no such device), `503` (database), the statement that the panel cannot
change the agenda and the server keeps no call log, and only fake values (`dev-a`, `+15555550101`). `TC-064` checks the
literals listed in the test cases. `docs/GLOSSARY.md`: if «estado de aplicación» or «último ack» is missing, a human
adds it (outside the code stages' paths; manual follow-up; tests do not depend on it).

## Files to change

All paths are under `server/`.

| File | Change |
| --- | --- |
| `migrations/20261223170000_call_policy_panel.sql` | new, as above |
| `src/contact_sync.rs` | `sync` passes `state.clock.now_ms()`; `replace` sets `devices.contacts_synced_at` |
| `src/commands.rs` | `apply_ack` sets `acked_at` when it moves `sent` to `ok`/`error` |
| `src/call_policy.rs` | `show` (panel `GET`) |
| `src/call_policy_panel.rs` | new: `state`, `contacts` |
| `src/panel_assets.rs` | `call_policy_page`, `CALL_POLICY_PAGE`, two assets |
| `src/lib.rs` | `pub mod call_policy_panel;` four panel routes (`get(show).put(change)`) |
| `static/call_policy.html`, `call_policy.js`, `call_policy.css` | new page |
| `static/map.html`, `static/map.js` | link «Política de llamadas» |
| `README.md` | documentation |
| `docs/GLOSSARY.md` (repo root, outside the code stages) | manual follow-up, optional |

No new dependency; `Cargo.toml` unchanged.

## Tests (test case → file)

Extend `tests/common/mod.rs` with builders for the panel GETs, a reader of `devices.last_contact`, and a way to seed
`last_contact`, `contacts_synced_at` and `acked_at` by SQL. Browser cases use `tests/browser/mod.rs` (page, gate,
`route`, `requests`, `set_offline`, UTC timezone, frozen clock); the implementer extends it with a view of the call policy
page as `map_browser`/`status_browser` do.

| Test file | TCs |
| --- | --- |
| `tests/call_policy_panel_policy.rs` (in process) | TC-001..TC-006 |
| `tests/call_policy_panel_state.rs` (in process; WebSocket acks use `routers` as `call_policy_ws.rs`) | TC-007..TC-020 |
| `tests/call_policy_panel_contacts.rs` (in process) | TC-021..TC-028 |
| `tests/call_policy_panel_listeners.rs` (in process) | TC-029..TC-031 |
| `tests/call_policy_panel_deletion.rs` (in process; extends `device_deletion` setup) | TC-032, TC-033 |
| `tests/call_policy_panel_page.rs` (in process, page served; for the map page and this page the assertions are on the static HTML: link `href="/call-policy/"` completed by script, labels, ids) | TC-035 |
| `tests/call_policy_panel_browser.rs` (headless Chrome: load, display, choose, save) | TC-034, TC-036..TC-063, TC-065, TC-067 |
| `tests/call_policy_panel_readme.rs` | TC-064 |
| `tests/call_policy_panel_feature_path.rs` (in process) | TC-066 |

Notes: TC-035 and TC-034 assert the per-device link in the browser (the script completes the href); the static body check
uses the literals `/call-policy/` and `/map/` prefixes. TC-017 inserts `commands` rows with `acked_at NULL` by SQL.
TC-018 seeds `devices.last_contact = 1600000000000`, saves via the panel and acks through the WebSocket, then reads the
device list. The "server fails" browser cases use the gate in front of the server (status override) as in the other
browser tests; the database-closed cases (`503`) close the pool. Browser tests that need no Chrome are not possible; they
follow the existing skip/launch rules of `tests/browser/mod.rs`.

## Requirement map

| TS | Covers | Statement |
| --- | --- | --- |
| TS-CALLPANEL-001 | FR-CALLPANEL-001, 002, 014..016 | `call_policy::show` on the panel; existence check, stored or default policy, `404`/`503`. |
| TS-CALLPANEL-002 | FR-CALLPANEL-003..010, 017 | `call_policy_panel::state` from the latest command and the latest `acked_at`; `apply_ack` sets `acked_at` only on the `sent`→final move. |
| TS-CALLPANEL-003 | FR-CALLPANEL-011..013, 017 | `contacts_synced_at` set inside the sync transaction; `GET /contacts/{device}` reads photo and time in one transaction. |
| TS-CALLPANEL-004 | FR-CALLPANEL-040, 041 | Routes only in `panel_routes` (policy `GET` also on the device router as before); no panel route writes contacts. |
| TS-CALLPANEL-005 | FR-CALLPANEL-042 | Columns live on `devices` and `commands`; the existing deletion removes them. |
| TS-CALLPANEL-006 | FR-CALLPANEL-018..021, 037..039 | Page, assets, navigation link, loading/not found/error states, state and date texts. |
| TS-CALLPANEL-007 | FR-CALLPANEL-022..031 | Form model: radios, region, contact rows by number, «Otros», «Añadir» validation and limit, note, no contact controls. |
| TS-CALLPANEL-008 | FR-CALLPANEL-032..036 | Save: region check, one `PUT`, re-read state, error handling, disabled button. |
| TS-CALLPANEL-009 | FR-CALLPANEL-043 | `server/README.md`. |

## Refactoring

None. `call_policy::stored` is reused as is (private to its module, so `show` lives there); the new reads sit in a
new module to keep `call_policy.rs` about the policy value.

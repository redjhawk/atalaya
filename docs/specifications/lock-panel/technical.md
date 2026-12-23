# Technical specification: lock page of the panel

Functional specification: `functional.md` (this folder). Origin: issue #130 (part of #118). Test cases:
`docs/changes/2026-12-23-0812-issue-130-118-mostrar-el-calendario-de-franjas-y/testcases.md` (TC-001 to TC-061).
Builds on `docs/specifications/lock-schedules/technical.md` (#127: the panel routes, `lock_state`, `lock_control`,
`commands.reason`), `live-map` (visibility and timer handling in the page) and `device-list`, all on `main`.

No prerequisite is missing. No new dependency. The change is inside one component, `server`. The panel HTTP contract the page uses is
written in `contract.md` (this folder); the only API change is one added field of an existing panel response.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | New page `GET /lock/{device}`. `GET /policies/{device}/lock-state` gains `last_command`. Other panel routes unchanged. |
| Server HTTP, device API | Not affected: ack request and response are as before; only what the server stores changes. No lock page route. |
| Server persistence (SQLite) | One migration: `commands.acked_at` (nullable). |
| Server static files | New `lock.html`, `lock.js`, `lock.css`; links added to `devices.js` and `map.html`. |
| Locator app | Not affected (the ack it sends is unchanged). |
| Magisk agent | Not affected. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-LOCKPANEL-001 | FR-LOCKPANEL-027, 029 | Migration `server/migrations/20261223100000_command_acked_at.sql`: `ALTER TABLE commands ADD COLUMN acked_at INTEGER;` (Unix ms, server clock, `NULL` for every existing row and every command not yet acked). `commands::apply_ack` writes it in the same `UPDATE` that moves `sent` to `ok`/`error`: `UPDATE commands SET status = ?, acked_at = ? WHERE id = ?` with the `now` it already receives. The `Unchanged`, `Conflict`, `NotFound` and `NotEnrolled` paths do not write, so a repeated or rejected ack, by HTTP or WebSocket (both call `apply_ack`), keeps the stored value. The column is written for every command type; only `LOCK`/`UNLOCK` expose it. |
| TS-LOCKPANEL-002 | FR-LOCKPANEL-028, 030 | `lock.rs::read_state` also reads the last lock command: `SELECT id, type, reason, status, created_at, acked_at FROM commands WHERE device_id = ? AND type IN ('LOCK', 'UNLOCK') ORDER BY created_at DESC, id DESC LIMIT 1`. Any `reason` and any `status`. Annulled commands are deleted rows (FR-LOCK-035), so they do not appear. Read with the same connection as the rest of `read_state` (read-only, no transaction). |
| TS-LOCKPANEL-003 | FR-LOCKPANEL-028, 029 | `LockState` gets `last_command: Option<LastCommand>` (serialised as `null` when `None`, never omitted). `LastCommand` is a new struct in `lock.rs` with exactly `id: i64`, `type` (`CommandType`), `reason` (`Reason`), `status` (`CommandStatus`), `created_at: i64`, `acked_at: Option<i64>` (`null`, never omitted). It is built from the row with the existing `CommandType`/`Reason`/`CommandStatus` parsers; an unknown value is a database fault (`503`) as in `Command::from_row`. `commands::Command` and every other response stay as they are (no `acked_at` there). `acked_at` is returned as stored: `null` for `pending`/`sent` and for a legacy `ok`/`error` row. |
| TS-LOCKPANEL-004 | FR-LOCKPANEL-030 | A re-enrolled device has no commands: device deletion already deletes the device's `commands` rows (`device_deletion.rs`); the test checks it. If a table were missed, the fix is part of this change. The `404` for an unknown device is unchanged (`device_exists` runs first). |
| TS-LOCKPANEL-005 | FR-LOCKPANEL-023 | `panel_assets.rs`: `const LOCK_PAGE = include_bytes!("../static/lock.html")`, `pub async fn lock_page(Path(_device))` returning `page(LOCK_PAGE)` (same headers and CSP as the map), assets `lock.js` and `lock.css` in `ASSETS`. `lib.rs::panel_routes` adds `.route("/lock/{device}", get(panel_assets::lock_page))`. Nothing is added to `device_routes`, so the page and its files are `404` on the device listener. The page is served for any id; the script reports an unknown device (FR-LOCKPANEL-022). |
| TS-LOCKPANEL-006 | FR-LOCKPANEL-024 | `devices.js::item` adds, after the map link, `<a class="lock" href="/lock/{encodeURIComponent(id)}">Bloqueo</a>`. The map link keeps its `class="name"` and href. |
| TS-LOCKPANEL-007 | FR-LOCKPANEL-025 | `map.html` header gets `<a href="#" id="lock-link">Bloqueo</a>`; `map.js` sets its `href` to `/lock/{encodeURIComponent(device)}` where it already sets `#device` from the URL. (An empty static `href` is replaced before the user can use it; the test reads the final href.) |
| TS-LOCKPANEL-008 | FR-LOCKPANEL-026 | `lock.js` sets `#map-link` (text «← Mapa») to `/map/{encodeURIComponent(device)}`; the device id is read from the last path segment, as `map.js` does. |
| TS-LOCKPANEL-009 | FR-LOCKPANEL-001 to 004, 020 to 022 | Schedules in `lock.js`: on load `GET /policies/{device}/lock-schedules` (`cache: 'no-store'`). `404` → unknown-device state (FR-LOCKPANEL-022: message, no editor, no buttons, no state, no polling). Other failure or invalid body → «no se pudieron cargar las franjas», editor hidden. `200` → the in-memory `draft` list (copy of the response) rendered as an editor: per schedule seven day checkboxes (labelled «lun»…«dom»), two `<input type="time">`, an enabled checkbox, «Quitar»; below, «Añadir franja» and «Guardar franjas». A read-only list is also shown for the saved set: days in week order with abbreviations, `HH:MM – HH:MM`, «(día siguiente)» when `start > end` (string compare of zero-padded `HH:MM`), «habilitada»/«deshabilitada»; empty → «Sin franjas de bloqueo». Editing only touches `draft`; nothing is requested until «Guardar franjas». |
| TS-LOCKPANEL-010 | FR-LOCKPANEL-005 to 010 | Save: `PUT /policies/{device}/lock-schedules` with `{"schedules": draft}`, days emitted in week order (`mon`…`sun`, the identifiers #127 defines), `start`/`end` as `HH:MM`. While in flight the button is `disabled` and the indicator says «Guardando…». `200` → `draft` and the saved list are replaced by the response, «Franjas guardadas», then one `lock-state` request (TS-LOCKPANEL-013). `400` → «No se guardaron las franjas: » + response text, `draft` kept. Other status or network error → «No se pudieron guardar las franjas.», `draft` kept. In every case the button is enabled again; each new save replaces the indicator. The empty list is a valid body (clears). |
| TS-LOCKPANEL-011 | FR-LOCKPANEL-011 to 016 | Manual lock: «Bloquear ahora» → `POST /policies/{device}/lock`, «Desbloquear ahora» → `POST /policies/{device}/unlock`, no body. Both are always rendered (unless the device is unknown) and both `disabled` while one request is in flight, with «Enviando la orden…». Response `201`/`200` with a command: `status` `sent` → «Orden enviada al device; espera su confirmación.»; otherwise → «El device no está conectado; la orden se le enviará cuando se conecte.» Then one `lock-state` request. Any other status or network error → «No se pudo enviar la orden.», state shown unchanged. Buttons are enabled again after the response; a new press replaces the message. |
| TS-LOCKPANEL-012 | FR-LOCKPANEL-017 to 019, 031, 032 | Rendering of a `lock-state` body in `lock.js` (pure function of the body, replacing only the state section): «Bloqueado»/«Normal»; origin «por franja» (`SCHEDULE`) / «manual» (`MANUAL`); `since` as `dd/mm/aaaa hh:mm` (browser zone, same `formatTime` as `devices.js`); `origin` and `since` `null` → «El device aún no ha confirmado ningún bloqueo.» with no origin or time. «Estado deseado: Bloqueado»/«Normal». Policy: `state === desired` → «Política: aplicada»; else `last_command?.status === 'error'` → «Política: no aplicada (el device respondió con error)»; else «Política: pendiente». Last command: «Bloquear»/«Desbloquear», «por franja»/«manual», «pendiente»/«enviado»/«ok»/«error», creation time; `acked_at` not `null` → ack time and result («ok»/«error»); `acked_at` `null` with `pending`/`sent` → «Sin ack todavía»; `acked_at` `null` with `ok`/`error` → no ack text; `last_command` `null` → «Sin comandos de bloqueo». Built with DOM nodes and `textContent` only. |
| TS-LOCKPANEL-013 | FR-LOCKPANEL-014, 007, 017, 020, 021 | State load: `GET /policies/{device}/lock-state` with `cache: 'no-store'`, at page open, after a successful save, after a manual order response, and from the refresh. Failure of the first load → «No se pudo cargar el estado.» and no state section; the manual buttons stay. A later failure (TS-LOCKPANEL-014) keeps the last rendering. Responses are applied in request order: a counter `stateSeq` is taken at each request and a response older than the last applied one is dropped. While neither load has answered, «Cargando franjas…» / «Cargando estado…» show and go away independently. |
| TS-LOCKPANEL-014 | FR-LOCKPANEL-033 to 035 | Refresh as `map.js` polls (TS-LIVEMAP-001, 008, 009, 014): one timer `setTimeout(refresh, 10000)` armed after the first state answer (success or failure) and after each refresh answer, only when `document.visibilityState === 'visible'` and the device exists; `clearTimeout` before arming, one timer and one in-flight refresh at most. `visibilitychange` to `hidden` clears the timer; to `visible` clears it and refreshes at once, which re-arms the cycle. A refresh calls the state load only: it never requests schedules and never touches `draft`, the saved list, the save indicator or the manual-order message. A refresh that fails shows «No se pudo actualizar el estado.» in its own element and keeps the last rendering; the next success removes it. `404` on any state load sets the unknown-device state and stops the timer. `lock.js` calls `setTimeout`, `clearTimeout`, `Date` and `document.visibilityState` through the globals at each call, so the existing browser driver's manual clock and visibility control work as for the map. |
| TS-LOCKPANEL-015 | FR-LOCKPANEL-023 | `lock.html`: `<html lang="es">`, `<title>Atalaya · Bloqueo</title>`, the device id shown in `<h1 id="device">` by `lock.js`, no inline script or `<style>`, only `/static/lock.css` and `/static/lock.js`. Layout of `lock.css`: single column, `flex-wrap`, controls reachable at 360 px without horizontal scroll of the body (TC-061). Controls are native `<button>`, `<input>`, `<a>`: keyboard operable. |
| TS-LOCKPANEL-016 | all | `server/README.md` documents the `/lock/{device}` page, the 10 s refresh, and `last_command` (fields, `acked_at` `null` rules) in the `lock-state` section, and the migration in the persistence notes. |

## Interfaces

### `GET /policies/{device}/lock-state` (panel), changed

Existing fields keep the FR-LOCK-055 meaning. `last_command` is new and always present.

```json
{ "state": "LOCKED", "origin": "MANUAL", "since": 1700000005000, "desired": "LOCKED",
  "last_command": { "id": 9, "type": "LOCK", "reason": "manual", "status": "ok",
                    "created_at": 1700000000000, "acked_at": 1700000005000 } }
```

```json
{ "state": "NORMAL", "origin": null, "since": null, "desired": "NORMAL", "last_command": null }
```

Status codes and errors: `200`; `404` unknown device (same body as before); `503` database fault. `Cache-Control`
and listener are as before. `since` and `acked_at` come from the same clock reading in the ack transaction for an
`ok` ack but are independent columns. Compatibility: an added field; readers that ignore unknown fields (the
locator does not read this route) are unaffected.

### Page `GET /lock/{device}` (panel)

`200 text/html; charset=utf-8`, headers as `map_page`. Requests the page makes, all panel routes: `GET`/`PUT`
`/policies/{device}/lock-schedules`, `POST /policies/{device}/lock|unlock`, `GET /policies/{device}/lock-state`.

## Persistence and migration

Migration `20261223100000_command_acked_at.sql` (later than `20261222100000_lock_schedules.sql`). Additive and
nullable: existing rows get `NULL`; no data is rewritten or deleted. Rollback: the column is ignored by older code,
so redeploying the previous binary is enough; dropping it is not needed (`ALTER TABLE ... DROP COLUMN` is available
if wanted, it loses only ack times). Data at risk: none. Not a hard-to-undo change.

## Concurrency

`apply_ack` already runs in a `BEGIN IMMEDIATE` transaction; the new column is written in the same statement as the
status, so `status` and `acked_at` change together and a reader sees both or neither. `read_state` is a set of reads
on one connection; a command acked between its reads can show `desired` computed before and `last_command` after,
which the next refresh corrects (10 s). The page keeps one timer and one in-flight refresh (TS-LOCKPANEL-014) and
drops stale state responses (TS-LOCKPANEL-013).

## Errors

| Case | Result |
| --- | --- |
| Unknown device (any panel route) | `404`; page shows FR-LOCKPANEL-022. |
| Invalid schedules | `400` with text; page shows it (FR-LOCKPANEL-008). |
| Database fault | `503`; page: «no se pudo…» messages, last state kept. |
| Unknown stored value in a lock command | `503` (database fault), as for other rows. |

## Files to change

| File | Change |
| --- | --- |
| `server/migrations/20261223100000_command_acked_at.sql` | New, TS-LOCKPANEL-001. |
| `server/src/commands.rs` | `apply_ack` writes `acked_at`. |
| `server/src/lock.rs` | `LastCommand`, `LockState.last_command`, query in `read_state`. |
| `server/src/panel_assets.rs` | `LOCK_PAGE`, `lock_page`, assets `lock.js`, `lock.css`. |
| `server/src/lib.rs` | Route `/lock/{device}` on the panel. |
| `server/static/lock.html`, `lock.js`, `lock.css` | New page. |
| `server/static/devices.js` | «Bloqueo» link. |
| `server/static/map.html`, `server/static/map.js` | «Bloqueo» link. |
| `server/README.md` | TS-LOCKPANEL-016. |
| `server/tests/lock_panel.rs`, `lock_panel_page.rs`, `lock_panel_readme.rs`, `lock_panel_browser.rs` | New tests. |
| `server/tests/device_list_browser.rs` | Only if an existing assertion counts links per entry; otherwise unchanged. |

## Test files

| File | Test cases | Level |
| --- | --- | --- |
| `server/tests/lock_panel.rs` | TC-001 to TC-013, TC-020 to TC-022 | integration (routers in process, temporary SQLite; WS ack through `tests/common/ws.rs`; TC-010 inserts a legacy row directly) |
| `server/tests/lock_panel_page.rs` | TC-014 to TC-019 | integration (page, assets, listener separation, links in served files) |
| `server/tests/lock_panel_readme.rs` | TC-023 | readme test as `lock_readme.rs` |
| `server/tests/lock_panel_browser.rs` | TC-024 to TC-061 | browser (headless Chrome, real server binary; response stubs through the driver's `route`/`Rule` for TC-045, TC-048, TC-054, TC-057, TC-058; manual clock and `set_visible` from `tests/browser/mod.rs` for TC-051 to TC-055, TC-050) |

Existing driver features (manual clock, visibility, request counting, holding and failing routes) are used as they
are; extend `server/tests/browser/mod.rs` only if a case needs a helper that is missing (for example, setting the
browser time zone for TC-039, or a 360 px viewport for TC-026 and TC-061). Locked test files are not edited by later
stages.

## Refactoring

None. `read_state` and `apply_ack` get additions only; their behaviour for existing fields is unchanged (TC-013).

## Manual follow-ups

1. The code stages may edit only `src/**` and `tests/**` (relative to `server/`), but this change needs
   `server/migrations/` and `server/static/` too (the migration, the page, two links). A human must allow those
   paths for the server component, or apply those files. The tests do not depend on this beyond running against the
   full change.
2. CI: browser tests need Chromium, as the existing ones do.
3. The feature path (`feature-path.md`) is checked on the running server by a human or the verify stage; the 10 s
   refresh is real time there.

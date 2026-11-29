# Technical specification: panel map with last position and trace per day

Functional specification: `functional.md` (this folder). Origin: issue #14 (parent #2). Use cases:
`docs/use-cases/location-map/`. Test cases:
`docs/changes/2026-11-28-1718-issue-14-server-panel-con-mapa-ultima-posicion-y/testcases.md`.
Decisions: ADR 0003 (the fingerprint header is trusted on the device listener only; the panel never
reads it).

## Prerequisite: #12 merged first

This change reads the `devices` and `fixes` tables, and its tests enrol devices with the CLI and send
fixes with `POST /telemetry/{device}`. All of that is delivered by #12 (branch `ai-dev/issue-12`,
PR #36), which is not in `main` yet. The code stages build on top of #12; they never re-create its
tables, CLI or route. If, when the tests stage starts, this branch does not contain #12's
`server/migrations/20261128000000_devices_and_fixes.sql`, `server/src/telemetry.rs`,
`server/src/devices.rs`, `server/src/cli.rs` and `server/tests/common/mod.rs`, the stage writes
`blocked.md` naming this prerequisite (manual follow-up 1).

Names used below from #12: `devices (id, name, fingerprint, last_contact)`,
`fixes (id INTEGER PRIMARY KEY, device_id, lat, lon, acc, ts, prov, received_at)`,
`device_router(pool, fingerprint_header)`, `panel_router(pool)`, and the test helpers `Db`, `Cli`,
`ServerProcess`, `free_port`, `request`, `send`, `post_fix`, `FP_A`, `FP_B`, `FP_F`, `HEADER`.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | New `GET /locations/{device}`, `GET /map/{device}`, `GET /static/{*path}`. |
| Server HTTP, device API | Not affected: no route added, so every route of this change is `404` there by construction (FR-MAP-025). |
| Server persistence (SQLite) | Read only. One new migration adds an index on `fixes (device_id, ts)`. |
| Server static files (`server/static/`) | New: the map page (HTML, JS, CSS) and the vendored Leaflet 1.9.4 files, embedded in the binary. |
| Locator app (`apps/locator/`) | Not affected: the fix format is #12's. |
| Agent (`agent/`) | Not affected. |

No new dependency. Embedding uses `include_bytes!`; the JSON uses `serde`/`serde_json` through
`axum::Json`; the query string uses `axum::extract::Query` (already in axum's default features).
Leaflet is a static file, not a crate. The browser tests drive the Chromium binary installed on the
runner through its DevTools pipe with only `std` and `serde_json` (see "Browser tests").

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-MAP-001 | FR-MAP-001, FR-MAP-004, FR-MAP-005 | `GET /locations/{device}` on `panel_router` selects `lat, lon, acc, ts, prov FROM fixes WHERE device_id = ? AND ts >= ? AND ts < ? ORDER BY ts, id` and answers `200` with `{"fixes": [...]}` (`[]` when no row). |
| TS-MAP-002 | FR-MAP-002 | Ties on `ts` are ordered by `fixes.id`, the rowid assigned at insert. #12 inserts under `BEGIN IMMEDIATE`, so `id` order is reception order; fixes are never deleted, so no rowid is reused. |
| TS-MAP-003 | FR-MAP-003 | Each fix serialises from `struct FixOut { lat: f64, lon: f64, acc: f64, ts: i64, prov: String }` with exactly those five keys. |
| TS-MAP-004 | FR-MAP-006 | `from` and `to` are parsed by one function: present, non-empty, only ASCII digits `0-9`, parsed as `i64` (overflow fails), and `to > from`. Any failure, including a query string that `Query` rejects (e.g. a repeated `from`), is `400`. Parsing happens before any database access. |
| TS-MAP-005 | FR-MAP-007 | After valid parameters, `SELECT 1 FROM devices WHERE id = ?` with no row is `404`. A revoked device (`fingerprint IS NULL`) still has its row and is served. |
| TS-MAP-006 | FR-MAP-008 | Any `sqlx` error (including a closed pool) is `503`, body `database unavailable\n`. |
| TS-MAP-007 | FR-MAP-009 | No panel handler reads any request header; the panel router has no access to the configured fingerprint header. |
| TS-MAP-008 | FR-MAP-010 | The handler runs only `SELECT` statements. |
| TS-MAP-009 | FR-MAP-011 – FR-MAP-021 | `GET /map/{device}` answers `200`, `text/html; charset=utf-8`, with one constant HTML document (the same bytes for every `{device}`). `static/map.js` reads the device id from `location.pathname` and does all loading and drawing in the browser. |
| TS-MAP-010 | FR-MAP-011, FR-MAP-012, FR-MAP-017 | The selected day is a local date `(y, m, d)`; its range is `from = new Date(y, m - 1, d).getTime()`, `to = new Date(y, m - 1, d + 1).getTime()`, so a DST day is 23 h or 25 h long. |
| TS-MAP-011 | FR-MAP-013 – FR-MAP-016, FR-MAP-018 | Drawing: all fix layers live in one `L.layerGroup`, cleared before every load. The last element of `fixes` gets an `L.marker` and an `L.circle` of `radius: acc`; with two or more fixes an `L.polyline` joins them in response order; then `fitBounds` over the trace and the circle bounds. |
| TS-MAP-012 | FR-MAP-017, FR-MAP-021 | Every load takes a sequence number; a response whose number is not the latest is dropped, so a late response never draws another day. |
| TS-MAP-013 | FR-MAP-019 – FR-MAP-021 | One status element shows exactly one state: `loading`, `fixes`, `empty`, `unknown-device` or `error`, with the texts in "Page contract". |
| TS-MAP-014 | FR-MAP-022 | Tile layer `https://tile.openstreetmap.org/{z}/{x}/{y}.png`, `maxZoom: 19`, attribution `&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors`, which renders as "© OpenStreetMap contributors". No key, no query string, no subdomains. |
| TS-MAP-015 | FR-MAP-023 | The page references only same-origin absolute paths under `/static/`. The page response carries a `content-security-policy` that allows scripts, styles and fetches from `'self'` only and images from `'self'`, `data:` and `https://tile.openstreetmap.org`. |
| TS-MAP-016 | FR-MAP-024 | The page, `map.js`, `map.css` and every Leaflet file are compiled into the binary with `include_bytes!`; nothing is read from disk at run time. |
| TS-MAP-017 | FR-MAP-025 | The three routes are added to `panel_router` only; `device_router` is unchanged. |
| TS-MAP-018 | FR-MAP-001, FR-MAP-002 | Migration `20261129180000_fixes_by_device_ts.sql` adds `CREATE INDEX fixes_by_device_ts ON fixes (device_id, ts);` so the range query and its `ORDER BY ts, id` use the index (the rowid is part of every index entry). |
| TS-MAP-019 | FR-MAP-026 | `server/README.md` documents the route, the page, the static files, the index and the browser tests. |

## Components

### `server/src/locations.rs` (new)

- `pub async fn list(State<SqlitePool>, Path<String>, Result<Query<RangeQuery>, QueryRejection>) -> Response`.
- `#[derive(Deserialize)] struct RangeQuery { from: Option<String>, to: Option<String> }`. Unknown
  parameters are ignored (serde default), so `device=` or `limit=` change nothing.
- `struct Range { from: i64, to: i64 }` and `fn Range::parse(from: Option<&str>, to: Option<&str>) -> Option<Range>`
  implementing TS-MAP-004. `+5`, ` 5`, `5 `, `-1`, `1.5`, `1e3`, `abc` and `""` all fail; `007` is 7.
- `#[derive(Serialize)] struct Fixes { fixes: Vec<FixOut> }`, `#[derive(Serialize)] struct FixOut`
  (TS-MAP-003).
- The `{device}` path segment is not validated against #12's id rules: an id that cannot exist finds
  no row and gets `404`.

### `server/src/panel_assets.rs` (new)

- `const MAP_PAGE: &[u8] = include_bytes!("../static/map.html");`
- `const ASSETS: &[(&str, &str, &[u8])]`: `(path under /static/, content type, bytes)` for every file
  below. Content types: `.js` → `text/javascript; charset=utf-8`, `.css` → `text/css; charset=utf-8`,
  `.png` → `image/png`.
- `pub async fn map_page(Path<String>) -> Response`: `200`, `content-type: text/html; charset=utf-8`,
  the CSP of TS-MAP-015, `x-content-type-options: nosniff`, `cache-control: no-cache`. The path value
  is ignored.
- `pub async fn asset(Path<String>) -> Response`: the `ASSETS` entry with that exact path → `200` with
  its content type, `x-content-type-options: nosniff`, `cache-control: no-cache`; any other path →
  `404`. No file system access, so no path traversal.

CSP value, one header:

```
default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: https://tile.openstreetmap.org; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

`style-src` allows `'unsafe-inline'` so that markup Leaflet inserts with `style` attributes is never
blocked; no script and no `<style>` element is inline in the page.

### `server/src/lib.rs`

- `pub mod locations; mod panel_assets;`
- `panel_router(pool)` keeps its signature and gains:
  `.route("/locations/{device}", get(locations::list))`,
  `.route("/map/{device}", get(panel_assets::map_page))`,
  `.route("/static/{*path}", get(panel_assets::asset))`.
- `device_router` is not touched.

### `server/static/` (new)

| File | Content |
| --- | --- |
| `map.html` | The page (see "Page contract"). |
| `map.js` | Plain script (no module, no build step), `'use strict'`. |
| `map.css` | Layout: control bar on top (`flex-wrap: wrap`), map filling the rest of the viewport; no horizontal overflow at 360 px. |
| `leaflet/leaflet.js` | Leaflet 1.9.4 `dist/leaflet.js`, unmodified. |
| `leaflet/leaflet.css` | Leaflet 1.9.4 `dist/leaflet.css`, unmodified. |
| `leaflet/images/marker-icon.png`, `marker-icon-2x.png`, `marker-shadow.png`, `layers.png`, `layers-2x.png` | Leaflet 1.9.4 `dist/images/`, unmodified. |
| `leaflet/LICENSE` | Leaflet's BSD-2-Clause licence, kept with the files; not served. |

Served paths are `/static/<file>` (`/static/leaflet/leaflet.js`, `/static/leaflet/images/marker-icon.png`,
...). `leaflet.css` references `images/...` relatively, and Leaflet finds its default icon path from
that CSS, so the images resolve to `/static/leaflet/images/` with no configuration.

The code stage copies the files from the official Leaflet 1.9.4 release (the `leaflet@1.9.4` npm
package `dist/` or the GitHub release archive) byte for byte. It never writes Leaflet from memory. If
it cannot download them, it writes `blocked.md` (manual follow-up 2).

### `server/migrations/20261129180000_fixes_by_device_ts.sql` (new)

```sql
-- Range reads of one device's fixes by device time (issue #14).
CREATE INDEX fixes_by_device_ts ON fixes (device_id, ts);
```

## Data flow

### `GET /locations/{device}?from=&to=` (panel listener)

1. `Query` extraction. A rejection → `400`.
2. `Range::parse`; `None` → `400`. No database access yet, so an unknown device with bad parameters is
   `400` (FR-MAP-006).
3. `SELECT 1 FROM devices WHERE id = ?`; no row → `404`; error → `503`.
4. The range `SELECT` of TS-MAP-001; error → `503`.
5. `200`, `axum::Json(Fixes { .. })` (`content-type: application/json`), plus
   `cache-control: no-store`: location data is never kept by the browser or the edge.

Steps 3 and 4 are two reads on the pool, not one transaction. No route deletes a device, so a device
seen in step 3 still exists in step 4; a fix committed between them is either included or not, which
is the same as it arriving a moment later.

### `GET /map/{device}` (panel listener) and the browser

1. The server returns the constant page (TS-MAP-009).
2. The browser loads `/static/leaflet/leaflet.css`, `/static/map.css`, `/static/leaflet/leaflet.js`,
   `/static/map.js` from the panel.
3. `map.js` on start:
   - `deviceId = decodeURIComponent(location.pathname.slice("/map/".length))`; shown with
     `textContent` in `#device`.
   - Creates the map in `#map` with the tile layer (TS-MAP-014) and `setView([0, 0], 2)`, and the
     fix `layerGroup`. Assigns the map to `window.atalayaMap` (test hook, see below).
   - Selected day = today from `new Date()` (local); sets `#day.value` to `YYYY-MM-DD`; calls `load()`.
4. `load()`:
   1. `seq += 1`; clears the layer group; hides `#last`; status `loading`.
   2. `fetch("/locations/" + encodeURIComponent(deviceId) + "?from=" + from + "&to=" + to)` with the
      day range (TS-MAP-010).
   3. When the response arrives and `seq` is still the same:
      - `200` and `Array.isArray(body.fixes)`: empty → status `empty`; otherwise draw (TS-MAP-011),
        set `#last-time` and `#last-acc`, show `#last`, status `fixes`.
      - `404` → status `unknown-device`.
      - Any other status, a rejected `fetch`, or a body that is not the expected JSON → status
        `error`.
   4. A response with an older `seq` is ignored, whatever its outcome.
5. Day changes:
   - `#day` `change` event: parse `YYYY-MM-DD`; an empty or invalid value restores the previous
     selected day in the input and does not load; otherwise select it and `load()`.
   - `#prev` / `#next` `click`: `new Date(y, m - 1, d ∓ 1)` → new `(y, m, d)`, update `#day.value`,
     `load()`. They are `<button type="button">`, so Enter and Space activate them.
6. Fitting (TS-MAP-011): `bounds = L.latLngBounds(points).extend(circle.getBounds())` after the
   circle is added to the map, then `map.fitBounds(bounds, { padding: [24, 24], maxZoom: 18 })`.
   With one fix and `acc` 0 the bounds are a point and the map shows it at zoom 18.

Formatting: `#last-time` is `HH:MM:SS` from `getHours()`, `getMinutes()`, `getSeconds()` of
`new Date(ts)`, each zero-padded to two digits (no `toLocaleTimeString`, whose output depends on the
browser locale). `#last-acc` is `Math.round(acc) + " m"`. All page text is set with `textContent`;
no response value goes through `innerHTML`.

## Page contract

The page is in Spanish (the panel's audience). Element ids and `data-state` values are what the
browser tests read; the code stage keeps them.

| Element | Purpose |
| --- | --- |
| `#device` | The device id. |
| `#prev` | `<button type="button">` "← Día anterior". |
| `#day` | `<input type="date">`: the selected day (`value` is `YYYY-MM-DD`). |
| `#next` | `<button type="button">` "Día siguiente →". |
| `#status` | `data-state` and text, below. Hidden (`hidden` attribute) when the state is `fixes`. |
| `#last` | Container of the last position; `hidden` unless the state is `fixes`. |
| `#last-time` | `HH:MM:SS` local time of the last fix. |
| `#last-acc` | Rounded `acc` with ` m`. |
| `#map` | The Leaflet map. Always present, so a message is shown over or next to a map, never an empty map alone. |

| `data-state` | Text in `#status` |
| --- | --- |
| `loading` | `Cargando fixes…` |
| `fixes` | empty |
| `empty` | `No hay fixes este día.` |
| `unknown-device` | `El device no existe.` |
| `error` | `No se han podido cargar los fixes.` |

DOM order: `#device`, `#prev`, `#day`, `#next`, `#status`, `#last`, then `#map`, so the controls come
before Leaflet's own focusable controls. The HTML uses double-quoted attributes and one `<script src>`
or `<link rel="stylesheet" href>` tag per line; it has `<meta name="viewport"
content="width=device-width, initial-scale=1">` and `<link rel="icon" href="data:,">` (no favicon
request).

Test hook: `window.atalayaMap` is the `L.Map`. Leaflet draws in projected pixels, so the drawn
marker position, circle radius, line points and visible bounds can only be read back through the map
(`eachLayer`, `getLatLng`, `getRadius`, `getLatLngs`, `getBounds`). The tests only read it.

## Errors

| Route | Condition | Status | Body |
| --- | --- | --- | --- |
| `GET /locations/{device}` | Found | `200` | `{"fixes": [...]}` |
| | Bad or missing `from`/`to`, `to <= from`, rejected query | `400` | `invalid range\n` |
| | Valid range, unknown device | `404` | `unknown device\n` |
| | Database error | `503` | `database unavailable\n` |
| `GET /map/{device}` | Always | `200` | the page |
| `GET /static/{*path}` | Known file | `200` | the file |
| | Other path | `404` | empty |
| Any route of this change on the device API | | `404` | axum default |
| Other method on these paths (panel) | | `405` | axum default |

Error bodies are `text/plain; charset=utf-8`.

## Concurrency and compatibility

- Read-only handlers on the shared pool; WAL lets them run while #12's writer holds its lock.
- The browser drops stale responses by sequence number (TS-MAP-012); the server is stateless.
- `panel_router(pool)` and `device_router` keep their signatures; existing tests compile unchanged.
- #12's `server/README.md` says the panel serves nothing but its health check; this change replaces
  that sentence. #12's `tests/routes.rs` only asserts write methods and `/telemetry` on the panel,
  which stay `404`/`405`.
- Privacy: tile requests reveal the viewed area and, through the default `Referer` policy
  (`strict-origin-when-cross-origin`), the panel origin to OpenStreetMap. The OSM tile usage policy
  asks for a valid `Referer`, so the default stays. No fix value is sent to another host.
- The fixes route exposes location data with no server-side login, as the functional specification
  states: the panel listener must stay reachable only through the hostname behind the edge login
  (SCOPE security requirements). Human review checks that this holds.

## Migration

- Forward: `CREATE INDEX fixes_by_device_ts ON fixes (device_id, ts);`, applied by `open_database` on
  startup (and by every CLI subcommand, as #12 does). Building the index locks `fixes` for writes
  while it runs; with the data volume of one device this takes well under a second.
- Rollback: stop the server, run `DROP INDEX fixes_by_device_ts;` and
  `DELETE FROM _sqlx_migrations WHERE version = 20261129180000;`, then start the older binary. Without
  the second statement the older binary refuses to start, because `sqlx` finds an applied migration
  it does not know.
- Data at risk: none. The migration adds an index and changes no row.
- Being a schema migration, the factory leaves the merge to a human.

## Files to change

| File | Change |
| --- | --- |
| `server/src/locations.rs` | New: range parsing, fixes query, handler. |
| `server/src/panel_assets.rs` | New: embedded page and files, their handlers. |
| `server/src/lib.rs` | Module declarations and the three panel routes. |
| `server/static/map.html`, `map.js`, `map.css` | New: the page. |
| `server/static/leaflet/**` | New: vendored Leaflet 1.9.4. |
| `server/migrations/20261129180000_fixes_by_device_ts.sql` | New: index. |
| `server/README.md` | Panel section: `GET /locations/{device}` (listener, `from` included and `to` excluded in Unix ms, response with the five fields, `200`/`400`/`404`/`503` with causes), `GET /map/{device}`, `/static/` files embedded in the binary, OSM tiles and attribution, the new index under "Schema", browser tests under "Tests". Example ids like `phone-1`, coordinates near `0, 0`. |

## Test files

| File | Test cases | Level |
| --- | --- | --- |
| `server/tests/locations.rs` | TC-002 – TC-012 | integration (`Db`, routers via `oneshot`, devices enrolled with `Cli`, fixes with `post_fix`) |
| `server/tests/map_page.rs` | TC-013, TC-015 | integration |
| `server/tests/map_page.rs` | TC-014 | e2e (server): binary copied to an empty temp dir, run there, HTTP/1.1 over TCP |
| `server/tests/map_browser.rs` | TC-001, TC-016 – TC-026 | e2e (browser) |
| `server/tests/browser/mod.rs` | — | Browser driver helper, included with `mod browser;` (a subdirectory, so not a test target of its own) |
| `server/tests/common/mod.rs` | — | #12's helpers; may gain a blocking HTTP/1.1 client over `std::net::TcpStream` for the browser tests |
| — | TC-027 | inspection by the reviewer |

Notes for the tests stage:

- JSON numbers: `0` and `0.0` are different `serde_json::Number`s. Compare `lat`, `lon`, `acc` with
  `as_f64()` and `ts` with `as_i64()`; compare key sets for "fix object".
- TC-010: close `db.pool` after enrolling and sending, then call the panel router.
- TC-012: last contact is read through the pool (the side channel the test case allows).
- TC-013/TC-015: the script and stylesheet paths are taken from the HTML of `GET /map/dev-a` by
  scanning `src="..."` and `href="..."` of `<script>` and `<link rel="stylesheet">` tags.
- TC-014: after the requests, the directory holds only the binary and `atalaya.db` (plus `-wal` and
  `-shm`).

### Browser tests

`server/tests/browser/mod.rs` drives Chromium through the DevTools protocol over
`--remote-debugging-pipe`, which needs no WebSocket client:

- Browser binary: `ATALAYA_TEST_BROWSER` when set, else the first of `chromium`, `chromium-browser`,
  `google-chrome`, `google-chrome-stable` found on `PATH`. None found → the test panics with a message
  naming the variable; it never skips silently.
- Launch: `--headless=new --no-sandbox --disable-gpu --remote-debugging-pipe --no-first-run
  --no-default-browser-check --disable-extensions --disable-background-networking --disable-sync
  --user-data-dir=<temp dir> about:blank`. The pipe is fds 3 (browser reads) and 4 (browser writes):
  two `std::io::pipe()` pairs, moved to 3 and 4 in `CommandExt::pre_exec` with `dup2` declared as
  `unsafe extern "C" { fn dup2(old: i32, new: i32) -> i32; }` (libc is linked by `std`; no crate).
  Messages are JSON terminated by `\0`; a reader thread splits them and routes replies by `id` and
  events by `method`. The browser is killed when the helper is dropped.
- Session: `Target.createTarget` (`about:blank`) and `Target.attachToTarget` with `flatten: true`;
  every later command carries the `sessionId`.
- Before navigation:
  - `Emulation.setTimezoneOverride { timezoneId: "Europe/Madrid" }`.
  - Fixed clock (a time boundary): `Page.addScriptToEvaluateOnNewDocument` with a script that replaces
    `Date` by a subclass whose no-argument constructor and `Date.now()` return
    `1794999600000 + elapsed` (2026-11-18 12:00:00 Europe/Madrid, then advancing with real time);
    `Date` with arguments is unchanged.
  - `Fetch.enable` with pattern `*` at the request stage. Every paused request is recorded (URL,
    `resourceType`). Requests to a host other than the panel are answered with
    `Fetch.fulfillRequest` `200` and an empty body (tests need no external network). Panel requests
    are continued, unless the test asked to hold, fail (`Fetch.failRequest`, `errorReason: "Failed"`)
    or answer (`Fetch.fulfillRequest`, e.g. `503`) requests whose path starts with `/locations/`.
  - TC-025: `Emulation.setDeviceMetricsOverride` 360 × 640.
- Actions: `Page.navigate`; picking a date sets `#day.value` and dispatches a `change` event through
  `Runtime.evaluate` (headless has no native picker); clicks call `.click()` on `#prev`/`#next`;
  TC-025 uses `Input.dispatchKeyEvent` Tab until `document.activeElement.id` is the control (bounded
  to 20 presses, because a date input has several focusable segments), then Enter.
- Reading: `Runtime.evaluate` with `returnByValue: true` on `#status` `data-state` and text, `#day`
  value, `#last-time`, `#last-acc`, visibility (`hidden` and the bounding box inside the viewport),
  `document.documentElement.scrollWidth`, and the layers of `window.atalayaMap` (instances of
  `L.Marker`, `L.Circle`, and `L.Polyline` that are not `L.Polygon`), and `atalayaMap.getBounds()`.
- Waiting: poll every 50 ms until `#status` `data-state` is not `loading` (or the expected state),
  failing after 10 s.
- The server under test is the binary (`ServerProcess` from #12) on two free loopback ports with a
  temporary database; devices are enrolled with `Cli`, and fixes are sent over TCP to the device
  listener with the fingerprint header, in the order the test case gives. The tests are synchronous
  `#[test]` functions.

## Refactoring

None.

## Manual follow-ups

1. Merge #12 (PR #36) into `main` and update this branch from `main` before the tests stage. Without
   it the tables, CLI and telemetry route this change reads do not exist.
2. If the code stage cannot download Leaflet 1.9.4, a human adds the files listed under
   `server/static/leaflet/` from the official release, unmodified.
3. CI (`.github/workflows`, not editable here): the runner that runs `cargo test` needs Chromium or
   Chrome on `PATH`, or `ATALAYA_TEST_BROWSER` set to its path. GitHub's Ubuntu images include both.
4. Edge (operator's Cloudflare configuration, outside the repository): `/locations/*`, `/map/*` and
   `/static/*` are reachable only on the panel hostname behind the login, and the edge does not cache
   `/locations/*` (the server sends `cache-control: no-store`).
5. The PR screenshot of the map with example fixes (acceptance criterion 9) is taken by a human or the
   verify stage from a server with example data; it is not a test.

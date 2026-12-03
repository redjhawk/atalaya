# Technical specification: stops and point detail on the map

Functional specification: `functional.md` (this folder, FR-STOPS-001 – FR-STOPS-019). Origin: issue #88 (parent #79,
decision Q5). Use cases: `docs/use-cases/map-stops/`. Test cases:
`docs/changes/2026-12-03-1304-issue-88-79-server-paradas-y-detalle-de-cada-pun/testcases.md` (TC-251 – TC-283).
Builds on `docs/specifications/location-map/technical.md` (TS-MAP) and
`docs/specifications/refresh-button/technical.md` (TS-REFRESH). Decisions: ADR 0003 (the panel never reads the
fingerprint header).

No prerequisite: everything this change reads (`fixes`, its `(device_id, ts)` index, the map page, the refresh wait, the
browser driver) is on `main`.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | New `GET /locations/{device}/stops`. |
| Server HTTP, device API | Not affected: no route added, so the new route is `404` there by construction (FR-STOPS-012). |
| Server domain | New pure module `server/src/stops.rs`: the stop search of FR-STOPS-001 – FR-STOPS-004. |
| Server persistence (SQLite) | Read only. No migration: `fixes_by_device_ts (device_id, ts)` already serves the range read and its `ORDER BY ts, id`. |
| Server static files (`server/static/`) | `map.js`: loads the stops with the fixes, draws stop markers and clickable points with their texts. `map.html` and `map.css` unchanged. |
| Locator app (`apps/locator/`) | Not affected (functional exclusion). |
| Agent (`agent/`) | Not affected. |

No new dependency. The distance uses `f64` methods of `std`; the page uses only Leaflet 1.9.4 already vendored.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-STOPS-001 | FR-STOPS-001 | `stops::find` treats a run of fixes as a stop when every fix is at `distance <= 100.0` m from the first and `last.ts - first.ts > 600_000`. Constants `RADIUS_M: f64 = 100.0`, `MIN_SPAN_MS: i64 = 600_000`. |
| TS-STOPS-002 | FR-STOPS-001 | Distance is the haversine great-circle distance on a sphere of radius `6_371_000.0` m: `a = sin²(Δφ/2) + cos φ1 · cos φ2 · sin²(Δλ/2)`, `d = 2R · asin(min(1, √a))`, angles in radians from `lat`/`lon` degrees. `acc` is not read. With this radius 1° of latitude is 111 195 m, the figure of the test data. |
| TS-STOPS-003 | FR-STOPS-002 | Search, over the fixes in range order: `i = 0`; while `i < n`: `j = i`; while `j + 1 < n` and `distance(f[i], f[j+1]) <= 100`, `j += 1`; if `f[j].ts - f[i].ts > 600_000`, emit the stop and set `i = j + 1`, else `i += 1`. Distance is always to `f[i]` (the fix de partida), never to the previous fix. |
| TS-STOPS-004 | FR-STOPS-003, FR-STOPS-004 | An emitted stop is `Stop { from: f[i].ts, to: f[j].ts, lat: f[i].lat, lon: f[i].lon }`. A stop still in progress at the end of the slice ends at its last fix in the slice. |
| TS-STOPS-005 | FR-STOPS-005, FR-STOPS-006, FR-STOPS-008 | The handler reads `SELECT lat, lon, ts FROM fixes WHERE device_id = ? AND ts >= ? AND ts < ? ORDER BY ts, id` and passes exactly those rows to `stops::find`: no fix outside the range or of another device ever reaches the search. Ties on `ts` follow `id`, the reception order (TS-MAP-002). |
| TS-STOPS-006 | FR-STOPS-005, FR-STOPS-007, FR-STOPS-009 | `200` with `axum::Json(StopsOut { stops })` and `cache-control: no-store`. `#[derive(Serialize)] struct StopOut { from: i64, to: i64, lat: f64, lon: f64 }`, exactly four keys. Stops come out in search order, which is `from` ascending because the input is `ts` ascending. No stop → `{"stops":[]}`. |
| TS-STOPS-007 | FR-STOPS-010 | Same order and outcomes as `locations::list`: `Query` rejection or `Range::parse` → `None` → `400 invalid range\n` before any database access; `SELECT 1 FROM devices WHERE id = ?` with no row → `404 unknown device\n` (a revoked device has its row and is served); any `sqlx` error → `503 database unavailable\n`. |
| TS-STOPS-008 | FR-STOPS-011 | The handler reads no request header and runs only `SELECT` statements. |
| TS-STOPS-009 | FR-STOPS-012 | The route is added to `panel_routes` only. |
| TS-STOPS-010 | FR-STOPS-013, FR-STOPS-016, FR-STOPS-018 | A day load in `map.js` fetches `/locations/{id}?from=&to=` and `/locations/{id}/stops?from=&to=` in parallel with the same day range (TS-MAP-010). It draws only when both succeed; see "Load outcome". |
| TS-STOPS-011 | FR-STOPS-013 | Each stop is an `L.circleMarker([lat, lon], STOP_STYLE)` with `className: 'stop-marker'`: a 12 px orange ring, unlike the blue pin `L.marker` of the last position. It is not an `L.Marker` and not an `L.Circle`, so #14's reading of markers and circles is unchanged. |
| TS-STOPS-012 | FR-STOPS-014 | A stop marker's popup text is `parado de HH:MM a HH:MM` from `stop.from` and `stop.to`, `HH:MM` being `pad(getHours()) + ':' + pad(getMinutes())` of `new Date(ms)` (seconds dropped, never rounded). |
| TS-STOPS-013 | FR-STOPS-015 | Each fix of the day is an `L.circleMarker([lat, lon], POINT_STYLE)` with `className: 'fix-point'` and the custom option `atalayaTs: fix.ts` (test hook). Its popup text is `formatTime(ts) + ' · ±' + Math.round(acc) + ' m'` (`·` U+00B7, `±` U+00B1). The last-position `L.marker` gets the same popup as its point, so the last fix is clickable although the pin covers its point. |
| TS-STOPS-014 | FR-STOPS-017 | `load()` clears the layer group and calls `map.closePopup()` before fetching, so no marker, point or text of the previous day stays. The refresh wait (TS-REFRESH-007) already calls `select(today)` → `load()`, which now also loads the stops: no change to the refresh code. |
| TS-STOPS-015 | FR-STOPS-019 | `server/README.md` documents the route and the new map elements (see "Files to change"). |

## Components

### `server/src/stops.rs` (new, private module)

A deep pure module: ordered points in, stops out. No I/O, no axum, no sqlx.

```rust
pub(crate) struct Point { pub lat: f64, pub lon: f64, pub ts: i64 }
pub(crate) struct Stop { pub from: i64, pub to: i64, pub lat: f64, pub lon: f64 }

/// Stops of `points`, which must be in range order (ts, then reception).
pub(crate) fn find(points: &[Point]) -> Vec<Stop>;

fn distance_m(a: &Point, b: &Point) -> f64; // TS-STOPS-002
```

`find` implements TS-STOPS-001, TS-STOPS-003 and TS-STOPS-004. Cost: each start scans forward only while fixes stay
within 100 m; a failed start covers at most 10 min of fixes, so the work is `O(n · k)` with `k` the fixes in 10 min.
`Point` derives `sqlx::FromRow` (sqlx is already a dependency) so the query maps into it directly, or the handler maps
rows itself; the module does not depend on sqlx for anything else.

Unit tests inside the module are optional (e.g. the distance of 0.0009° of latitude); the locked behaviour is in the
integration tests.

### `server/src/locations.rs` (extended)

- `pub async fn stops(State<SqlitePool>, Path<String>, Result<Query<RangeQuery>, QueryRejection>) -> Response`, the
  same signature and the same steps as `list` (reuse `Range::parse`, `device_exists`, `invalid_range`,
  `unknown_device`, `database_unavailable`):
  1. Query rejection or invalid range → `400`.
  2. Device lookup: no row → `404`; error → `503`.
  3. `points_in(pool, device, range)`: the `SELECT` of TS-STOPS-005; error → `503`.
  4. `stops::find(&points)` mapped to `StopOut`; `200` with `cache-control: no-store`.
- `#[derive(Serialize)] struct StopsOut { stops: Vec<StopOut> }`, `#[derive(Serialize)] struct StopOut` (TS-STOPS-006).
- The module doc comment gains the new route.

### `server/src/lib.rs`

- `mod stops;`
- `panel_routes` gains `.route("/locations/{device}/stops", get(locations::stops))`. It does not clash with
  `/locations/{device}`, `/locations/{device}/latest` or `/locations/{device}/refresh`; another method on it is `405`.
- `device_routes` is not touched.

### `server/static/map.js` (extended)

Constants:

```js
const STOP_STYLE = { radius: 12, color: '#c0392b', weight: 3, fillColor: '#f39c12', fillOpacity: 0.35, className: 'stop-marker' };
const POINT_STYLE = { radius: 5, color: '#1f4e8c', weight: 2, fillColor: '#ffffff', fillOpacity: 1, className: 'fix-point' };
```

Path styles are SVG attributes set by Leaflet, so the page CSP (TS-MAP-015) needs no change.

New helpers:

- `formatHourMinute(ms)`: `pad(getHours()) + ':' + pad(getMinutes())`.
- `isStop(stop)`: an object whose `from`, `to`, `lat`, `lon` are finite numbers.
- `fetchStops(from, to)`: `fetch('/locations/' + encodeURIComponent(deviceId) + '/stops?from=' + from + '&to=' + to)`;
  `200` with `Array.isArray(body.stops)` and every element `isStop` → the array; any other status or body → `null`.
  A rejected `fetch` or JSON error propagates and is caught by the caller.
- `popupText(text)`: returns a function for `bindPopup` that builds a `<span>` with `textContent = text`; no value goes
  through `innerHTML` (TS-MAP rule).

#### Load outcome

`load()` keeps its sequence logic and return value (TS-MAP-012, TS-REFRESH refactor). Its fetch step becomes:

```js
const [fixes, stops] = await Promise.all([
  fetchFixes(from, to).catch(() => ({ state: 'error' })),
  fetchStops(from, to).catch(() => null),
]);
```

| Fixes result | Stops result | State | Drawn |
| --- | --- | --- | --- |
| `unknown-device` (`404`) | any | `unknown-device` | nothing |
| `error` | any | `error` | nothing |
| `empty` or `fixes` | `null` (non-`200`, bad body, network failure) | `error` | nothing |
| `empty` | array | `empty` | nothing |
| `fixes` | array | `fixes` | `draw(fixes, stops)` |

So a failure of either load shows `No se han podido cargar los fixes.` with nothing drawn (FR-STOPS-018), also on a day
without fixes (TC-281). `showRefresh(state)` is unchanged: an `error` leaves the button as it was.

#### Drawing

`draw(fixes, stops)` keeps #14's drawing and adds, in this order after the accuracy circle and the trace:

1. One stop marker per stop (TS-STOPS-011), with its popup (TS-STOPS-012).
2. One point per fix, in response order (TS-STOPS-013), with its popup.
3. The last-position `L.marker` binds the popup of the last fix.

SVG paths stack in add order, so points sit above stop rings: a click on the centre of a stop opens the point of its
fix de partida, a click on the ring opens the stop. The pin of the last position lives in Leaflet's marker pane, above
both. Fitting is unchanged: stops are at fix positions, inside the trace bounds.

Only one popup is open at a time (Leaflet's default `autoClose`); the text appears in `.leaflet-popup-content`.

## Page contract (additions to #14's and #17's)

| Element | Purpose |
| --- | --- |
| Layer `L.CircleMarker` with `options.className === 'stop-marker'` | A stop marker, at the stop's `lat`/`lon`. |
| Layer `L.CircleMarker` with `options.className === 'fix-point'` and `options.atalayaTs` | A point of one fix, at its `lat`/`lon`. |
| `.leaflet-popup-content` | The text of the clicked stop or point: `parado de HH:MM a HH:MM` or `HH:MM:SS · ±N m`. |

Neither layer is an instance of `L.Circle` (it extends `L.CircleMarker`, not the other way round), `L.Marker` or
`L.Polyline`. Test hook: `window.atalayaMap` as before.

## Errors

| Route | Condition | Status | Body |
| --- | --- | --- | --- |
| `GET /locations/{device}/stops` | Device exists (revoked included) | `200` | `{"stops": [...]}` |
| | Missing, empty, non-digit, too large `from`/`to`, `to <= from`, rejected query | `400` | `invalid range\n` |
| | Valid range, unknown device | `404` | `unknown device\n` |
| | Database error | `503` | `database unavailable\n` |
| | Other method (panel) | `405` | axum default |
| | On the device API | `404` | axum default |

## Concurrency and compatibility

- Read-only handler on the shared pool; WAL lets it run while a batch is written. The device check and the fixes read
  are two reads, as in `list` (TS-MAP data flow); a fix committed between them is included or not, as if it arrived a
  moment later.
- The page's two requests of one load may see different snapshots if a fix arrives between them (a stop may end one
  fix earlier than the trace). The next load (day change, refresh) shows the consistent state. Accepted.
- `GET /locations/{device}` and every existing route are unchanged.
- Existing browser tests: stop markers and points are not `L.Marker`, `L.Circle` or `L.Polyline`, so #14's snapshot
  of markers, circles and lines is the same. But every day load now makes a second request under `/locations/`, which
  the driver's default rule (`Hold`, `Fail`, `Status`) also catches. The tests stage adapts the driver and the
  existing tests that hold requests, without changing what they assert (see "Test files").
- Privacy: the route returns positions derived from fixes, with the same exposure as `GET /locations/{device}`: panel
  listener only, behind the edge login, `no-store`. Stops never leave the panel origin.
- Accessibility limit, recorded for review: Leaflet path layers are not keyboard focusable, so stop and point texts
  need a pointer. The last position keeps its focusable pin, which now opens its detail.
- Volume: one SVG point per fix of the day (about 2 900 at one fix every 30 s), acceptable for the SVG renderer.
- Points with identical coordinates overlap; a pointer reaches the one added last. Real fixes jitter, so this is a
  test-data effect; tests address points by `atalayaTs`.

## Migration

None. No schema change, no data change.

## Files to change

| File | Change |
| --- | --- |
| `server/src/stops.rs` | New: `Point`, `Stop`, `find`, `distance_m`. |
| `server/src/locations.rs` | `stops` handler, `points_in` query, `StopsOut`/`StopOut`; module doc. |
| `server/src/lib.rs` | `mod stops;` and the panel route. |
| `server/static/map.js` | Parallel stops load, load outcome table, stop markers, points, popups, `closePopup` on load. |
| `server/README.md` | New section `## Stops by range: GET /locations/{device}/stops` after "Fixes by range": panel listener only (device API `404`); `from` included and `to` excluded in Unix ms with the same rules as `/locations/{device}`; the stop rule (fixes within 100 m of the first fix of the sequence, more than 10 min between first and last, searched in `ts` order, a stop never shares a fix, ends at its last fix in the range, position of its first fix); response `{"stops":[{"from":…,"to":…,"lat":…,"lon":…}]}` with fake values (ids like `phone-1`, coordinates near `0, 0`); the status table `200`/`400`/`404` (unknown device; and the device API has no such route)/`503` with causes; `cache-control: no-store`, header ignored. "Map page": the stop markers with «parado de HH:MM a HH:MM», a clickable point per fix with «HH:MM:SS · ±N m» (browser time zone), and that a failed stops load shows the load error. |

`map.html` and `map.css` need no change. The map is created with `fadeAnimation: false`: with Leaflet's fade, a closed
popup's element stays in the page for 200 ms, so a new day load would still show the previous day's text.

## Test files

| File | Test cases | Level |
| --- | --- | --- |
| `server/tests/stops.rs` | TC-251 – TC-272 | integration: `panel_router` and `device_router` via `oneshot` on a `Db`, devices enrolled with the test helpers, fixes sent with `POST /telemetry/{device}` (`fixes_only` batches; within a batch, array order is reception order) |
| `server/tests/stops_browser.rs` | TC-273 – TC-282 | e2e (browser), as `map_browser.rs` and `refresh_browser.rs` |
| `server/tests/stops_readme.rs` | TC-283 | documentation, as `status_readme.rs` |
| `server/tests/browser/mod.rs` | — | Driver extensions below |
| `server/tests/map_browser.rs`, `server/tests/status_browser.rs` | (#14, #20 cases) | Adapted to two `/locations/` requests per load, assertions unchanged |

Notes for the tests stage:

- Compare stop bodies as JSON values: `from`/`to` with `as_i64()`, `lat`/`lon` with `as_f64()`, and the key set of each
  stop object. TC-251 asks for the exact body; `serde_json` writes `0.01` as `0.01`.
- TC-257 (b) and every case that needs a fresh database build their own `Db`.
- TC-268: the last request is `GET /locations/nobody/stops?from=abc&to=1` (`400`, parameters before device).
- TC-270: close `db.pool` after sending, then call the panel router (as `latest.rs` TC-050).
- TC-271: last contact read through the device list route or the pool, as `locations.rs` TC-012 does.
- TC-272: the device router built with the default header answers `404` with and without `FP_A`.

Driver extensions (`server/tests/browser/mod.rs`):

- Snapshot: add `stops: [[lat, lon]]` (layers with `className === 'stop-marker'`), `points: [{lat, lon, ts}]` (layers
  with `className === 'fix-point'`, `ts` from `options.atalayaTs`), and `popup`: the trimmed text of the open
  `.leaflet-popup-content`, or `''`. `draws_nothing` also requires both lists empty and no popup.
- Click a layer: find the stop marker by position or the point by `atalayaTs`, then dispatch a bubbling `click`
  `MouseEvent` on `layer.getElement()` with `clientX`/`clientY` at `map.latLngToContainerPoint(layer.getLatLng())`
  plus the map container's client offset. This is the DOM path a real click takes through Leaflet's SVG renderer.
  The test then reads `popup`.
- Two requests per load: `release(text)` releases every held request whose URL contains `text` (fixes and stops of one
  day share the query string), and the hold counts in existing tests grow by one request per load
  (`map_browser.rs`: `wait_held(1)` → `wait_held(2)` after open and after `prev`; `wait_held(2)` → `wait_held(4)` in
  the late-response case; `status_browser.rs`: `wait_held(2)` → `wait_held(3)`). What those tests assert stays the
  same.
- TC-279: the stops request alone is targeted with `route("/locations/dev-a/stops", …)`; the fixes request alone with
  `route("/locations/dev-a?", …)` (the prefix includes `?`, so it does not match `/stops`); offline with
  `set_offline(true)`.
- TC-282 uses the device script and refresh flow of `refresh_browser.rs`; its new fix at `t1100` is sent with acc 20.

## Refactoring

- **Reason**: a day load now waits for two requests and decides one outcome from both.
- **Scope**: the fetch step inside `load()` and the signature `draw(fixes)` → `draw(fixes, stops)`. Sequence numbers,
  states, return value, the refresh wait and the device status block are unchanged.
- **Risk**: low for behaviour; the browser tests of #14, #17 and #20 must pass with only the driver and hold-count
  adaptations listed above.

## Manual follow-ups

1. The PR screenshot of the map with example fixes, a stop marker with its text and a point's detail (acceptance
   criterion 9) is taken by the verify stage or a human from a server with example data; it is not a test.
2. CI: the new browser tests need Chromium, as the existing ones do (#14's follow-up 3).

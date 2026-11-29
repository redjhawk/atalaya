# Technical specification: «Actualizar ahora» button on the map

Functional specification: `functional.md` (this folder). Origin: issue #17 (parent #2). Use cases:
`docs/use-cases/refresh-button/`. Test cases:
`docs/changes/2026-11-28-1804-issue-17-server-websocket-de-comandos-y-boton-act/testcases.md`
(TC-040 to TC-051). Companion: `docs/specifications/command-websocket/technical.md` (the command
connection and the delivery that sets `"status": "sent"`).

## Prerequisites

The same as the command-websocket technical spec: #12, #16 and #14 merged into `main` and `main`
merged into this branch before the tests stage. This side builds on #14's page (`server/static/map.html`,
`map.js`, `map.css`, embedded by `panel_assets.rs`), #14's `locations.rs`, #14's browser driver
`server/tests/browser/mod.rs`, #16's `POST /locations/{device}/refresh`, and #12's `fixes` table and
its index `fixes_by_device (device_id, received_at)`.

## Tiers

| Tier | Change |
| --- | --- |
| Server static files (`server/static/`) | `map.html`, `map.js`, `map.css`: the button, the indicator, the wait for the new fix. |
| Server HTTP, panel | New `GET /locations/{device}/latest`: the fix the server received last for the device. The refresh route is #16's, extended by the command-websocket spec. |
| Server HTTP, device API | Not affected. |
| Server persistence (SQLite) | Read only; no migration (#12's `fixes_by_device` index serves the new query). |
| Locator app, agent | Not affected. |

No new dependency. The page stays a plain script with no build step; Leaflet is #14's vendored copy.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-REFRESH-001 | FR-REFRESH-001 | `map.html` has `<button type="button" id="refresh" hidden>Actualizar ahora</button>` in the control bar. `map.js` shows it when a day load answers `200` and hides it when one answers `404`; other outcomes leave it as it is. |
| TS-REFRESH-002 | FR-REFRESH-002 | On click, `map.js` sets `#refresh.disabled = true` and the indicator to `sending`, then sends one `fetch("/locations/" + encodeURIComponent(deviceId) + "/refresh", { method: "POST" })`. A disabled button receives no click, Enter or Space, so a second request cannot start. |
| TS-REFRESH-003 | FR-REFRESH-003, FR-REFRESH-004 | On click, before the refresh request, the page reads `GET /locations/{device}/latest` once: the **baseline** is that fix's `received_at + 1`, or `0` when there is no fix or the read fails. A `200` or `201` response whose JSON has `status` `"sent"` or `"pending"` and an integer `created_at` sets the indicator to that state and starts waiting with `since = max(created_at, baseline)`. The baseline matters on a `200`: #16 answers with the older pending command and its older `created_at`, and a fix received between that and the press must not count. |
| TS-REFRESH-004 | FR-REFRESH-005 | Any other status, a rejected `fetch` or an unexpected body sets the indicator to `failed` and stops any wait. The map is not touched. |
| TS-REFRESH-005 | FR-REFRESH-006 | When the response is handled, `#refresh.disabled = false`. Each press first stops the previous wait and replaces the indicator. |
| TS-REFRESH-006 | FR-REFRESH-007 | A **new fix** is the response of `GET /locations/{device}/latest` whose `fix.received_at >= since`. Both values are server-clock Unix ms, so the browser's clock and the device's clock play no part. |
| TS-REFRESH-007 | FR-REFRESH-007, FR-REFRESH-009 | While waiting, the page checks every 2 s (one check at a time). On a new fix it selects today's local date, runs #14's day load, and, when that load ends in state `fixes`, sets the indicator to `arrived` and stops waiting. Day changes by the user do not stop the wait. |
| TS-REFRESH-008 | FR-REFRESH-008 | The `arrived` text includes the new fix's `ts` as `HH:MM:SS` local time, formatted like #14's `#last-time`. |
| TS-REFRESH-009 | FR-REFRESH-009 | The wait lives only in the page's memory: nothing is stored in the browser, so a reload or a close stops it. The command stays on the server. |
| TS-REFRESH-010 | FR-REFRESH-010 | A check that fails (non-`200`, rejected `fetch`, unexpected body) changes nothing on the page and the next check runs 2 s later. A reload after a new fix that does not end in `fixes` keeps waiting too. |
| TS-REFRESH-011 | FR-REFRESH-007 | `GET /locations/{device}/latest` on the panel only: `200` with `{"fix": {lat, lon, acc, ts, prov, received_at}}` or `{"fix": null}`; `404` unknown device; `503` database error; `cache-control: no-store`. |

## Components

### `server/src/locations.rs` (#14, extended)

- `pub async fn latest(State<SqlitePool>, Result<Path<String>, PathRejection>) -> Response`:
  1. Path rejection → `404 unknown device\n` (such a device cannot exist).
  2. `SELECT 1 FROM devices WHERE id = ?` → no row → `404 unknown device\n`. Revoked devices exist.
  3. `SELECT lat, lon, acc, ts, prov, received_at FROM fixes WHERE device_id = ?
     ORDER BY received_at DESC, id DESC LIMIT 1` (served by `fixes_by_device`).
  4. `200`, `axum::Json(Latest { fix: Option<LatestFix> })`, `cache-control: no-store`.
  5. Any `sqlx` error → `503 database unavailable\n`.
- `#[derive(Serialize)] struct Latest { fix: Option<LatestFix> }` and
  `#[derive(Serialize)] struct LatestFix { lat: f64, lon: f64, acc: f64, ts: i64, prov: String,
  received_at: i64 }`. `None` serialises as `null`.
- Reads only; never reads a request header (#14's TS-MAP-007 still holds).

### `server/src/lib.rs`

`panel_router` gains `.route("/locations/{device}/latest", get(locations::latest))`. It does not
clash with #14's `/locations/{device}` nor #16's `/locations/{device}/refresh` (different paths;
`refresh` is `POST`, so `GET …/refresh` stays `405` and `POST …/latest` is `405`).

### `server/static/map.html` (#14, extended)

In the control bar, after `#next`:

```html
<button type="button" id="refresh" hidden>Actualizar ahora</button>
<p id="refresh-status" data-state="idle" role="status" aria-live="polite" hidden></p>
```

DOM order becomes `#device`, `#prev`, `#day`, `#next`, `#refresh`, `#refresh-status`, `#status`,
`#last`, `#map`, so Tab reaches the button before Leaflet's controls (TC-040).

### `server/static/map.css` (#14, extended)

The control bar already wraps (`flex-wrap: wrap`); `#refresh` gets no fixed width, and
`#refresh-status` takes the full row (`flex-basis: 100%`) so its longest text wraps instead of
overflowing at 360 px.

### `server/static/map.js` (#14, extended)

#14's `load()` is changed to return a `Promise` that resolves to the state it ended in (`fixes`,
`empty`, `unknown-device`, `error`), or `null` when a newer load superseded it. Its drawing and
sequence logic do not change. After every load it updates `#refresh.hidden` (TS-REFRESH-001).

New state, all in memory:

- `wait = null | { since: number, token: number }`, `waitToken` counter, `checkTimer`.

`refresh` click handler:

1. `stopWaiting()` (clears `checkTimer`, `wait = null`); `#refresh.disabled = true`; indicator
   `sending`.
2. `baseline = pressBaseline()`: one `GET /locations/{id}/latest`; `fix.received_at + 1` for a valid
   fix, `0` for `{"fix": null}` or any failure.
3. `fetch(POST /locations/{id}/refresh)`; parse JSON when the status is `200` or `201`.
4. Valid (`status` is `"sent"` or `"pending"`, `Number.isInteger(created_at)`): indicator `sent` or
   `pending`; `startWaiting(Math.max(created_at, baseline))`.
5. Otherwise, or on rejection: indicator `failed`.
6. `#refresh.disabled = false`.

`startWaiting(since)`: `wait = { since, token: ++waitToken }`; schedule `check(token)` in 2 s.

`check(token)`:

1. If `wait` is null or its token differs, return.
2. `fetch("/locations/" + encodeURIComponent(deviceId) + "/latest", { cache: "no-store" })`.
3. Valid `200` with `fix` an object, `Number.isInteger(fix.received_at)` and `fix.received_at >=
   wait.since`: select today (`new Date()`, local; update `#day.value` and the selected day), `await
   load()`; if the token still matches and the result is `fixes`: indicator `arrived` with
   `formatTime(fix.ts)`, `stopWaiting()`; return.
4. In every other case (no new fix, failure, superseded load): if the token still matches, schedule
   `check(token)` in 2 s.

Polling every 2 s keeps FR-REFRESH-007's 10 s with margin for a slow check and the day load. The
check is one indexed `SELECT` with `LIMIT 1`.

Known limits, recorded for review:

- The marker is #14's "last fix of the day by `ts`". If the device clock puts the new fix's `ts`
  before another fix of today, or on another day, the marker stays on that other fix; the indicator
  still says the new fix arrived. TC-046 to TC-048 use consistent clocks.
- Only the fix received last is looked at. Any fix received after the press counts, which is what
  FR-REFRESH-007 defines.
- When the baseline read fails, `since` falls back to `created_at`. With an older pending command
  (`200`) and a fix received between its creation and the press, that fix would then count. A fix
  received in the same millisecond as the baseline fix is not counted.

## Page contract (additions to #14's)

| Element | Purpose |
| --- | --- |
| `#refresh` | The button. `hidden` until a day load answers `200`; `disabled` while its request is in flight. |
| `#refresh-status` | `data-state` and text, below. `hidden` only in state `idle` (initial, and after a reload). |

| `data-state` | Text in `#refresh-status` |
| --- | --- |
| `idle` | empty |
| `sending` | `Enviando la petición…` |
| `sent` | `Petición enviada al device. Esperando el fix nuevo…` |
| `pending` | `El device no está conectado: la petición queda pendiente y se le enviará cuando se conecte. Esperando el fix nuevo…` |
| `failed` | `No se ha podido pedir la actualización.` |
| `arrived` | `Fix nuevo recibido a las HH:MM:SS.` |

Text is set with `textContent`. The page CSP of #14 (`connect-src 'self'`) already allows both
requests; no inline script is added.

## Errors

| Route | Condition | Status | Body |
| --- | --- | --- | --- |
| `GET /locations/{device}/latest` | Device exists | `200` | `{"fix": {...}}` or `{"fix": null}` |
| | Unknown device or undecodable segment | `404` | `unknown device\n` |
| | Database error | `503` | `database unavailable\n` |
| | Other method | `405` | axum default |
| | On the device API | `404` | axum default |

Page outcomes are in TS-REFRESH-003 to TS-REFRESH-010.

## Concurrency and compatibility

- The new route is a read on the pool; WAL lets it run while a fix is written.
- One check at a time per page; the token discards results of a wait a new press replaced.
- #14's contract (element ids, states, test hook `window.atalayaMap`, CSP, embedded files) is kept;
  only elements are added and `load()` now returns a promise.
- Privacy: the new route returns one fix with the same exposure as #14's `GET /locations/{device}`:
  panel listener only, behind the edge login, `no-store`.

## Files to change

| File | Change |
| --- | --- |
| `server/src/locations.rs` | `latest` handler and its types. |
| `server/src/lib.rs` | `/locations/{device}/latest` on `panel_router` (with the command-websocket changes). |
| `server/static/map.html` | `#refresh`, `#refresh-status`. |
| `server/static/map.js` | Button, indicator, wait and checks; `load()` returns a promise. |
| `server/static/map.css` | Layout of the two new elements. |
| `server/README.md` | Panel section: `GET /locations/{device}/latest` (fields, `received_at` is server time, `200`/`404`/`503`), the button and how the page waits for the new fix. |
| `server/tests/refresh_browser.rs` | New. |
| `server/tests/browser/mod.rs` | #14's driver, extended as below. |

## Test files

| File | Test cases | Level |
| --- | --- | --- |
| `server/tests/refresh_browser.rs` | TC-040 – TC-051 | e2e (browser) |

Setup, following #14's browser tests:

- The server is the binary (`ServerProcess`, two free ports, temporary database); `device-ejemplo`
  is enrolled with `Cli` and gets today's earlier fix `10.0000, 20.0000` over TCP.
- The device script is the WebSocket client of `server/tests/common/ws.rs` plus a fix sender over
  TCP with a given body (`lat`, `lon`, `acc`, `ts`). The browser tests are synchronous `#[test]`s; the
  script runs on a `tokio::runtime::Runtime` the test builds (tokio's `rt-multi-thread` is a
  dependency).
- "Today" in the page is #14's fixed browser clock (2026-11-18, Europe/Madrid). Fix `ts` values are
  chosen on that day (TC-046's `12:00:00` is `1794999600000`). The new-fix check uses server times
  only, so the fixed browser clock does not affect it.

Driver extensions (`server/tests/browser/mod.rs`):

- Hold, fail or answer requests by **exact path and method**, not only by the `/locations/` prefix:
  TC-041 delays `POST /locations/device-ejemplo/refresh` by 3 s; TC-044 answers it `404`/`503` or
  fails it; TC-050 answers `GET /locations/device-ejemplo/latest` with `503` or fails it, while the
  day load and the refresh pass.
- Offline mode: `Network.emulateNetworkConditions { offline: true }` (TC-044 c, TC-050 second run),
  with `Network.enable`.
- Reading: `#refresh` `hidden`/`disabled`, `#refresh-status` `data-state` and text, and the recorded
  requests to `/latest` (TC-046 "no more checks": none in the 6 s after `arrived`).
- Keys: Enter and Space on the focused `#refresh` through `Input.dispatchKeyEvent` (TC-040).

Notes:

- TC-041 counts `POST /locations/device-ejemplo/refresh` in the recorded requests: exactly one.
- TC-044: after `failed`, the script posts a fix and the test checks for 15 s that the marker stays
  at `10.0000, 20.0000` and no `/latest` request is made.
- TC-047 waits 2 minutes of real time; it is the slowest test (about 2.5 minutes).
- TC-049: the "fix just before the press" is posted and its `201` awaited before the click, so its
  `received_at` is earlier than the command's `created_at`. A further corner case (an existing
  pending command, then a fix, then a press answered `200`) is covered by the baseline
  (TS-REFRESH-003); it has no locked test in this change.
- TC-051: after `Page.reload`, `#refresh-status` is `hidden` with `data-state` `idle`; the script then
  connects and receives `REQUEST_LOCATION`.
- The route `GET /locations/{device}/latest` has no test case of its own; TC-046 to TC-050 exercise
  it through the page. The tests stage may add direct integration tests in `server/tests/locations.rs`
  (200 with and without fixes, 404, 503, panel only) under these same TC ids.

## Refactoring

- **Reason**: the wait needs to know when #14's day load has finished and how it ended.
- **Scope**: `load()` in `map.js` returns a promise of its final state; no change to what it draws or
  to its sequence numbers.
- **Risk**: low; #14's browser tests (TC-016 – TC-026 of #14) must pass unchanged.

## Manual follow-ups

1. Prerequisites merged (see the command-websocket technical spec, follow-up 1).
2. The PR screenshot of the map with the indicator and example data (acceptance criterion 6) is taken
   by a human or the verify stage from a server with example fixes; it is not a test.
3. CI: the browser tests need Chromium, as #14's do (#14's follow-up 3).

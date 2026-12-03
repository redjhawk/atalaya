# Technical specification: today's map live

Functional specification: `functional.md` (this folder). Origin: issue #87 (part of #79, decision Q6). Use cases:
`docs/use-cases/live-map/` (UC-LIVEMAP-001 to UC-LIVEMAP-003). Test cases:
`docs/changes/2026-12-02-2333-issue-87-79-server-mapa-de-hoy-en-vivo/testcases.md` (TC-127 to TC-151). Builds on
`docs/specifications/location-map/technical.md` (#14, the page and `GET /locations/{device}`) and
`docs/specifications/refresh-button/technical.md` (#17, «Actualizar ahora»), both on `main`.

No prerequisite is missing: everything this change reads is on `main`.

## Tiers

| Tier | Change |
| --- | --- |
| Server static files (`server/static/`) | `map.js`: the periodic poll. `map.html` and `map.css` unchanged (no new control). |
| Server HTTP, panel | Not affected. The poll uses #14's `GET /locations/{device}?from=&to=` (`from <= ts < to`, ordered by `ts, id`, `cache-control: no-store`) as it is. |
| Server HTTP, device API | Not affected. |
| Server persistence (SQLite) | Not affected; no migration. #14's index `fixes (device_id, ts)` serves the narrower range. |
| Locator app (`apps/locator/`) | Not affected. |
| Agent (`agent/`) | Not affected. |

No new dependency. The page stays a plain script with no build step. No push channel (out of scope).

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-LIVEMAP-001 | FR-LIVEMAP-001 | When a day load ends (not superseded) in `fixes`, `empty` or `error`, and the poll is **live** (TS-LIVEMAP-009), `map.js` arms one `setTimeout(poll, 30000)`. When a poll ends, it arms the next one the same way. Only one timer exists at a time (`clearTimeout` before arming). The 30 s count from the end of the load or poll, not its start. |
| TS-LIVEMAP-002 | FR-LIVEMAP-002 | A poll requests `GET /locations/{encodeURIComponent(device)}?from=F&to=T` with `{ cache: 'no-store' }`. `T` is the start of the next local day (`new Date(y, m-1, d+1).getTime()`, as the day load computes it). `F` is `lastTs + 1` when the page shows fixes of today, where `lastTs` is the `ts` of the shown last position; otherwise (empty day, failed load) the start of today, as the day load. |
| TS-LIVEMAP-003 | FR-LIVEMAP-003 | A valid `200` with `fixes` non-empty: the fixes are appended to the in-memory `track` of today (the server orders them by `ts`, and every one has `ts > lastTs`, so `track` stays ordered and its last element is the highest `ts`). The page clears `layers` and redraws with #14's `draw(track)`: marker, circle of radius `acc`, polyline when 2+ points, `fitBounds` as at load, `#last-time`, `#last-acc`. Then `setState('fixes')` (hides `#status`) and `showRefresh('fixes')`. |
| TS-LIVEMAP-004 | FR-LIVEMAP-004 | A valid `200` with `fixes: []` while the page shows fixes: nothing is touched, no `fitBounds`, no redraw. |
| TS-LIVEMAP-005 | FR-LIVEMAP-005 | From state `empty` or `error`, a non-empty answer is TS-LIVEMAP-003 with `track` starting empty (the message is hidden by `setState('fixes')`). From state `error`, an empty answer sets `track = []`, `setState('empty')` and `showRefresh('empty')`. From state `empty`, an empty answer changes nothing. |
| TS-LIVEMAP-006 | FR-LIVEMAP-006 | A poll never calls `setState('loading')` nor clears `layers` before its answer. |
| TS-LIVEMAP-007 | FR-LIVEMAP-007 | A poll that fails changes nothing on the page: any status other than `200` (including `404`), a rejected `fetch`, a body that is not JSON, or a body that fails #14's `isFix` check. `lastTs` and `track` are kept, so the next poll sends the same `from`. No message, and `#refresh-status` is never touched by the poll. |
| TS-LIVEMAP-008 | FR-LIVEMAP-008, FR-LIVEMAP-009 | `map.js` listens to `visibilitychange` on `document`. On `hidden`: `clearTimeout` of the poll timer (an in-flight poll is not aborted; its answer is applied). On `visible`: when live, clear the timer and call `poll()` at once; that poll arms the next 30 s when it ends. |
| TS-LIVEMAP-009 | FR-LIVEMAP-001, 008, 010, 011 | **Live** means, read at the moment of arming and again when the timer fires or visibility returns: `document.visibilityState === 'visible'`, the selected `day` equals `fromDate(new Date())` (today in the browser's zone, read fresh each time), and the last day load did not end in `unknown-device`. A timer that fires when not live does nothing and arms nothing. |
| TS-LIVEMAP-010 | FR-LIVEMAP-010 | Selecting a day (control, date field, refresh's `select(today)`) runs #14's `load()`, which first clears the poll timer and increments `seq`. When the new load ends, TS-LIVEMAP-001 arms the timer only if the new day is today. At 00:00 the selected day stops being today (TS-LIVEMAP-009): the armed timer fires, finds it not live, and stops. |
| TS-LIVEMAP-011 | FR-LIVEMAP-011 | A load ending in `unknown-device` arms no timer and visibility does not start one. |
| TS-LIVEMAP-012 | FR-LIVEMAP-012 | A flag `polling` is true from the poll's `fetch` until its answer is handled. `poll()` returns at once when `polling` is true (no second request); the in-flight one arms the next timer when it ends. A poll captures `seq` when it starts; when it ends with `seq` changed (a load started since), it applies nothing and arms a timer only if none is armed and the poll is live. |
| TS-LIVEMAP-013 | FR-LIVEMAP-013 | The refresh code (`refresh`, `check`, `CHECK_EVERY`, `wait`, `fetchLatest`) is unchanged: it does not depend on visibility nor on the poll, and the poll never calls `setRefreshState`. |
| TS-LIVEMAP-014 | FR-LIVEMAP-001 to 013 | Testability: `map.js` resolves `setTimeout`, `clearTimeout`, `Date` and `document.visibilityState` through the globals at the moment of each call (no saved references), so a test init script that replaces them before the page runs controls the page's time, timers and visibility. |

## Components

### `server/static/map.js` (#14 and #17, extended)

New in-memory state, beside #14's `day` and `seq`:

- `track`: the fixes of the selected day the page shows, ordered by `ts` (`[]` when none);
- `dayState`: how the selected day's display ended (`fixes`, `empty`, `error`, `unknown-device`, or `null` while
  loading);
- `pollTimer` (or `null`) and `polling` (boolean).

Changes to #14's `load()`:

1. At its start, besides `seq += 1`: `clearTimeout(pollTimer); pollTimer = null; dayState = null`.
2. When not superseded: `track = result.fixes` for `fixes`, `[]` otherwise; `dayState = result.state`; then
   `armPoll()`. Drawing, `setState`, `showRefresh` and the returned state are as before (#17 relies on them).

New functions:

```text
isLive():  document.visibilityState === 'visible'
           && dayState !== null && dayState !== 'unknown-device'
           && sameDay(day, fromDate(new Date()))

armPoll(): clearTimeout(pollTimer); pollTimer = null
           if (isLive() && !polling) pollTimer = setTimeout(onTimer, 30000)

onTimer(): pollTimer = null; poll()

poll():    if (polling || !isLive()) return
           polling = true; mine = seq
           from = track.length ? track[track.length - 1].ts + 1 : startOf(day)
           to   = startOf(day + 1 day)
           try { result = await fetchFixes(from, to, { cache: 'no-store' }) } catch { result = null }
           polling = false
           if (mine !== seq) { if (pollTimer === null) armPoll(); return }   // stale: apply nothing
           apply(result)                                                     // TS-LIVEMAP-003..007
           armPoll()
```

`apply(result)`: `null`, `error` and `unknown-device` change nothing. `fixes`: `track = track.concat(fixes)`,
`layers.clearLayers()`, `draw(track)`, `dayState = 'fixes'`, `setState('fixes')`, `showRefresh('fixes')`. `empty`:
only when `dayState === 'error'`: `dayState = 'empty'`, `setState('empty')`, `showRefresh('empty')`.

`fetchFixes(from, to)` gains an optional `init` argument passed to `fetch`; the day load keeps calling it without one.
Its `404 → unknown-device` mapping stays for the load; the poll treats it as a failure (TS-LIVEMAP-007).

`showRefresh` on a `200` poll follows FR-REFRESH-001 (the button is shown for a device that exists); it is a no-op
when the button is already shown. A failed poll never hides it.

Visibility: `document.addEventListener('visibilitychange', onVisibility)`, where `onVisibility` clears the timer on
`hidden` and, on `visible`, clears the timer and calls `poll()` (which returns when not live or already polling).

Concurrency with «Actualizar ahora»: #17's `check()` calls `select(today)` → `load()`. That load supersedes any
in-flight poll (`seq`) and re-arms the poll from its end (TC-147). The two share no state besides `seq` and the
drawing, and both draw from a full `track` (load) or an appended one (poll), so the last writer is always a
consistent picture of today.

Known limits, recorded for review (all in the functional exclusions):

- Fixes stored later with `ts <= lastTs` (offline queue, device clock behind) are not fetched by the poll; a reload
  of the day shows them (TC-150).
- A fix with `ts` equal to `lastTs` and a different `id` is not fetched (`from = lastTs + 1`).
- `draw` refits the map on every non-empty poll, as at load (FR-LIVEMAP-003); a framing the person set is kept only
  across empty polls.
- `draw` calls `fitBounds` with `animate: false` (load and poll): a poll's refit is a small move that Leaflet would
  otherwise animate, and an animation left half-way (by a following redraw, or a test's frozen clock) can leave the
  accuracy circle outside the view.

### `server/static/map.html`, `server/static/map.css`

Unchanged. The CSP of #14 (`connect-src 'self'`) already allows the request.

### Server Rust code

Unchanged. `GET /locations/{device}?from=&to=` already answers what the poll needs (TC-151 checks it).

## Errors

The route and its errors are #14's. Page outcomes of a poll:

| Answer | Page |
| --- | --- |
| `200`, valid, non-empty | Appended and redrawn (TS-LIVEMAP-003, 005). |
| `200`, valid, empty | Unchanged, or `error` → `empty` (TS-LIVEMAP-004, 005). |
| `200` with an invalid body, `404`, `503`, other status, network failure | Unchanged, no message, same `from` next time (TS-LIVEMAP-007). |

## Concurrency and compatibility

- One poll in flight at most per page; one timer at most. Load and poll results are ordered by `seq`.
- Server load: one indexed range query per open, visible, today map every 30 s; usually an empty answer.
- #14's and #17's page contracts (element ids, states, `window.atalayaMap`, `load()` returning its state, CSP,
  embedded files) are kept. No element is added.
- Privacy: the poll reads the same data with the same exposure as the day load: panel listener only, behind the edge
  login, `no-store`. Nothing is stored in the browser.

## Files to change

| File | Change |
| --- | --- |
| `server/static/map.js` | Poll, visibility handling, `track`/`dayState`, `load()` arming the poll, `fetchFixes` `init`. |
| `server/README.md` | Map page section: with today selected and the tab visible, the page asks `/locations/{device}` every 30 s for fixes after the last one shown and adds them; not with the tab hidden (asks at once on return), not on another day, not for an unknown device; a failed poll leaves the map as it was. Testing section: the browser driver's manual clock. |
| `server/tests/live_map_browser.rs` | New: TC-127 to TC-150. |
| `server/tests/live_map.rs` | New: TC-151. |
| `server/tests/browser/mod.rs` | Driver extensions below. |

## Test files

| File | Test cases | Level |
| --- | --- | --- |
| `server/tests/live_map_browser.rs` | TC-127 – TC-150 | e2e (browser, real server binary) |
| `server/tests/live_map.rs` | TC-151 | integration (panel router in process, fixes through the device router's `POST /telemetry`) |
| `server/tests/refresh_browser.rs` (existing) | TC-149 (TC-040 – TC-051) | e2e (regression) |

Setup follows `refresh_browser.rs`: `ServerProcess`, `device-ejemplo` enrolled with `Cli` and `FP_A`, the device
script posting fixes over TCP to the device listener, values of the testcases' table.

### Driver extensions (`server/tests/browser/mod.rs`)

Time and visibility are boundaries (factory-testing-rules): the new cases control them from the test, never by
sleeping 30 s of wall time.

- **Manual clock**: `Browser::launch_manual(panel_port, now)` installs, with `Page.addScriptToEvaluateOnNewDocument`
  before any page script, a script that replaces `Date` (frozen at `now`, like `FROZEN_CLOCK`), `setTimeout`,
  `clearTimeout`, `setInterval` and `clearInterval` with a fake timer queue, and keeps the real `setTimeout` as
  `__atalayaClock.realSetTimeout`. `__atalayaClock` exposes `nextDue(limit)` (the earliest due time `<= limit`, or
  `null`) and `runNext()` (sets the clock to that time and runs that one callback).
- `Browser::advance(Duration)`: moves the page clock to `now + duration` by repeating `nextDue`/`runNext`; after each
  callback it pumps CDP events until every request the page started has been answered or is held, and lets the page
  handle the answers, then continues. A poll's next timer is armed only after its answer, so this ordering is what
  makes "after 30 s, exactly one request" exact. Held requests do not block the advance (TC-129, TC-136, TC-139,
  TC-145).
- `settle()` must not depend on a faked timer: under the manual clock it waits with
  `__atalayaClock.realSetTimeout` (or a `Promise` resolved on a microtask/`requestAnimationFrame`).
- **Visibility**: `Browser::set_visible(bool)` sets the value returned by `document.visibilityState`
  (`'visible'`/`'hidden'`) and `document.hidden`, through getters the init script defines on `document`, then
  dispatches `visibilitychange` on `document`. The default is `visible`.
- Counting periodic requests: `requests("GET", path)` with the exact `?from=…&to=…` path, and `requests_to("/locations/")`
  for "no request at all". Polls and refresh checks are told apart by path (`?from=` vs `/latest`).
- `Rule::Hold` holds every `/locations/` request; cases that need the day load through and the poll held set the
  rule after the load has been answered (or route the exact poll path with `route`).
- TC-130 sets `window.__noReload = true` with `eval` and reads it back; a reload would reset it.
- TC-143 launches with `now = 1_795_042_790_000`.
- TC-146 and TC-147 drive «Actualizar ahora» under the manual clock: the 2 s refresh checks run as the page clock is
  advanced.

### Effect on existing browser tests

The existing cases use `Browser::launch` (real timers, clock advancing with wall time) or `launch_frozen` (frozen
`Date`, real timers), with the tab visible and today selected, so a poll fires 30 s of wall time after each load.

- TC-050 (`refresh_browser.rs`, `failing_checks`) watches for 30 s after the load, with `NEW` on the server, and
  asserts the marker never leaves `EARLIER`. A poll at the 30 s mark brings `NEW` and breaks it. TC-044 watches for
  15 s after a failed press, under the 30 s mark with little margin.
- TC-047 pumps 120 s with nothing new on the server: polls answer empty and change nothing; it passes.
- Map (`map_browser.rs`) and status (`status_browser.rs`) cases run for less than 30 s and do not count
  `/locations/?from=` requests over time.

The tests stage keeps TC-040 to TC-051 asserting what they assert (FR-LIVEMAP-013 is about the refresh, not the
poll) and removes the race with the poll without changing their meaning: preferably by running them with the poll
held off, i.e. routing `GET /locations/device-ejemplo?from=` after the load with `Rule::Hold` or failing it (a held
or failed poll leaves the map as it is, TS-LIVEMAP-007/012), or by keeping their watch windows under 30 s from the
load. The refresh code and its locked expectations do not change.

## Refactoring

- **Reason**: the poll needs the day's shown fixes and the outcome of the last load.
- **Scope**: `load()` in `map.js` records `track` and `dayState`, clears the poll timer at its start and arms it at
  its end; `fetchFixes` takes an optional `fetch` init. What `load()` draws, its `seq` handling and its returned
  state do not change.
- **Risk**: low; #14's map cases and #17's refresh cases cover the load and must pass (with the race above handled).

## Manual follow-ups

1. CI: the browser tests need Chromium, as #14's and #17's do.
2. The feature path (`feature-path.md`) is checked on the running server by the verify stage or a human; the 30 s
   wait is real time there.

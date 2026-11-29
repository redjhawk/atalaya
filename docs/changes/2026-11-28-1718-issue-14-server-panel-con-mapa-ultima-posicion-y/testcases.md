# Test cases: panel map with last position and trace per day (#14)

Specification: `docs/specifications/location-map/functional.md`. Use cases: `UC-MAP-001` (see the last
position and the trace of the day), `UC-MAP-002` (change day), `UC-MAP-003` (query fixes by range).

## Fixtures and conventions

- **Integration** cases run `device_router` and `panel_router` in process (`tower::ServiceExt::oneshot`)
  against one temporary SQLite database opened with `open_database`, both routers sharing the pool,
  as in `server/tests/health.rs`.
- **End-to-end (server)** cases start the real server on loopback ports and talk HTTP/1.1 over TCP.
- **End-to-end (browser)** cases start the real server on loopback ports with a temporary database
  and drive the panel page `GET /map/{device}` in a headless browser (Chromium is installed on the
  runner). The browser time zone is `Europe/Madrid` and the browser clock is fixed at
  **2026-11-18 12:00:00 local** (time is a boundary: fixing it is allowed). The browser's network is
  observed, and intercepted only where a case says so. These cases need no crate beyond those in
  `server/Cargo.toml`; if the tests stage cannot drive a browser with them, it reports that as blocked
  instead of weakening the cases.
- Devices are enrolled and revoked through the enrolment interface delivered by #12 (blocking issue).
  Fixes are stored only through `POST /telemetry/{device}` on the device API (#12), with the device's
  fingerprint in `x-client-cert-sha256`; the order of those requests is the order of reception.
- Example values, obviously fake: devices `dev-a` and `dev-b`; fingerprints `FP_A` (64 × `a`), `FP_B`
  (64 × `b`); `FP_UNKNOWN` (64 × `f`) is enrolled for no device; `nobody` is never enrolled.
  Coordinates are near `0, 0` (open sea), never real places.
- "Fix object" means a JSON object whose key set is exactly `{lat, lon, acc, ts, prov}`. "Identical
  response" means same status code, same `content-type` and same body bytes.
- Browser data set **DAYS** (used by several browser cases), `dev-a` enrolled with `FP_A`:

  | Name | Local time (Europe/Madrid) | `ts` (ms) | `lat` | `lon` | `acc` | `prov` |
  | --- | --- | --- | --- | --- | --- | --- |
  | Y1 | 2026-11-17 18:00:00 | 1794934800000 | 0.0100 | 0.0100 | 30 | gps |
  | Y2 | 2026-11-17 19:45:10 | 1794941110000 | 0.0110 | 0.0120 | 40 | fused |
  | T1 | 2026-11-18 08:00:00 | 1794985200000 | 0.0010 | 0.0010 | 15 | gps |
  | T2 | 2026-11-18 09:30:00 | 1794990600000 | 0.0020 | 0.0015 | 20 | fused |
  | T3 | 2026-11-18 10:15:30 | 1794993330000 | 0.0030 | 0.0010 | 25 | network |

  Sent in the order T2, Y2, T3, Y1, T1 (reception order differs from `ts` order). 2026-11-10 has no
  fix. In UTC, T3 is 09:15:30: a page that shows UTC instead of local time fails.

## Summary

| TC | Title | FR | UC | Level |
| --- | --- | --- | --- | --- |
| TC-001 | Feature path in the browser: today, previous day, empty day, back | 011–015, 017, 018, 022 | 001, 002 | e2e (browser) |
| TC-002 | Range returns exactly that range's fixes with their five fields | 001, 003 | 003 | integration |
| TC-003 | `from` is included and `to` is excluded | 001 | 003 | integration |
| TC-004 | Fixes are ordered by `ts`, ties by reception order | 002 | 003 | integration |
| TC-005 | A revoked device still returns its fixes | 001 | 003 | integration |
| TC-006 | Only the route device's fixes are returned | 004 | 003 | integration |
| TC-007 | Empty range, and a device with no fixes, return an empty list | 005 | 003 (A1) | integration |
| TC-008 | Missing or invalid `from`/`to` is 400, even for an unknown device | 006 | 003 (E1) | integration |
| TC-009 | Unknown device with valid parameters is 404 | 007 | 003 (E2) | integration |
| TC-010 | Database failure is 503 | 008 | 003 (E3) | integration |
| TC-011 | The fingerprint header is ignored on the panel | 009 | 003 (A2) | integration |
| TC-012 | Querying fixes changes no data | 010 | 001, 002, 003 | integration |
| TC-013 | The panel serves the map page and its files from its own origin | 012, 022, 023 | 001 | integration |
| TC-014 | The binary alone, in an empty directory, serves the page and its files | 024 | 001 | e2e (server) |
| TC-015 | Fixes route, map page and page files do not exist on the device API | 025 | 001 (E3), 003 (E4) | integration |
| TC-016 | Last position, accuracy circle, local time, trace and framing on open | 011–016 | 001 | e2e (browser) |
| TC-017 | A day with a single fix has no line | 015 | 001 (A1), 002 (A3) | e2e (browser) |
| TC-018 | A day with no fixes shows the empty-day message | 018 | 001 (A2), 002 (A2) | e2e (browser) |
| TC-019 | The page shows that it is loading until the fixes arrive | 019 | 001, 002 | e2e (browser) |
| TC-020 | Unknown device shows the unknown-device message | 020 | 001 (E1) | e2e (browser) |
| TC-021 | Load failure shows an error and no fixes of another day | 017, 021 | 001 (E2), 002 (E1) | e2e (browser) |
| TC-022 | The day is the local calendar day, including 23 h and 25 h days | 011, 012, 014, 017 | 001, 002 (A1) | e2e (browser) |
| TC-023 | Only OpenStreetMap tiles are requested from another host, keyless, with attribution | 022, 023 | 001 | e2e (browser) |
| TC-024 | Framing keeps a large accuracy circle in view | 016 | 001 | e2e (browser) |
| TC-025 | Date picker and previous/next controls, month boundary, keyboard, narrow screen | 017 | 002, 002 (A1) | e2e (browser) |
| TC-026 | Rapid day changes show only the last selected day | 017 | 002 | e2e (browser) |
| TC-027 | README documents the fixes route and the map page | 026 | 001, 003 | inspection |

## Cases

### TC-001: Feature path in the browser: today, previous day, empty day, back

- Covers: FR-MAP-011, 012, 013, 014, 015, 017, 018, 022; UC-MAP-001, UC-MAP-002. Level: e2e (browser).
- Given the real server with data set DAYS.
- When the browser (1) opens `/map/dev-a` on the panel and waits for the load; (2) uses the
  previous-day control; (3) picks the date 2026-11-10; (4) picks 2026-11-17 and uses the next-day
  control.
- Then (1) the selected day shown is 2026-11-18; an OpenStreetMap map shows the attribution
  "© OpenStreetMap contributors"; one marker at `0.0030, 0.0010`; a circle centred there with radius
  25 m; the text `10:15:30` and an accuracy of `25` m are visible without clicking; one line with the
  points T1, T2, T3 in that order. (2) The selected day shown is 2026-11-17; one marker at
  `0.0110, 0.0120`, circle radius 40 m, text `19:45:10` and `40` m, one line Y1, Y2; no marker, circle,
  time or line of 2026-11-18 remains. (3) A message says there are no fixes that day; no marker,
  circle, time or line. (4) The selected day shown is 2026-11-18 and the display is again that of (1).

### TC-002: Range returns exactly that range's fixes with their five fields

- Covers: FR-MAP-001, FR-MAP-003; UC-MAP-003. Level: integration.
- Given `dev-a` enrolled with `FP_A` and these fixes sent:
  `{"lat": 0.001, "lon": -0.002, "acc": 12.5, "ts": 1700000001000, "prov": "gps"}`,
  `{"lat": -0.003, "lon": 0.004, "acc": 0, "ts": 1700000002000, "prov": "fused"}`,
  `{"lat": 0.005, "lon": 0.006, "acc": 300.25, "ts": 1700000003000, "prov": "network"}` (day 1), and
  `ts` 1700086401000 and 1700086402000 (day 2, any valid values).
- When `GET /locations/dev-a?from=1700000000000&to=1700086400000` on the panel, then the same with
  `from=1700086400000&to=1700172800000`.
- Then the first is `200`, `content-type` `application/json`, a body whose only key is `fixes` holding
  exactly the three day-1 fix objects above with exactly those values; the second holds exactly two
  fixes, `ts` 1700086401000 and 1700086402000.
- Corner cases: negative coordinates, `acc` 0, a fractional `acc`, every `prov`; extra query parameters
  (`&device=dev-b&limit=1`) on the first request give an identical response.

### TC-003: `from` is included and `to` is excluded

- Covers: FR-MAP-001; UC-MAP-003. Level: integration.
- Given `dev-a` with fixes at `ts` 1699999999999, 1700000000000, 1700000002999 and 1700000003000.
- When `GET /locations/dev-a?from=1700000000000&to=1700000003000`.
- Then `200` with exactly two fixes, `ts` 1700000000000 then 1700000002999.
- Corner cases: `from=0&to=1700000000000` returns only `ts` 1699999999999; `from=1700000000000&to=1700000000001`
  returns only `ts` 1700000000000.

### TC-004: Fixes are ordered by `ts`, ties by reception order

- Covers: FR-MAP-002; UC-MAP-003. Level: integration.
- Given `dev-a` with fixes sent in this order: `ts` 3000 `lat` 0.003; `ts` 1000 `lat` 0.001; `ts` 2000
  `lat` 0.0021; `ts` 2000 `lat` 0.0022.
- When `GET /locations/dev-a?from=0&to=10000`.
- Then the `lat` values in the response are, in order, 0.001, 0.0021, 0.0022, 0.003.

### TC-005: A revoked device still returns its fixes

- Covers: FR-MAP-001; UC-MAP-003. Level: integration.
- Given `dev-a` enrolled with `FP_A`, a fix sent with `ts` 1700000001000, then `dev-a` revoked.
- When `GET /locations/dev-a?from=1700000000000&to=1700000002000`.
- Then `200` with exactly one fix, `ts` 1700000001000.

### TC-006: Only the route device's fixes are returned

- Covers: FR-MAP-004; UC-MAP-003. Level: integration.
- Given `dev-a` (`FP_A`) with a fix `ts` 1700000001000 `lat` 0.001, and `dev-b` (`FP_B`) with fixes
  `ts` 1700000001000 `lat` 0.009 and `ts` 1700000002000 `lat` 0.008.
- When `GET /locations/dev-a?from=1700000000000&to=1700000003000`, then the same for `dev-b`.
- Then `dev-a` returns exactly one fix, `lat` 0.001; `dev-b` returns exactly two, `lat` 0.009 and 0.008.

### TC-007: Empty range, and a device with no fixes, return an empty list

- Covers: FR-MAP-005; UC-MAP-003 A1. Level: integration.
- Given `dev-a` with a fix at `ts` 1700000001000, and `dev-b` enrolled with no fixes.
- When `GET /locations/dev-a?from=1800000000000&to=1800086400000`, and
  `GET /locations/dev-b?from=0&to=1800000000000`.
- Then both are `200` with a body equal to `{"fixes":[]}` as JSON.

### TC-008: Missing or invalid `from`/`to` is 400, even for an unknown device

- Covers: FR-MAP-006; UC-MAP-003 E1. Level: integration.
- Given `dev-a` enrolled with a fix at `ts` 1700000001000.
- When `GET /locations/dev-a` with each query: none; `from=0` only; `to=10` only; `from=-1&to=10`;
  `from=0&to=-1`; `from=1.5&to=10`; `from=0&to=1.5`; `from=abc&to=10`; `from=0&to=abc`; `from=&to=10`;
  `from=0&to=`; `from=10&to=10`; `from=11&to=10`. Then `GET /locations/nobody?from=10&to=10` and
  `GET /locations/nobody?to=10`.
- Then every response is `400`, and no response contains a fix.

### TC-009: Unknown device with valid parameters is 404

- Covers: FR-MAP-007; UC-MAP-003 E2. Level: integration.
- Given an empty database, and in a second case `dev-a` enrolled with fixes.
- When `GET /locations/nobody?from=0&to=1800000000000`.
- Then `404` in both cases.

### TC-010: Database failure is 503

- Covers: FR-MAP-008; UC-MAP-003 E3. Level: integration.
- Given `dev-a` enrolled with a fix, then the pool closed.
- When `GET /locations/dev-a?from=0&to=1800000000000` on the panel router.
- Then `503`.

### TC-011: The fingerprint header is ignored on the panel

- Covers: FR-MAP-009; UC-MAP-003 A2. Level: integration.
- Given `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled, `dev-a` with two fixes.
- When each of these is sent without the header and with `x-client-cert-sha256` set to `FP_A`, `FP_B`
  and `FP_UNKNOWN`: `GET /locations/dev-a?from=0&to=1800000000000`, `GET /locations/nobody?from=0&to=1`,
  `GET /locations/dev-a?from=5&to=1`, `GET /map/dev-a`.
- Then for each request the four responses are identical (`200`, `404`, `400` and the page's status
  respectively).

### TC-012: Querying fixes changes no data

- Covers: FR-MAP-010; UC-MAP-001, UC-MAP-002, UC-MAP-003. Level: integration.
- Given `dev-a` enrolled with `FP_A` and two fixes; its last contact `L` as stored by #12 (no route
  reads last contact, so the test reads it through the pool: the one allowed side channel).
- When `GET /locations/dev-a?from=0&to=1800000000000` is sent three times, plus a `400`, a `404` and
  a `GET /map/dev-a` request.
- Then the three `200` bodies are identical with exactly the two fixes; the last contact of `dev-a` is
  still `L`; a following `POST /telemetry/dev-a` with `FP_A` and a valid fix is `201` (the device and
  its fingerprint are unchanged).

### TC-013: The panel serves the map page and its files from its own origin

- Covers: FR-MAP-012, FR-MAP-022, FR-MAP-023; UC-MAP-001. Level: integration.
- Given `dev-a` enrolled.
- When `GET /map/dev-a` on the panel, then a `GET` on the panel for every `<script src>` and
  `<link rel="stylesheet" href>` the HTML references.
- Then the page is `200` with `content-type` `text/html`; every referenced path is same-origin
  (starts with `/`, not `//`, and has no scheme or host); each answers `200` with a non-empty body and
  `content-type` JavaScript for scripts and `text/css` for stylesheets; one stylesheet contains
  `.leaflet-container` (Leaflet's CSS) and one script contains `Leaflet`.

### TC-014: The binary alone, in an empty directory, serves the page and its files

- Covers: FR-MAP-024; UC-MAP-001 (precondition). Level: e2e (server).
- Given the built server binary (`CARGO_BIN_EXE_atalaya-server`) copied into a new empty temporary
  directory, run with that directory as its working directory, a database path inside it and two
  free loopback ports.
- When over TCP: `GET /map/dev-a` on the panel, then a `GET` for every script and stylesheet the page
  references.
- Then every response is `HTTP/1.1 200 OK` with a non-empty body; the directory contains nothing but
  the binary and the database files.

### TC-015: Fixes route, map page and page files do not exist on the device API

- Covers: FR-MAP-025; UC-MAP-001 E3, UC-MAP-003 E4. Level: integration.
- Given `dev-a` enrolled with `FP_A` and a fix; the list of script and stylesheet paths read from the
  panel's `GET /map/dev-a`.
- When on the device router, without the header and with `x-client-cert-sha256: FP_A`:
  `GET /locations/dev-a?from=0&to=1800000000000`, `GET /map/dev-a`, and `GET` of each listed path.
- Then every response is `404`.

### TC-016: Last position, accuracy circle, local time, trace and framing on open

- Covers: FR-MAP-011, 012, 013, 014, 015, 016; UC-MAP-001. Level: e2e (browser).
- Given the real server with data set DAYS.
- When the browser opens `/map/dev-a` and the load finishes, without any click.
- Then the selected day shown is 2026-11-18; exactly one marker, at `0.0030, 0.0010`; exactly one
  circle, centred there, radius 25 m; visible text `10:15:30` (not `09:15:30`) and `25` m; exactly one
  line, through T1, T2, T3 in that order (not the reception order T2, T3, T1); the map's visible
  bounds contain T1, T2, T3 and the whole circle; no fix of 2026-11-17 is drawn.

### TC-017: A day with a single fix has no line

- Covers: FR-MAP-015; UC-MAP-001 A1, UC-MAP-002 A3. Level: e2e (browser).
- Given `dev-a` with one fix on 2026-11-18 at 07:05:09 local (`ts` 1794981909000), `lat` 0.0040,
  `lon` 0.0040, `acc` 10.
- When the browser opens `/map/dev-a`.
- Then one marker at `0.0040, 0.0040`, a circle radius 10 m, text `07:05:09` and `10` m, and no line.

### TC-018: A day with no fixes shows the empty-day message

- Covers: FR-MAP-018; UC-MAP-001 A2, UC-MAP-002 A2. Level: e2e (browser).
- Given `dev-a` enrolled with no fixes on 2026-11-18 (in a second case: data set DAYS, then the date
  2026-11-10 is picked after today has loaded).
- When the browser opens `/map/dev-a`.
- Then a message says there are no fixes that day; there is no marker, circle, fix time, accuracy or
  line; the map is not shown empty without the message.

### TC-019: The page shows that it is loading until the fixes arrive

- Covers: FR-MAP-019; UC-MAP-001, UC-MAP-002. Level: e2e (browser).
- Given data set DAYS; the browser holds back the response to the page's fixes request.
- When the browser opens `/map/dev-a`, the response is released, then the previous-day control is used
  with its response also held back and then released.
- Then while each response is held a loading indication is visible; after release it is gone and the
  day's marker and line are shown.

### TC-020: Unknown device shows the unknown-device message

- Covers: FR-MAP-020; UC-MAP-001 E1. Level: e2e (browser).
- Given the real server with data set DAYS (`dev-a` only).
- When the browser opens `/map/nobody`.
- Then a message says the device does not exist; no marker, circle, fix time or line; it is not the
  empty-day message.

### TC-021: Load failure shows an error and no fixes of another day

- Covers: FR-MAP-017, FR-MAP-021; UC-MAP-001 E2, UC-MAP-002 E1. Level: e2e (browser).
- Given data set DAYS; 2026-11-18 loaded and shown.
- When the previous-day control is used and the browser answers the fixes request with `503`; in a
  second run, the request fails at the network level; in a third run, the very first load fails.
- Then an error message says the fixes could not be loaded; no marker, circle, time or line of
  2026-11-18 (or of any day) remains; it is neither the empty-day nor the unknown-device message.

### TC-022: The day is the local calendar day, including 23 h and 25 h days

- Covers: FR-MAP-011, 012, 014, 017; UC-MAP-001, UC-MAP-002 A1. Level: e2e (browser).
- Given `dev-a` with fixes (local Europe/Madrid times):
  - 2026-03-28 23:59:59 (`ts` 1774738799000), 2026-03-29 00:00:00 (`ts` 1774738800000, `acc` 11),
    2026-03-29 23:59:59 (`ts` 1774821599000, `acc` 12), 2026-03-30 00:00:00 (`ts` 1774821600000);
  - 2026-10-25 00:00:00 (`ts` 1792879200000, `acc` 21), 2026-10-25 23:59:59 (`ts` 1792969199000,
    `acc` 22), 2026-10-26 00:00:00 (`ts` 1792969200000).
- When the date 2026-03-29 is picked, then 2026-10-25.
- Then for 2026-03-29 (23 h) the line has exactly the two points at 00:00:00 and 23:59:59, the time
  shown is `23:59:59` with `12` m; for 2026-10-25 (25 h) the line has exactly the points at 00:00:00
  and 23:59:59, the time shown is `23:59:59` with `22` m. Neither day shows the neighbouring-day fixes.
- Corner cases: the fix at 2026-03-30 00:00:00 local is on 2026-03-29 in UTC and must not appear.

### TC-023: Only OpenStreetMap tiles are requested from another host, keyless, with attribution

- Covers: FR-MAP-022, FR-MAP-023; UC-MAP-001. Level: e2e (browser).
- Given data set DAYS; the browser records every request; requests to hosts other than the panel are
  answered by the browser with an empty `200` (no external network needed).
- When the browser opens `/map/dev-a` and the load finishes.
- Then every script and stylesheet request goes to the panel's origin; every request to another host
  is an image request to `tile.openstreetmap.org` (or its `a`/`b`/`c` subdomains) with a
  `/{z}/{x}/{y}.png` path and no query string; at least one tile is requested; the map shows the text
  "© OpenStreetMap contributors".

### TC-024: Framing keeps a large accuracy circle in view

- Covers: FR-MAP-016; UC-MAP-001, UC-MAP-002. Level: e2e (browser).
- Given `dev-a` with two fixes on 2026-11-18, 08:00:00 at `0.0010, 0.0010` and 09:00:00 at
  `0.0012, 0.0010` with `acc` 5000.
- When the browser opens `/map/dev-a`.
- Then the map's visible bounds contain both fixes and the four points `0.0452, 0.0010`,
  `-0.0428, 0.0010`, `0.0012, 0.0450` and `0.0012, -0.0430` (0.044° from the last fix, just inside the
  5 km circle, whose radius is about 0.045°).

### TC-025: Date picker and previous/next controls, month boundary, keyboard, narrow screen

- Covers: FR-MAP-017; UC-MAP-002, UC-MAP-002 A1. Level: e2e (browser).
- Given `dev-a` with one fix on 2026-02-28 12:00:00 local (`ts` 1772276400000, `acc` 7) and one on
  2026-03-01 12:00:00 local (`ts` 1772362800000, `acc` 8); viewport 360 × 640.
- When the date 2026-03-01 is picked; then the previous-day control is activated with the keyboard
  only (Tab to it, Enter); then the next-day control the same way.
- Then after the pick the selected day shown is 2026-03-01 with `12:00:00` and `8` m; after previous,
  2026-02-28 with `7` m; after next, 2026-03-01 with `8` m. At 360 px wide the map, the date control,
  both day controls and the time and accuracy are visible without horizontal scrolling.

### TC-026: Rapid day changes show only the last selected day

- Covers: FR-MAP-017; UC-MAP-002 (postcondition: never fixes of another day). Level: e2e (browser).
- Given data set DAYS; 2026-11-18 loaded; the browser holds back fixes responses.
- When the previous-day control is used (request for 2026-11-17) and then the next-day control
  (request for 2026-11-18); the response for 2026-11-18 is released first, then the one for 2026-11-17.
- Then the selected day shown is 2026-11-18 and the map shows only its marker at `0.0030, 0.0010`,
  `10:15:30` and the line T1, T2, T3; nothing of 2026-11-17 appears after the late response.
- Corner cases: repeated action (the same control used several times in a row ends on the right day).

### TC-027: README documents the fixes route and the map page

- Covers: FR-MAP-026; UC-MAP-001, UC-MAP-003. Level: inspection (review).
- Given `server/README.md` after the change.
- When it is read.
- Then it documents `GET /locations/{device}` on the panel listener with `from` (included) and `to`
  (excluded) in milliseconds, the `{"fixes": [...]}` format with the five fields, and `200`, `400`,
  `404`, `503` each with its cause; it documents `GET /map/{device}` on the panel; examples use obvious
  fake ids and coordinates (no real place, fingerprint or hostname).

## Coverage

| FR | Cases |
| --- | --- |
| FR-MAP-001 | TC-002, TC-003, TC-005 |
| FR-MAP-002 | TC-004 |
| FR-MAP-003 | TC-002 |
| FR-MAP-004 | TC-006 |
| FR-MAP-005 | TC-007 |
| FR-MAP-006 | TC-008 |
| FR-MAP-007 | TC-009 |
| FR-MAP-008 | TC-010 |
| FR-MAP-009 | TC-011 |
| FR-MAP-010 | TC-012 |
| FR-MAP-011 | TC-001, TC-016, TC-022 |
| FR-MAP-012 | TC-001, TC-013, TC-016, TC-022 |
| FR-MAP-013 | TC-001, TC-016 |
| FR-MAP-014 | TC-001, TC-016, TC-017, TC-022 |
| FR-MAP-015 | TC-001, TC-016, TC-017 |
| FR-MAP-016 | TC-016, TC-024 |
| FR-MAP-017 | TC-001, TC-021, TC-022, TC-025, TC-026 |
| FR-MAP-018 | TC-001, TC-018 |
| FR-MAP-019 | TC-019 |
| FR-MAP-020 | TC-020 |
| FR-MAP-021 | TC-021 |
| FR-MAP-022 | TC-001, TC-013, TC-023 |
| FR-MAP-023 | TC-013, TC-023 |
| FR-MAP-024 | TC-014 |
| FR-MAP-025 | TC-015 |
| FR-MAP-026 | TC-027 |

## Notes for later stages

- #12 is not merged into `main`; enrolment and `POST /telemetry/{device}` come from it. FR-ENROL-016
  in #12 says the panel only serves `GET /healthz`; its purpose (no enrolment over the network) still
  holds, but a #12 test that asserts the panel's exact route list would conflict with this change.
- The browser cases are the only proof of FR-MAP-011 and 013 to 021. The verify stage only has `curl`,
  so it cannot replace them.

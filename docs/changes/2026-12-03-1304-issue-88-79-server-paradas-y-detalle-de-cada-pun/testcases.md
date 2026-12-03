# Test cases: issue #88, stops and point detail on the map

Specification: `docs/specifications/map-stops/functional.md` (FR-STOPS-001…019, new). Use cases: UC-STOPS-001…003
(new). It extends the map page of `location-map` (FR-MAP) and keeps its rules for parameters, ordering and page states.

The catalogues up to #85 hold up to TC-250. This change adds TC-251 onwards.

## Levels and boundaries

- **Integration (HTTP)**: `server/tests/`, the real panel and device routers in process over a temporary SQLite
  database, as in `locations.rs`. Fixes reach the database only through `POST /telemetry/{device}` on the device
  listener, with the fingerprint header of the enrolled device, in the order the case lists them ("received in this
  order"). The stops are read through `GET /locations/{device}/stops` on the panel listener. Nothing is mocked.
- **End-to-end (browser)**: `server/tests/`, the real server binary on loopback ports and the real browser of
  `server/tests/browser` (time zone `Europe/Madrid`, clock frozen at 2026-11-18 12:00:00 local), as in
  `map_browser.rs` and `refresh_browser.rs`. Failures are injected with the browser's request routing (`Rule`) or
  offline mode, never inside the server.
- **Documentation**: a test in `server/tests/` that reads `server/README.md`, as in `status_readme.rs`.

## Example data

All values are fake. The day is **2026-11-18** in `Europe/Madrid` (UTC+1). Times in the cases are local times of that
day unless said otherwise.

| Name | Local time | `ts` (ms) |
|---|---|---|
| `D0` (day start, 00:00) | 2026-11-18 00:00:00 | 1794956400000 |
| `D1` (next day start) | 2026-11-19 00:00:00 | 1795042800000 |
| `Y0` (previous day start) | 2026-11-17 00:00:00 | 1794870000000 |
| `t0805` | 08:05:00 | 1794985500000 |
| `t0812` | 08:12:00 | 1794985920000 |
| `t082045` | 08:20:45 | 1794986445000 |
| `t1000` | 10:00:00 | 1794992400000 |
| `t1005` | 10:05:00 | 1794992700000 |
| `t1006` | 10:06:00 | 1794992760000 |
| `t1008` | 10:08:00 | 1794992880000 |
| `t1010` | 10:10:00 | 1794993000000 |
| `t101001` | 10:10:01 | 1794993001000 |
| `t1012` | 10:12:00 | 1794993120000 |
| `t1020` | 10:20:00 | 1794993600000 |
| `t1100` | 11:00:00 | 1794996000000 |
| `t110320` | 11:03:20 | 1794996200000 |
| `t1108` | 11:08:00 | 1794996480000 |
| `t1130` | 11:30:00 | 1794997800000 |
| `y1800` | 2026-11-17 18:00:00 | 1794934800000 |
| `y1815` | 2026-11-17 18:15:00 | 1794935700000 |
| `y1830` | 2026-11-17 18:30:00 | 1794936600000 |

Places. Offsets are in latitude only, so the distance does not depend on the longitude (1° of latitude ≈ 111 195 m):

| Name | `lat`, `lon` | Distance to `A` |
|---|---|---|
| `A` | 0.010000, 0.010000 | 0 m |
| `A55` | 0.010500, 0.010000 | ≈ 56 m |
| `A60` | 0.010540, 0.010000 | ≈ 60 m |
| `A90` | 0.010810, 0.010000 | ≈ 90 m |
| `A99` | 0.010890, 0.010000 | ≈ 99 m |
| `A101` | 0.010910, 0.010000 | ≈ 101 m |
| `A120` | 0.011080, 0.010000 | ≈ 120 m |
| `A150` | 0.011350, 0.010000 | ≈ 150 m |
| `B` | 0.050000, 0.050000 | several km |
| `C` | 0.020000, 0.030000 | several km (yesterday's place) |

Devices: `dev-a` (fingerprint `FP_A`) and `dev-b` (fingerprint `FP_B`), enrolled with the test helpers; `dev-r`
enrolled and then revoked. `acc` is 20 unless the case says otherwise. "Stops of the day" means
`GET /locations/dev-a/stops?from=1794956400000&to=1795042800000` (`D0` to `D1`).

## Stop definition and range route (UC-STOPS-001), integration

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-251 | FR-STOPS-001, FR-STOPS-003, FR-STOPS-004, FR-STOPS-005 | UC-STOPS-001 main | `dev-a` fixes at `A` at `t1000`, `t1005`, `t1012`, `t1020` | stops of the day | `200 OK`, body exactly `{"stops":[{"from":1794992400000,"to":1794993600000,"lat":0.01,"lon":0.01}]}`; the stop object has exactly the keys `from`, `to`, `lat`, `lon` | acceptance 1 |
| TC-252 | FR-STOPS-001, FR-STOPS-009 | UC-STOPS-001 A1 | `dev-a` fixes at `A` at `t1000` and `t1008` | stops of the day | `200 OK`, body exactly `{"stops":[]}` | 8 min, acceptance 2 |
| TC-253 | FR-STOPS-001, FR-STOPS-009 | UC-STOPS-001 A1 | `dev-a` fixes at `A` at `t1000` and `t1010` | stops of the day | `{"stops":[]}` | exactly 600 000 ms is not a stop (acceptance 3) |
| TC-254 | FR-STOPS-001 | UC-STOPS-001 main | `dev-a` fixes at `A` at `t1000` and `t101001` | stops of the day | `{"stops":[{"from":1794992400000,"to":1794993001000,"lat":0.01,"lon":0.01}]}` | 600 001 ms is a stop (acceptance 3) |
| TC-255 | FR-STOPS-002, FR-STOPS-009 | UC-STOPS-001 A2 | `dev-a` fixes: `A` `t1000`, `A` `t1006`, `A150` `t1008`, `A` `t1020` | stops of the day | `{"stops":[]}` | a far fix cuts the sequence; the return to `A` does not join it (acceptance 4) |
| TC-256 | FR-STOPS-002 | UC-STOPS-001 A2 | `dev-a` fixes: `A` `t1000`, `A` `t1006`, `A90` `t1008`, `A` `t1020` | stops of the day | one stop `{"from":1794992400000,"to":1794993600000,"lat":0.01,"lon":0.01}` | a fix at 90 m keeps the sequence (acceptance 4) |
| TC-257 | FR-STOPS-002 | UC-STOPS-001 A2 | (a) `dev-a` fixes: `A` `t1000`, `A99` `t1012`; (b) on a fresh database, `A` `t1000`, `A101` `t1012` | stops of the day | (a) one stop from 1794992400000 to 1794993120000 at `A`; (b) `{"stops":[]}` | 100 m boundary from both sides |
| TC-258 | FR-STOPS-002, FR-STOPS-004 | UC-STOPS-001 main | `dev-a` fixes: `A` `t1000`, `A60` `t1005`, `A120` `t1012`, `A120` `t1020` | stops of the day | exactly one stop `{"from":1794992700000,"to":1794993600000,"lat":0.01054,"lon":0.01}` | distance is measured to the fix de partida, not to the previous fix (`A120` is 60 m from `A60` but 120 m from `A`); after a failed sequence the search restarts at the next fix, not after the cut |
| TC-259 | FR-STOPS-002 | UC-STOPS-001 main | `dev-a` fixes: `A` `t1000`, `B` `t1005`, `B` `t1012`, `B` `t1020` | stops of the day | exactly one stop `{"from":1794992700000,"to":1794993600000,"lat":0.05,"lon":0.05}` | the first fix alone is not a stop; the next fix starts a new search |
| TC-260 | FR-STOPS-002, FR-STOPS-007 | UC-STOPS-001 A3 | `dev-a` fixes, received in this order: `B` `t1100`, `B` `t1130`, `A` `t1000`, `A` `t1012`, `A` `t1020` | stops of the day | exactly two stops, in this order: `{"from":1794992400000,"to":1794993600000,"lat":0.01,"lon":0.01}`, `{"from":1794996000000,"to":1794997800000,"lat":0.05,"lon":0.05}` | reception order differs from `ts` order; no fix in both stops (acceptance 5) |
| TC-261 | FR-STOPS-002 | UC-STOPS-001 A3 | `dev-a` fixes: `A` `t1000`, `A` `t1012`, `A` `t1020`, `A` `t1100`, `A` `t1130` | stops of the day | exactly one stop from 1794992400000 to 1794997800000 at `A` | a long stay is one stop, never split in two sharing a fix |
| TC-262 | FR-STOPS-002, FR-STOPS-004 | UC-STOPS-001 main | `dev-a` fixes with the same `ts`, received in this order: `A55` `t1000`, `A` `t1000`; then `A` `t1020` | stops of the day | one stop `{"from":1794992400000,"to":1794993600000,"lat":0.0105,"lon":0.01}` | equal `ts`: the first received is the fix de partida (FR-MAP-002 order) |
| TC-263 | FR-STOPS-003, FR-STOPS-006 | UC-STOPS-001 A4 | `dev-a` fixes at `A` at `t1000`, `t1005`, `t1012`, `t1020` | `GET /locations/dev-a/stops?from=1794956400000&to=1794993600000` (`to` = `t1020`) | one stop `{"from":1794992400000,"to":1794993120000,"lat":0.01,"lon":0.01}` | `to` excluded: the fix at `to` does not lengthen the stop in progress (acceptance 6) |
| TC-264 | FR-STOPS-004, FR-STOPS-006 | UC-STOPS-001 A4 | `dev-a` fixes: `A55` `t1000`, `A` `t1005`, `A` `t1012`, `A` `t1020` | `GET /locations/dev-a/stops?from=1794992700000&to=1795042800000` (`from` = `t1005`) | one stop `{"from":1794992700000,"to":1794993600000,"lat":0.01,"lon":0.01}` | `from` included; the fix before `from` neither starts the stop nor gives its position |
| TC-265 | FR-STOPS-006, FR-STOPS-009 | UC-STOPS-001 A4 | `dev-a` fixes at `A` at `t1000`, `t1005`, `t1012`, `t1020` | `GET /locations/dev-a/stops?from=1794992400000&to=1794993000000` (`t1000` to `t1010`) | `{"stops":[]}` | fixes of the same place outside the range do not count (feature path step 3) |
| TC-266 | FR-STOPS-008 | UC-STOPS-001 main | `dev-a` fixes at `A` at `t1000`, `t1005`; `dev-b` fixes at `A` at `t1012`, `t1020`, and at `B` at `t1100`, `t1130` | stops of the day for `dev-a`, then for `dev-b` | `dev-a`: `{"stops":[]}`; `dev-b`: exactly one stop `{"from":1794996000000,"to":1794997800000,"lat":0.05,"lon":0.05}` | fixes of two devices in the same place never form a stop together |
| TC-267 | FR-STOPS-005, FR-STOPS-009 | UC-STOPS-001 A1 | `dev-a` enrolled with no fixes; `dev-r` sent fixes at `A` at `t1000`, `t1020` and was then revoked | stops of the day for `dev-a`, then for `dev-r` | `dev-a`: `200 OK` `{"stops":[]}`; `dev-r`: `200 OK` with one stop from 1794992400000 to 1794993600000 at `A` | no fixes; revoked device still answered |
| TC-268 | FR-STOPS-010 | UC-STOPS-001 E1 | `dev-a` enrolled | `GET /locations/dev-a/stops` with each of: no `from`; no `to`; `from=-1`; `from=1.5`; `from=abc`; `from=` (empty); `to=abc`; `from=1794993000000&to=1794993000000`; `from=1794993000000&to=1794992400000`; and `GET /locations/nobody/stops?from=abc&to=1` | each is `400 Bad Request` | missing, negative, fractional, non-numeric, empty, `to == from`, `to < from`; parameters checked before the device |
| TC-269 | FR-STOPS-010 | UC-STOPS-001 E2 | `dev-a` enrolled, `nobody` not enrolled | `GET /locations/nobody/stops?from=1794956400000&to=1795042800000` | `404 Not Found` | unknown device with valid parameters |
| TC-270 | FR-STOPS-010 | UC-STOPS-001 E3 | `dev-a` enrolled with fixes, then the database becomes unavailable (as in `latest.rs` TC-050) | stops of the day | `503 Service Unavailable` | database failure |
| TC-271 | FR-STOPS-011 | UC-STOPS-001 A5 | `dev-a` fixes at `A` at `t1000`, `t1012`, `t1020` | stops of the day, once without and once with the fingerprint header set to `FP_B`, then the same request twice more | all four responses are `200 OK` with the same body (one stop from 1794992400000 to 1794993600000 at `A`); afterwards `GET /locations/dev-a?from=…&to=…` still returns the same 3 fixes and the device list shows the same last contact as before the reads | header ignored; repeated reads change nothing |
| TC-272 | FR-STOPS-012 | UC-STOPS-001 E4 | `dev-a` enrolled with fixes at `A` at `t1000`, `t1020` | `GET /locations/dev-a/stops?from=1794956400000&to=1795042800000` on the device listener, without and with the header `FP_A` | both `404 Not Found`; the panel listener answers the same request with `200 OK` | device API never has the route |

## Map page (UC-STOPS-002, UC-STOPS-003), end-to-end in the browser

Data set **STOPS** for `dev-a`, sent in this order: `A` `t1000` (acc 20), `A` `t1005`, `A` `t1012`, `A` `t1020`,
`B` `t1100`, `B` `t110320` (acc 35), `B` `t1108`. It has exactly one stop (10:00–10:20 at `A`); `B` lasts 8 min.

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-273 | FR-STOPS-013, FR-STOPS-014 | UC-STOPS-002 main | STOPS | open `/map/dev-a` (today) and click the stop marker | exactly one stop marker, at (0.01, 0.01); its icon differs from the last-position marker (which is at `B`, (0.05, 0.05)); after the click the page shows the text «parado de 10:00 a 10:20» | acceptance 1; the 8-min stay at `B` has no marker |
| TC-274 | FR-STOPS-015 | UC-STOPS-002 main | STOPS | open `/map/dev-a` and click the point at `B` `t110320` | one clickable point at the `lat`/`lon` of each of the 7 fixes, including the last position (0.05, 0.05); after the click the page shows «11:03:20 · ±35 m» | acceptance 8 |
| TC-275 | FR-STOPS-014, FR-STOPS-015 | UC-STOPS-002 A2 | `dev-a` fixes: `A` `t0805` (acc 12.4), `A` `t0812`, `A` `t082045`, `B` `t1000`, `B` `t1012`, `B` `t1020` (acc 34.6) | open `/map/dev-a`, click each stop marker, then the point of `t0805` and the point of `t1020` | two stop markers, at `A` and at `B`; their texts are «parado de 08:05 a 08:20» and «parado de 10:00 a 10:20»; the points show «08:05:00 · ±12 m» and «10:20:00 · ±35 m» | two stops; two-digit hours with leading zero; `HH:MM` drops seconds (08:20:45 → 08:20, not 08:21); `acc` rounded down and up; last-position point clickable |
| TC-276 | FR-STOPS-016 | UC-STOPS-002 A1, UC-STOPS-003 A2 | `dev-a` fixes at `A` at `t1000` and `t1008` | open `/map/dev-a` | the trace, the last-position marker at (0.01, 0.01) and 2 points are shown; there is no stop marker | day with fixes and no stops (acceptance 2) |
| TC-277 | FR-STOPS-018 | UC-STOPS-002 E1 | `dev-a` enrolled with no fixes | open `/map/dev-a` | the page shows «No hay fixes este día.»; no stop marker and no point | empty day |
| TC-278 | FR-STOPS-018 | UC-STOPS-002 E2 | `nobody` not enrolled | open `/map/nobody` | the page shows «El device no existe.»; no stop marker and no point | unknown device |
| TC-279 | FR-STOPS-018 | UC-STOPS-002 E3 | STOPS | open `/map/dev-a` with, in turn: the stops request answered `503` by the browser routing; the stops request failing at the network; the fixes request answered `503`; the browser offline | in every run the page shows «No se han podido cargar los fixes.»; no stop marker and no point | failure of either load, server error and network error |
| TC-280 | FR-STOPS-017, FR-STOPS-013, FR-STOPS-015 | UC-STOPS-003 main | STOPS today, plus yesterday `C` `y1800`, `C` `y1815`, `C` `y1830` | open `/map/dev-a`, go to the previous day, click its stop marker, then go to the next day | on the previous day: exactly 3 points, all at `C`, one stop marker at `C` whose text is «parado de 18:00 a 18:30», and no marker or point at `A` or `B`; back on today: exactly 7 points and the one stop marker at `A`, and none at `C` | day change both ways; nothing of the other day stays |
| TC-281 | FR-STOPS-017, FR-STOPS-018 | UC-STOPS-003 E1 | STOPS today, nothing yesterday | open `/map/dev-a`, then go to the previous day; then, on a second run, block the stops request with the browser routing (`503`) before going to the previous day | first run: «No hay fixes este día.», no stop marker and no point; second run: «No se han podido cargar los fixes.», no stop marker and no point; in both, nothing at `A` or `B` stays visible | day change to an empty day and to a failed load |
| TC-282 | FR-STOPS-017, FR-STOPS-003 | UC-STOPS-003 A1 | today `dev-a` fixes at `A` at `t1000`, `t1005`, `t1012`; the device connected to the command channel (as in `refresh_browser.rs`) | open `/map/dev-a`, click the stop marker; press «Actualizar ahora»; the device answers with a fix at `A` at 11:00:00 (`t1100`); click the stop marker again | before: «parado de 10:00 a 10:12», 3 points; after the new fix is shown: «parado de 10:00 a 11:00», 4 points, one of them at `A` showing «11:00:00 · ±20 m»; still exactly one stop marker | a stop in progress lengthened by the refreshed fix |

## Documentation

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-283 | FR-STOPS-019 | UC-STOPS-001 | the repository | read `server/README.md` | it has a section for `GET /locations/{device}/stops` that names the panel listener; names `from` and `to` (ms Unix, `from` included, `to` excluded); states the 100 m and 10 min rule; shows the response shape with `stops`, `from`, `to`, `lat`, `lon`; lists `200`, `400`, `404` (unknown device and device API) and `503` with their causes; its example values are obviously fake (no real-looking hostnames or fingerprints) | documentation |

## Coverage

| FR | Cases |
|---|---|
| FR-STOPS-001 | TC-251, TC-252, TC-253, TC-254 |
| FR-STOPS-002 | TC-255, TC-256, TC-257, TC-258, TC-259, TC-260, TC-261, TC-262 |
| FR-STOPS-003 | TC-251, TC-263, TC-282 |
| FR-STOPS-004 | TC-251, TC-258, TC-262, TC-264 |
| FR-STOPS-005 | TC-251, TC-267 |
| FR-STOPS-006 | TC-263, TC-264, TC-265 |
| FR-STOPS-007 | TC-260 |
| FR-STOPS-008 | TC-266 |
| FR-STOPS-009 | TC-252, TC-253, TC-255, TC-265, TC-267 |
| FR-STOPS-010 | TC-268, TC-269, TC-270 |
| FR-STOPS-011 | TC-271 |
| FR-STOPS-012 | TC-272 |
| FR-STOPS-013 | TC-273, TC-275, TC-280 |
| FR-STOPS-014 | TC-273, TC-275 |
| FR-STOPS-015 | TC-274, TC-275, TC-280 |
| FR-STOPS-016 | TC-276 |
| FR-STOPS-017 | TC-280, TC-281, TC-282 |
| FR-STOPS-018 | TC-277, TC-278, TC-279, TC-281 |
| FR-STOPS-019 | TC-283 |

| UC | Integration / end-to-end cases |
|---|---|
| UC-STOPS-001 | TC-251…TC-272 (integration) |
| UC-STOPS-002 | TC-273…TC-279 (end-to-end) |
| UC-STOPS-003 | TC-276, TC-280, TC-281, TC-282 (end-to-end) |

Acceptance 9 (screenshot in the PR) is checked by the verify stage and the review, not by a test case. Acceptance 10
(fake values only) holds for every case above by construction of the example data.

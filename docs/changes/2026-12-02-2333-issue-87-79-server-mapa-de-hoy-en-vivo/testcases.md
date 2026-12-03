# Test cases: today's map live (#87)

Specification: `docs/specifications/live-map/functional.md`. Use cases: `UC-LIVEMAP-001` (watch today's track
advance), `UC-LIVEMAP-002` (hide and come back to the tab), `UC-LIVEMAP-003` (another day, no periodic poll).

## Fixtures

- Server: the real binary on loopback ports, `device-ejemplo` enrolled through the CLI with `FP_A`; fixes are sent
  by a script acting as the device with `POST /telemetry/device-ejemplo` on the device listener, as in
  `refresh_browser.rs`. Browser: headless Chromium in `Europe/Madrid`, as in `server/tests/browser/mod.rs`.
- Page clock: starts at `NOW_MS` = 2026-11-18 12:00:00 local. Time is a boundary: the browser cases control the
  page's clock **and its timers**, so "30 s pass" means 30 s of page time, not 30 s of wall time. A count of
  requests "after N s" is read after advancing the page by N s and letting pending requests settle.
- Tab visibility is a boundary too: "the tab becomes hidden/visible" means `document.visibilityState` becomes
  `hidden`/`visible` and the page receives `visibilitychange`.
- A **periodic request** is a `GET /locations/device-ejemplo?from=…&to=…` that the page makes without a load of
  the day (open, day change, reload) and without a «Actualizar ahora» press. The wait of «Actualizar ahora» asks
  `/locations/device-ejemplo/latest`, never `?from=`, so the two are told apart by path.
- Fixed values (Unix ms, local time):

| Name | `ts` | Local | `lat`, `lon` | `acc` |
| --- | --- | --- | --- | --- |
| start of today | 1_794_956_400_000 | 2026-11-18 00:00:00 | | |
| end of today (start of 2026-11-19) | 1_795_042_800_000 | 2026-11-19 00:00:00 | | |
| `LATE` | 1_794_981_600_000 | 07:00:00 | 9.99, 19.99 | 30 |
| `EARLIER` (today, already on the server) | 1_794_985_200_000 | 08:00:00 | 10.0, 20.0 | 15 |
| `NEW` | 1_794_988_800_000 | 09:00:00 | 10.01, 20.01 | 8 |
| `NEWER` | 1_794_992_400_000 | 10:00:00 | 10.02, 20.02 | 5 |
| `YESTERDAY` | 1_794_898_800_000 | 2026-11-17 08:00:00 | 11.0, 21.0 | 12 |

- With `EARLIER` shown, the expected periodic request is exactly
  `/locations/device-ejemplo?from=1794985200001&to=1795042800000`; with `NEW` shown,
  `from=1794988800001`; with no fix of today shown, `from=1794956400000`. Yesterday's load is
  `from=1794870000000&to=1794956400000`.
- No new control appears on the page, so narrow screens and keyboard need no new case; the existing map and
  refresh cases keep covering them.

## Cases

| TC | FR | UC | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- | --- |
| TC-127 | FR-LIVEMAP-001, 002 | UC-LIVEMAP-001 | Browser | Given the map of `device-ejemplo` open on today showing `EARLIER`, tab visible. When 29 s pass after the load ended, then no periodic request has been made. When 1 more s passes, then exactly one periodic request has been made, to `?from=1794985200001&to=1795042800000`. | Nothing before 30 s; `from` is one ms after the last shown `ts`, `to` the end of today. |
| TC-128 | FR-LIVEMAP-001 | UC-LIVEMAP-001 | Browser | Given the map open on today showing `EARLIER`, tab visible, nothing new on the server. When 95 s pass, then exactly 3 periodic requests have been made, each with `from=1794985200001`. | Repeated polls; an empty answer keeps the same `from`. |
| TC-129 | FR-LIVEMAP-001, 012 | UC-LIVEMAP-001 | Browser | Given the map open on today showing `EARLIER`, tab visible, and periodic requests held by the browser (`Rule::Hold`). When 30 s pass, the first periodic request is held; then 90 s more pass and the tab is hidden and shown again, then exactly one periodic request has been made (none started while the first is in flight). When it is released (answer: no fixes) and 29 s pass, then still one; when 1 more s passes, then two. | No overlap, also when visibility returns while a poll is in flight; the 30 s count from the end of the previous poll, not its start. |
| TC-130 | FR-LIVEMAP-003 | UC-LIVEMAP-001 | Browser (feature path) | Given the map open on today showing `EARLIER`, tab visible, and a marker `window.__noReload = true` set on the page. When the device script posts `NEW` (server answers `200`) and the next periodic poll answers, then: one marker at 10.01, 20.01; one circle centred there with radius 8; last time «09:00:00» and acc «8 m»; one line through 10.0, 20.0 then 10.01, 20.01; the map bounds contain both points and the circle; `window.__noReload` is still `true`. | Fix sent through the real device API; no page reload. |
| TC-131 | FR-LIVEMAP-002, 003 | UC-LIVEMAP-001 | Browser | Given the map open on today showing `EARLIER`, and the server holding `NEWER` and `NEW` (posted in that order). When the next periodic poll answers, then the marker is at 10.02, 20.02, last time «10:00:00» and acc «5 m», and the line joins 10.0, 20.0 → 10.01, 20.01 → 10.02, 20.02. When 30 s more pass, then the next periodic request has `from=1794992400001`. | Several fixes in one answer; last position is the highest `ts`, not the last one posted; next `from` follows the new last position. |
| TC-132 | FR-LIVEMAP-004 | UC-LIVEMAP-001 (A1) | Browser | Given the map open on today showing `EARLIER`, and the person of the panel has moved the map to centre 40.0, -3.0 at zoom 5. When a periodic poll answers with no fixes, then the centre is still 40.0, -3.0 and the zoom 5, the marker is at 10.0, 20.0, last time «08:00:00», acc «15 m», and there is no line. | Empty answer leaves track, last position and the person's framing alone. |
| TC-133 | FR-LIVEMAP-002, 005 | UC-LIVEMAP-001 (A2) | Browser | Given the server with only `YESTERDAY`, the map open on today showing «No hay fixes este día.». When 30 s pass, then the periodic request is `?from=1794956400000&to=1795042800000`. When the device posts `NEW` and the next poll answers, then the message is hidden, a marker and a circle of radius 8 are at 10.01, 20.01, last time «09:00:00», acc «8 m», and there is no line. | Empty day asks the whole day; first fix of the day with a single point (no line). |
| TC-134 | FR-LIVEMAP-002, 005 | UC-LIVEMAP-001 (A3) | Browser | Given the server with `EARLIER` and the day's load answered `503` by the browser, the page shows «No se han podido cargar los fixes.». When requests go to the server again and 30 s pass, then the periodic request is `?from=1794956400000&to=1795042800000`, the error message is hidden and the marker is at 10.0, 20.0 with last time «08:00:00». | Failed load is followed by whole-day polls; error gives way to fixes. |
| TC-135 | FR-LIVEMAP-005 | UC-LIVEMAP-001 (A3) | Browser | Given the server with only `YESTERDAY` and the day's load failed at the network level, the page shows «No se han podido cargar los fixes.». When the network is back and a periodic poll answers with no fixes, then the page shows «No hay fixes este día.» and no marker. | Error replaced by the empty-day message. |
| TC-136 | FR-LIVEMAP-006 | UC-LIVEMAP-001 | Browser | Given the map open on today showing `EARLIER`, and periodic requests held. When 30 s pass and the periodic request is held, then the status element is hidden, no text «Cargando fixes…» is shown, and the marker is still at 10.0, 20.0. | The loading indicator never appears while a poll is in flight. |
| TC-137 | FR-LIVEMAP-007 | UC-LIVEMAP-001 (E1), UC-LIVEMAP-002 (E1) | Browser | Given the map open on today showing `EARLIER`, and periodic requests answered with each of: `503`, `404`, `200` with an empty (invalid) body, a network failure. When a periodic poll fails, then the page shows the same as before: marker at 10.0, 20.0, last time «08:00:00», acc «15 m», status element hidden, no error or empty-day text, the «Actualizar ahora» indicator unchanged. When the device posts `NEW`, requests go to the server again and 30 s pass, then the next periodic request has `from=1794985200001` and the marker moves to 10.01, 20.01. | Server error, unknown-device answer, malformed body and network error; retry from the same last position; recovery shows the new fix. |
| TC-138 | FR-LIVEMAP-008 | UC-LIVEMAP-002 | Browser | Given the map open on today showing `EARLIER`, tab visible, no «Actualizar ahora» wait. When the tab becomes hidden 5 s after the load and 5 minutes pass, then the page has made 0 requests to `/locations/` in that time. | Long hidden period; nothing at the 30 s mark that would have fired. |
| TC-139 | FR-LIVEMAP-008, 012 | UC-LIVEMAP-002 (A2) | Browser | Given the map open on today showing `EARLIER`, the device has posted `NEW`, and periodic requests held. When a periodic request is held, the tab becomes hidden and the request is released, then the marker is at 10.01, 20.01; when 2 minutes more pass hidden, then no other request to `/locations/` has been made. | A poll in flight when hiding still shows its answer; no new one starts while hidden. |
| TC-140 | FR-LIVEMAP-009 | UC-LIVEMAP-002 | Browser | Given the map open on today showing `EARLIER`, the tab hidden for 2 minutes, and the device posting `NEW` meanwhile. When the tab becomes visible, then within 1 s of page time one periodic request `?from=1794985200001&to=1795042800000` is made and the marker moves to 10.01, 20.01; then after 29 s more no other request, and after 1 s more one with `from=1794988800001`. | Immediate poll on return; the 30 s restart from that poll. |
| TC-141 | FR-LIVEMAP-010 | UC-LIVEMAP-003 | Browser | Given the server with `EARLIER` and `YESTERDAY`, the map open on today, tab visible. When the person selects the previous day (control «anterior»), then one request `?from=1794870000000&to=1794956400000` loads and the marker is at 11.0, 21.0; when 5 minutes pass, and the tab is hidden and shown again, then no other request to `/locations/` has been made. | Previous day; visibility returning with another day (UC-LIVEMAP-002 A3). |
| TC-142 | FR-LIVEMAP-010 | UC-LIVEMAP-003 | Browser | Given the map on the previous day as in TC-141. When the person selects 2026-11-18 in the date field, then one load request `?from=1794956400000&to=1795042800000` is made; after 29 s no periodic request; after 1 s more one periodic request with `from=1794985200001`. | Back to today restarts polling from that load. |
| TC-143 | FR-LIVEMAP-010 | UC-LIVEMAP-003 (A2) | Browser | Given the page clock at 2026-11-18 23:59:50 (1_795_042_790_000), the server with `EARLIER`, the map open and loaded on today. When 60 s pass (crossing 00:00), then the date field still says 2026-11-18 and no periodic request has been made after the load. | Midnight: the selected day stops being today and polling stops. |
| TC-144 | FR-LIVEMAP-011 | UC-LIVEMAP-003 (A4) | Browser | Given no device `device-inexistente`. When `/map/device-inexistente` is open and 2 minutes pass, tab visible, then the page shows «El device no existe.» and exactly one request to `/locations/` was made (the load). | Unknown device never polls. |
| TC-145 | FR-LIVEMAP-012 | UC-LIVEMAP-003 (A1) | Browser | Given the server with `EARLIER` and `YESTERDAY`, the map open on today, the device has posted `NEW`, and periodic requests held. When a periodic request is held, the person selects the previous day and its load shows `YESTERDAY`, and then the held request is released (it carries `NEW`), then the marker is at 11.0, 21.0, last time «08:00:00», acc «12 m», and the date field says 2026-11-17. | Stale answer after a day change is ignored. |
| TC-146 | FR-LIVEMAP-013 | UC-LIVEMAP-002 (A1) | Browser | Given the map open on today, the device connected, and «Actualizar ahora» pressed (indicator «Petición enviada al device. Esperando el fix nuevo…»). When the tab becomes hidden and 10 s pass, then requests to `/locations/device-ejemplo/latest` keep being made (at least 3) and no `?from=` request is made; when the device posts a fix after the press and the tab stays hidden, then the indicator reads «Fix nuevo recibido a las HH:MM:SS.» with that fix's local time and the marker is at that fix. | The refresh wait keeps checking while hidden; only the periodic poll stops. |
| TC-147 | FR-LIVEMAP-010, 013 | UC-LIVEMAP-003 (A3) | Browser | Given the map on the previous day, the device connected. When «Actualizar ahora» is pressed and the device posts a fix after the press, then the page selects 2026-11-18, the indicator reads «Fix nuevo recibido a las HH:MM:SS.», and 30 s after that load one periodic request is made with `from` one ms after that fix's `ts`. | Refresh from another day switches to today and polling resumes from that load. |
| TC-148 | FR-LIVEMAP-013 | UC-LIVEMAP-001 (A4) | Browser | Given the map open on today showing `EARLIER`, and «Actualizar ahora» failed (`/refresh` answered `503`): indicator «No se ha podido pedir la actualización.». When a periodic poll brings `NEW`, and a later one fails, then the indicator text and `data-state` are still «No se ha podido pedir la actualización.» / `failed`. | The periodic poll, successful or failed, never touches the refresh indicator. |
| TC-149 | FR-LIVEMAP-013 | UC-LIVEMAP-001 (A4) | Browser | The existing «Actualizar ahora» cases TC-040 to TC-051 (`refresh_browser.rs`) keep passing unchanged. | Regression: wait, checks and indicator work as before. |
| TC-150 | FR-LIVEMAP-002 | UC-LIVEMAP-001 (A5) | Browser | Given the map open on today showing `EARLIER`. When the device posts `LATE` (07:00, before `EARLIER`) and a periodic poll answers, then the marker is still at 10.0, 20.0 and there is no line; when the person selects the previous day and then today again, then the line joins 9.99, 19.99 → 10.0, 20.0. | Late fixes are not asked by the poll; they appear on reload of the day. |
| TC-151 | FR-LIVEMAP-002 | UC-LIVEMAP-001 | Integration | Given `device-ejemplo` with `EARLIER`, `NEW` and a fix at exactly 1_795_042_800_000 (start of tomorrow) stored through `POST /telemetry`. When the panel router answers `GET /locations/device-ejemplo?from=1794985200001&to=1795042800000`, then `200` with exactly one fix: `NEW` (lat 10.01, lon 20.01, acc 8, ts 1794988800000). | The query the poll makes excludes the last shown fix and the start of tomorrow (server side of the feature path, step 4). |

## Coverage

| FR | Cases |
| --- | --- |
| FR-LIVEMAP-001 | TC-127, TC-128, TC-129 |
| FR-LIVEMAP-002 | TC-127, TC-131, TC-133, TC-134, TC-150, TC-151 |
| FR-LIVEMAP-003 | TC-130, TC-131 |
| FR-LIVEMAP-004 | TC-132 |
| FR-LIVEMAP-005 | TC-133, TC-134, TC-135 |
| FR-LIVEMAP-006 | TC-136 |
| FR-LIVEMAP-007 | TC-137 |
| FR-LIVEMAP-008 | TC-138, TC-139 |
| FR-LIVEMAP-009 | TC-140 |
| FR-LIVEMAP-010 | TC-141, TC-142, TC-143, TC-147 |
| FR-LIVEMAP-011 | TC-144 |
| FR-LIVEMAP-012 | TC-129, TC-139, TC-145 |
| FR-LIVEMAP-013 | TC-146, TC-147, TC-148, TC-149 |

User flows: UC-LIVEMAP-001 end to end in TC-130 (feature path), UC-LIVEMAP-002 in TC-140, UC-LIVEMAP-003 in
TC-141 and TC-142. Existing browser cases that count requests to `/locations/` over more than 30 s of page time
must not be broken by the periodic poll; the tests stage checks TC-040 to TC-051 and the map cases with that in mind.

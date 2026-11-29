# Test cases: device status in the panel (#15)

Specification: `docs/specifications/device-status/functional.md`. Use cases: `UC-STATUS-001` (see the
status next to the map), `UC-STATUS-002` (query the status by route), `UC-STATUS-003` (record the last
contact).

## Fixtures and conventions

- **Integration** cases run `device_router` and `panel_router` in process (`tower::ServiceExt::oneshot`)
  against one temporary SQLite database opened with `open_database`, both routers sharing the pool, as in
  `server/tests/health.rs`.
- **End-to-end (browser)** cases start the real server on loopback ports with a temporary database and
  drive the panel page `GET /map/{device}` in a headless browser, as the #14 test cases do. The browser's
  network is observed, and intercepted only where a case says so. The browser clock is a boundary: a case
  may fix it or move it forward. If the tests stage cannot drive a browser with the crates in
  `server/Cargo.toml`, it reports that as blocked instead of weakening these cases.
- Devices are enrolled and revoked through the enrolment interface of #12. Telemetry is sent only through
  `POST /telemetry/{device}` on the device API with the batch body of #13 and the device's fingerprint in
  `x-client-cert-sha256`.
- Example values, obviously fake: devices `dev-ejemplo-1` and `dev-ejemplo-2`; `dev-no-existe` is never
  enrolled. Fingerprints `FP_1` (64 × `a`) for `dev-ejemplo-1`, `FP_2` (64 × `b`) for `dev-ejemplo-2`,
  `FP_UNKNOWN` (64 × `f`) enrolled for no device. Coordinates near `0, 0` (open sea).
- **Reception bracket**: for each accepted telemetry request the test reads the wall clock in ms right
  before sending (`before`) and right after the response (`after`). "`last_contact` is the reception of
  request R" means `before(R) ≤ last_contact ≤ after(R)`. When a case needs two receptions to be told
  apart, the test waits until the wall clock is past `after` of the first before sending the second.
- **Status body** means the JSON body of `GET /status/{device}` on the panel. "Exact keys" means the key
  set of the object is exactly the one listed, no more and no fewer.
- Samples used by several cases:

  | Name | `id` | `ts` | `battery` | `network` |
  | --- | --- | --- | --- | --- |
  | S_OLD | `sample-0001` | 1700000000000 | `{"level": 90, "charging": true}` | `{"type": "wifi", "signal": -50}` |
  | S_NEW | `sample-0002` | 1700000060000 | `{"level": 72, "charging": false}` | `{"type": "mobile", "signal": -90}` |

  Fix F1: `{"id": "fix-0001", "lat": 0.001, "lon": 0.001, "acc": 15, "ts": 1700000030000, "prov": "gps"}`.
- **L-clock** (browser cases on formatting): after sending the telemetry, the test reads `L` =
  `last_contact` from `GET /status/{device}` and fixes the browser clock at `L + Δ` before opening the
  page. `L` is an input; every expected text is a literal.

## Summary

| TC | Title | FR | UC | Level |
| --- | --- | --- | --- | --- |
| TC-001 | Feature path in the browser: reported and never-reported devices | 009, 011–016, 018, 019 | 001, 002, 003 | e2e (browser) |
| TC-002 | After a batch, status has the reception time and the sample with the highest `ts` | 001, 002, 003, 009 | 002, 003 | integration |
| TC-003 | An older sample received later does not change `sample` but advances `last_contact` | 003, 009 | 003 (A2) | integration |
| TC-004 | Equal `ts`: the last stored sample wins; a resent `id` does not count as new | 003 | 002 (A4) | integration |
| TC-005 | Sample without signal, network `none`, and boundary values | 003 | 002 (A3) | integration |
| TC-006 | Never-reported device and device with only fixes | 001, 002, 003 | 002 (A1, A2) | integration |
| TC-007 | A revoked device returns its status | 001, 002, 003 | 002 (A5) | integration |
| TC-008 | The status contains only the route device's data | 004 | 002 | integration |
| TC-009 | Unknown device is 404 | 005 | 002 (E1) | integration |
| TC-010 | Database failure is 503 | 006 | 002 (E2) | integration |
| TC-011 | The fingerprint header is ignored on the panel | 007 | 002 (A6) | integration |
| TC-012 | Querying the status changes no data | 008 | 001, 002 | integration |
| TC-013 | A rejected telemetry request changes no last contact | 009 | 003 (E1) | integration |
| TC-014 | A resent batch advances the last contact | 009 | 003 (A1) | integration |
| TC-015 | Concurrent accepted requests | 003, 009 | 003 | integration |
| TC-016 | The last contact survives deleting every fix | 010 | 003 (A3) | integration |
| TC-017 | The status route does not exist on the device API | 022 | 002 (E3) | integration |
| TC-018 | Battery and network texts for every network type | 011, 012, 013 | 001 (A1–A4) | e2e (browser) |
| TC-019 | "Última vez visto" rounding and thresholds | 014 | 001 (A4–A6) | e2e (browser) |
| TC-020 | Elapsed time updates without asking the server again | 015 | 001 | e2e (browser) |
| TC-021 | A never-reported device shows the "never reported" message | 016 | 001 (A7) | e2e (browser) |
| TC-022 | Contact without samples shows last seen and "no battery or network data" | 017 | 001 (A8) | e2e (browser) |
| TC-023 | Changing day does not change the status | 018 | 001 | e2e (browser) |
| TC-024 | The page shows that the status is loading | 019 | 001 | e2e (browser) |
| TC-025 | Status load failure shows an error and the map keeps working | 020 | 001 (E1) | e2e (browser) |
| TC-026 | Unknown device shows the unknown-device message and no status | 021 | 001 (E2) | e2e (browser) |
| TC-027 | Status visible next to the map on a narrow screen | 011 | 001 | e2e (browser) |
| TC-028 | README documents `GET /status/{device}` | 023 | 002 | inspection |

## Cases

### TC-001: Feature path in the browser: reported and never-reported devices

- Covers: FR-STATUS-009, 011, 012, 013, 014, 015, 016, 018, 019; UC-STATUS-001, UC-STATUS-002,
  UC-STATUS-003. Level: e2e (browser).
- Given the real server; `dev-ejemplo-1` enrolled with `FP_1` and `dev-ejemplo-2` enrolled with `FP_2`;
  `POST /telemetry/dev-ejemplo-1` with `FP_1` and a batch with one fix (`ts` = now, near `0, 0`) and the
  samples S_OLD and S_NEW, listed S_NEW first, answers `200`. The browser clock starts at the real time
  and can be moved forward; the browser holds back the status response until the case releases it.
- When the browser (1) opens `/map/dev-ejemplo-1` and the status response is released; (2) moves its clock
  forward 121 s without reloading; (3) uses the previous-day control of the map; (4) opens
  `/map/dev-ejemplo-2`.
- Then (1) while held, a loading indication for the status is visible; after release, next to the map and
  without any click: "72 %", "sin cargar", "Datos móviles", "-90 dBm", "hace menos de 1 min"; neither
  "90 %" nor "WiFi" appears. (2) The text is "hace 2 min"; the browser made exactly one request to
  `/status/dev-ejemplo-1`. (3) The status texts are the same as in (2). (4) A message says the device has
  never reported; no "%", no network type, no dBm and no "hace …" text is visible.

### TC-002: After a batch, status has the reception time and the sample with the highest `ts`

- Covers: FR-STATUS-001, 002, 003, 009; UC-STATUS-002, UC-STATUS-003. Level: integration.
- Given `dev-ejemplo-1` enrolled with `FP_1`.
- When `POST /telemetry/dev-ejemplo-1` with `FP_1` and the batch `{fixes: [F1], samples: [S_NEW, S_OLD]}`
  (bracketed), then `GET /status/dev-ejemplo-1` on the panel.
- Then the POST is `200`; the GET is `200` with `content-type` `application/json`; the status body has
  exact keys `{last_contact, sample}`; `last_contact` is the reception of the POST; `sample` equals
  `{"ts": 1700000060000, "battery": {"level": 72, "charging": false}, "network": {"type": "mobile",
  "signal": -90}}` as JSON, with exact keys `{ts, battery, network}`, `battery` exact keys
  `{level, charging}`, `network` exact keys `{type, signal}`; there is no `id` key.
- Corner cases: the batch lists the newer sample first (list order differs from `ts` order).

### TC-003: An older sample received later does not change `sample` but advances `last_contact`

- Covers: FR-STATUS-003, 009; UC-STATUS-003 A2. Level: integration.
- Given `dev-ejemplo-1` with `FP_1`; request R1 with `{samples: [S_NEW]}` accepted.
- When request R2 with `{samples: [S_OLD]}` is sent (bracketed, after R1's `after`), then
  `GET /status/dev-ejemplo-1`.
- Then R2 is `200`; `sample` is still level 72, not charging, `mobile`, -90, `ts` 1700000060000;
  `last_contact` is the reception of R2 (greater than R1's `after`).

### TC-004: Equal `ts`: the last stored sample wins; a resent `id` does not count as new

- Covers: FR-STATUS-003; UC-STATUS-002 A4. Level: integration.
- Given `dev-ejemplo-1` with `FP_1`. Accepted in this order, each in its own request:
  `{"id": "sample-a", "ts": 1700000100000, "battery": {"level": 40, "charging": false}, "network":
  {"type": "wifi", "signal": -60}}`; then `{"id": "sample-b", "ts": 1700000100000, "battery": {"level": 41,
  "charging": true}, "network": {"type": "mobile", "signal": -70}}`; then `sample-a` again with
  `ts` 1700000100000 and level 99, `wifi`, -40.
- When `GET /status/dev-ejemplo-1`.
- Then `sample` is `ts` 1700000100000, level 41, charging `true`, `mobile`, -70 (neither 40 nor 99).

### TC-005: Sample without signal, network `none`, and boundary values

- Covers: FR-STATUS-003; UC-STATUS-002 A3. Level: integration.
- Given `dev-ejemplo-1` with `FP_1`, a fresh database per row, and one accepted sample:

  | Row | `battery` | `network` sent | Expected `network` |
  | --- | --- | --- | --- |
  | a | `{"level": 0, "charging": false}` | `{"type": "mobile"}` | `{"type": "mobile"}` |
  | b | `{"level": 100, "charging": true}` | `{"type": "none"}` | `{"type": "none"}` |
  | c | `{"level": 55, "charging": false}` | `{"type": "wifi", "signal": 0}` | `{"type": "wifi", "signal": 0}` |
  | d | `{"level": 55, "charging": false}` | `{"type": "wifi", "signal": -150}` | `{"type": "wifi", "signal": -150}` |

- When `GET /status/dev-ejemplo-1`.
- Then `battery` equals the row's value and `network` equals the expected value as JSON; in rows a and b
  `network` has exact keys `{type}` (no `signal` key, not `"signal": null`).

### TC-006: Never-reported device and device with only fixes

- Covers: FR-STATUS-001, 002, 003; UC-STATUS-002 A1, A2. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`) and `dev-ejemplo-2` (`FP_2`) enrolled; only `dev-ejemplo-1` sends a
  request (bracketed) with `{fixes: [F1]}` and no samples.
- When `GET /status/dev-ejemplo-2`, then `GET /status/dev-ejemplo-1`.
- Then the first is `200` with a body equal to `{"last_contact": null, "sample": null}` as JSON (both keys
  present); the second is `200` with `last_contact` the reception of the request and `"sample": null`.
- Corner cases: empty database except the enrolment (no fixes, no samples, no contact at all).

### TC-007: A revoked device returns its status

- Covers: FR-STATUS-001, 002, 003; UC-STATUS-002 A5. Level: integration.
- Given `dev-ejemplo-1` with `FP_1`, a request with `{samples: [S_NEW]}` accepted (bracketed), then
  `dev-ejemplo-1` revoked; `dev-ejemplo-2` enrolled with `FP_2`, never reported, then revoked.
- When `GET /status/dev-ejemplo-1` and `GET /status/dev-ejemplo-2`.
- Then both are `200`: the first with `last_contact` the reception of the request and `sample` level 72,
  `mobile`, -90; the second equal to `{"last_contact": null, "sample": null}`.

### TC-008: The status contains only the route device's data

- Covers: FR-STATUS-004; UC-STATUS-002. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`) with request R1 `{samples: [S_OLD]}` accepted; then `dev-ejemplo-2`
  (`FP_2`) with request R2 (after R1's `after`) `{samples: [{"id": "sample-0001", "ts": 1700000999000,
  "battery": {"level": 11, "charging": false}, "network": {"type": "none"}}]}` accepted.
- When `GET /status/dev-ejemplo-1`, then `GET /status/dev-ejemplo-2`.
- Then `dev-ejemplo-1` has `last_contact` the reception of R1 and `sample` level 90, charging, `wifi`, -50,
  `ts` 1700000000000, even though `dev-ejemplo-2`'s sample has a higher `ts` and a later contact;
  `dev-ejemplo-2` has `last_contact` the reception of R2 and `sample` level 11, `none`.
- Corner cases: the same sample `id` on two devices.

### TC-009: Unknown device is 404

- Covers: FR-STATUS-005; UC-STATUS-002 E1. Level: integration.
- Given an empty database, and in a second run `dev-ejemplo-1` enrolled and reported.
- When `GET /status/dev-no-existe`.
- Then `404` in both runs, and the body contains no `last_contact` or `sample`.

### TC-010: Database failure is 503

- Covers: FR-STATUS-006; UC-STATUS-002 E2. Level: integration.
- Given `dev-ejemplo-1` enrolled and reported, then the pool closed.
- When `GET /status/dev-ejemplo-1` on the panel router.
- Then `503`.

### TC-011: The fingerprint header is ignored on the panel

- Covers: FR-STATUS-007; UC-STATUS-002 A6. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`) reported with S_NEW; `dev-ejemplo-2` (`FP_2`) enrolled, never reported.
- When each of `GET /status/dev-ejemplo-1`, `GET /status/dev-ejemplo-2` and `GET /status/dev-no-existe` is
  sent without the header and with `x-client-cert-sha256` set to `FP_1`, `FP_2` and `FP_UNKNOWN`.
- Then for each route the four responses have the same status (`200`, `200`, `404`) and the same body
  bytes.

### TC-012: Querying the status changes no data

- Covers: FR-STATUS-008; UC-STATUS-001, UC-STATUS-002. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`) with the batch `{fixes: [F1], samples: [S_OLD, S_NEW]}` accepted.
- When `GET /status/dev-ejemplo-1` is sent three times, plus `GET /status/dev-no-existe`.
- Then the three `200` bodies are byte-identical; `GET /locations/dev-ejemplo-1?from=0&to=1800000000000`
  returns exactly the one fix F1; `GET /status/dev-no-existe` is still `404`; a following
  `POST /telemetry/dev-ejemplo-1` with `FP_1` and a new sample is `200` (device and fingerprint unchanged).

### TC-013: A rejected telemetry request changes no last contact

- Covers: FR-STATUS-009; UC-STATUS-003 E1. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`) with S_NEW accepted, its status body `B1`; `dev-ejemplo-2` (`FP_2`)
  enrolled and never reported; `dev-ejemplo-2` is then revoked in a separate run.
- When, each after the previous one's response, `POST /telemetry/dev-ejemplo-1` with: no header; `FP_UNKNOWN`;
  `FP_2`; `FP_1` and a body that is not JSON; `FP_1` and `{}`; `FP_1` and a fix with `lat` 91 plus a valid
  sample `{"id": "sample-x", "ts": 1800000000000, …}`. Also `POST /telemetry/dev-ejemplo-2` with `FP_1`;
  `POST /telemetry/dev-no-existe` with `FP_1`; `POST /telemetry/dev-ejemplo-2` with `FP_2` while revoked;
  and `POST /telemetry/dev-ejemplo-1` with `FP_1` and a valid batch sent to the panel router.
- Then the responses are `401` (header cases and the revoked device), `400` (body cases) and `404` (panel);
  afterwards the status body of `dev-ejemplo-1` is byte-identical to `B1` and that of `dev-ejemplo-2` is
  `{"last_contact": null, "sample": null}`.

### TC-014: A resent batch advances the last contact

- Covers: FR-STATUS-009; UC-STATUS-003 A1. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`); request R1 with `{fixes: [F1], samples: [S_OLD, S_NEW]}` accepted
  (bracketed).
- When the identical batch is sent again as R2 (bracketed, after R1's `after`), then
  `GET /status/dev-ejemplo-1`.
- Then R2 is `200`; `last_contact` is the reception of R2 (greater than R1's `after`); `sample` is still
  level 72, `mobile`, -90, `ts` 1700000060000.
- Corner cases: repeated action three times; `last_contact` is the reception of the third.

### TC-015: Concurrent accepted requests

- Covers: FR-STATUS-003, 009; UC-STATUS-003. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`).
- When two requests are sent at the same time, one with `{samples: [S_OLD]}` and one with
  `{samples: [S_NEW]}`, both bracketed, then `GET /status/dev-ejemplo-1`.
- Then both are `200`; `last_contact` is between the earliest `before` and the latest `after`; `sample` is
  level 72, `mobile`, -90.

### TC-016: The last contact survives deleting every fix

- Covers: FR-STATUS-010; UC-STATUS-003 A3. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`) with `{fixes: [F1, a second fix "fix-0002" ts 1700000040000]}` accepted;
  its status body `B1`. Every fix of `dev-ejemplo-1` is then deleted through the pool (no route deletes
  fixes; this setup step is the only side channel).
- When `GET /locations/dev-ejemplo-1?from=0&to=1800000000000`, then `GET /status/dev-ejemplo-1`.
- Then the first returns `{"fixes": []}`; the status body is byte-identical to `B1` (same `last_contact`,
  `"sample": null`).
- Corner cases: the same with samples also sent: `sample` stays as before.

### TC-017: The status route does not exist on the device API

- Covers: FR-STATUS-022; UC-STATUS-002 E3. Level: integration.
- Given `dev-ejemplo-1` (`FP_1`) reported with S_NEW.
- When on the device router `GET /status/dev-ejemplo-1` without the header and with
  `x-client-cert-sha256: FP_1`, and `GET /status/dev-no-existe` with `FP_1`.
- Then every response is `404`, and no body contains `last_contact` or `72`.

### TC-018: Battery and network texts for every network type

- Covers: FR-STATUS-011, 012, 013; UC-STATUS-001 A1, A2, A3, A4. Level: e2e (browser).
- Given the real server, `dev-ejemplo-1` (`FP_1`) and, per row, a fresh database with one accepted sample;
  L-clock with Δ = 10 s.

  | Row | `battery` | `network` | Visible texts | Not visible |
  | --- | --- | --- | --- | --- |
  | a | 90, charging | `wifi`, -50 | "90 %", "cargando", "WiFi", "-50 dBm" | "sin cargar", "señal desconocida" |
  | b | 72, not charging | `mobile`, -90 | "72 %", "sin cargar", "Datos móviles", "-90 dBm" | "señal desconocida" |
  | c | 0, not charging | `mobile`, no signal | "0 %", "Datos móviles", "señal desconocida" | "dBm" |
  | d | 100, charging | `wifi`, no signal | "100 %", "cargando", "WiFi", "señal desconocida" | "dBm" |
  | e | 15, not charging | `none` | "15 %", "Sin red" | "dBm", "señal desconocida" |
  | f | 50, not charging | `wifi`, 0 | "WiFi", "0 dBm" | "señal desconocida" |

- When the browser opens `/map/dev-ejemplo-1` and the status load finishes, without any click.
- Then each row's texts are visible in the status block next to the map, its forbidden texts are not, and
  "hace menos de 1 min" is visible.

### TC-019: "Última vez visto" rounding and thresholds

- Covers: FR-STATUS-014; UC-STATUS-001 A4, A5, A6. Level: e2e (browser).
- Given the real server and `dev-ejemplo-1` (`FP_1`) with one accepted sample (`none` in row "3 h",
  `mobile` -90 otherwise); L-clock with each Δ below, one page load per row.

  | Δ (ms) | Expected text |
  | --- | --- |
  | 0 | "hace menos de 1 min" |
  | 59 999 | "hace menos de 1 min" |
  | 60 000 | "hace 1 min" |
  | 119 999 | "hace 1 min" |
  | 3 599 999 | "hace 59 min" |
  | 3 600 000 | "hace 1 h" |
  | 10 800 000 (with `none`) | "hace 3 h", and "Sin red" |
  | 86 399 999 | "hace 23 h" |
  | 86 400 000 | "hace 1 d" |
  | 864 000 000 | "hace 10 d" |
  | -60 000 (browser behind the server) | "hace menos de 1 min" |

- When the browser opens `/map/dev-ejemplo-1` and the status load finishes.
- Then exactly the expected text is shown as "última vez visto" (for 119 999, not "hace 2 min"; for
  86 399 999, not "hace 1 d").

### TC-020: Elapsed time updates without asking the server again

- Covers: FR-STATUS-015; UC-STATUS-001 (step 5). Level: e2e (browser).
- Given the real server, `dev-ejemplo-1` (`FP_1`) reported with S_NEW; L-clock with Δ = 30 s; the browser
  counts requests to `/status/dev-ejemplo-1`.
- When the page is opened and loaded, then the browser clock is moved forward 60 s (Δ = 90 s), then a
  further 3 600 s (Δ = 3 690 s), without reloading.
- Then the text is "hace menos de 1 min", then "hace 1 min", then "hace 1 h"; exactly one status request
  was made.

### TC-021: A never-reported device shows the "never reported" message

- Covers: FR-STATUS-016; UC-STATUS-001 A7. Level: e2e (browser).
- Given the real server; `dev-ejemplo-2` (`FP_2`) enrolled, never reported; `dev-ejemplo-1` reported with
  S_NEW (so data exists for another device).
- When the browser opens `/map/dev-ejemplo-2` and the status load finishes.
- Then a message says the device has never reported; no "%", "cargando", "sin cargar", network type,
  "dBm" or "hace …" text is visible; it is not the error message nor the "no battery or network data"
  message.

### TC-022: Contact without samples shows last seen and "no battery or network data"

- Covers: FR-STATUS-017; UC-STATUS-001 A8. Level: e2e (browser).
- Given the real server, `dev-ejemplo-1` (`FP_1`) with only `{fixes: [F1]}` accepted; L-clock with
  Δ = 300 000 ms.
- When the browser opens `/map/dev-ejemplo-1`.
- Then "hace 5 min" is visible, and a message says there is no battery or network data; no "%", network
  type or "dBm" is visible; it is not the "never reported" message.

### TC-023: Changing day does not change the status

- Covers: FR-STATUS-018; UC-STATUS-001 (step 6). Level: e2e (browser).
- Given the real server, `dev-ejemplo-1` (`FP_1`) reported with S_NEW; L-clock with Δ = 300 000 ms; the
  page opened and its status shown ("72 %", "sin cargar", "Datos móviles", "-90 dBm", "hace 5 min").
- When a new sample (level 15, not charging, `none`, `ts` 1700000999000) is accepted for `dev-ejemplo-1`,
  then the previous-day control is used twice, a date is picked, and the next-day control is used.
- Then after each day change the status block still shows exactly "72 %", "sin cargar", "Datos móviles",
  "-90 dBm", "hace 5 min" and never "15 %" or "Sin red"; no further status request was made.

### TC-024: The page shows that the status is loading

- Covers: FR-STATUS-019; UC-STATUS-001 (step 3). Level: e2e (browser).
- Given the real server, `dev-ejemplo-1` reported with S_NEW; the browser holds back the status response.
- When the page is opened, then the response is released.
- Then while held, a loading indication for the status is visible and no "%", network type or "hace …"
  text is; after release the indication is gone and "72 %" is visible.
- Corner cases: the status response is held while the fixes response is released: the map's trace is shown
  and the status still shows that it is loading.

### TC-025: Status load failure shows an error and the map keeps working

- Covers: FR-STATUS-020; UC-STATUS-001 E1. Level: e2e (browser).
- Given the real server; `dev-ejemplo-1` reported with a fix on the browser's day (browser clock fixed at
  2026-11-18 12:00:00 Europe/Madrid; fix `ts` 1794993330000, `0.0030, 0.0010`, `acc` 25) and S_NEW. The
  browser answers the status request with `503` (run 1), with `500` (run 2), or fails it at network level
  (run 3).
- When the browser opens `/map/dev-ejemplo-1` and the loads finish.
- Then an error message says the status could not be loaded; no "%", network type, "dBm" or "hace …" text
  is visible; it is not the "never reported" message; the map shows the marker at `0.0030, 0.0010` with
  `10:15:30`, and the previous-day control still works.

### TC-026: Unknown device shows the unknown-device message and no status

- Covers: FR-STATUS-021; UC-STATUS-001 E2. Level: e2e (browser).
- Given the real server with `dev-ejemplo-1` reported (S_NEW).
- When the browser opens `/map/dev-no-existe` and the loads finish.
- Then the unknown-device message of FR-MAP-020 is visible; no battery, network or "hace …" text, no
  "never reported" message, no status error message and no status loading indication remains.

### TC-027: Status visible next to the map on a narrow screen

- Covers: FR-STATUS-011; UC-STATUS-001. Level: e2e (browser).
- Given the real server, `dev-ejemplo-1` reported with S_NEW; L-clock with Δ = 10 s; viewport 360 × 640,
  and a second run at 1280 × 800.
- When the browser opens `/map/dev-ejemplo-1`, with no click or key press.
- Then in both runs the map and the texts "72 %", "sin cargar", "Datos móviles", "-90 dBm" and "hace menos
  de 1 min" are visible on the same page without horizontal scrolling; the status texts are not inside a
  collapsed or hidden element.

### TC-028: README documents `GET /status/{device}`

- Covers: FR-STATUS-023; UC-STATUS-002. Level: inspection (review).
- Given `server/README.md` after the change.
- When it is read.
- Then it documents `GET /status/{device}` on the panel listener only; the response format with
  `last_contact` and `sample` (`ts`, `battery.level`, `battery.charging`, `network.type`, optional
  `network.signal`) in milliseconds; that `last_contact` is `null` when the device never reported and
  `sample` is `null` when it has no samples; `200`, `404` and `503` each with its cause; examples use
  obviously fake ids and values (no real place, fingerprint or hostname).

## Coverage

| FR | Cases |
| --- | --- |
| FR-STATUS-001 | TC-002, TC-006, TC-007 |
| FR-STATUS-002 | TC-002, TC-006, TC-007 |
| FR-STATUS-003 | TC-002, TC-003, TC-004, TC-005, TC-006, TC-007, TC-015 |
| FR-STATUS-004 | TC-008 |
| FR-STATUS-005 | TC-009 |
| FR-STATUS-006 | TC-010 |
| FR-STATUS-007 | TC-011 |
| FR-STATUS-008 | TC-012 |
| FR-STATUS-009 | TC-001, TC-002, TC-003, TC-013, TC-014, TC-015 |
| FR-STATUS-010 | TC-016 |
| FR-STATUS-011 | TC-001, TC-018, TC-027 |
| FR-STATUS-012 | TC-001, TC-018 |
| FR-STATUS-013 | TC-001, TC-018 |
| FR-STATUS-014 | TC-001, TC-019 |
| FR-STATUS-015 | TC-001, TC-020 |
| FR-STATUS-016 | TC-001, TC-021 |
| FR-STATUS-017 | TC-022 |
| FR-STATUS-018 | TC-001, TC-023 |
| FR-STATUS-019 | TC-001, TC-024 |
| FR-STATUS-020 | TC-025 |
| FR-STATUS-021 | TC-026 |
| FR-STATUS-022 | TC-017 |
| FR-STATUS-023 | TC-028 |

## Notes for later stages

- #12 (enrolment, `POST /telemetry/{device}`, last contact), #13 (batch with samples) and #14 (map page,
  `GET /locations/{device}`) are not merged into `main`. Every case uses their interfaces; the tests stage
  needs them in the base branch, as the #14 tests stage did.
- The server clock is not fixed: integration cases prove the reception time with the reception bracket.
  If the technical specification adds a clock seam, the bracket may be replaced by an exact literal.
- The browser cases are the only proof of FR-STATUS-011 to 021. The verify stage only has `curl`, so it
  cannot replace them.

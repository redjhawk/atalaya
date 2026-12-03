# Test cases: issue #86, tracking state in the panel

Specification: `docs/specifications/tracking-status/functional.md` (FR-TRKSTATUS-001…021, new). It extends
FR-STATUS-003 (`sample.tracking`), FR-STATUS-011 (line «Rastreo: …») and the batch input rules of
`FR-TELEMETRY-BATCH`. Use cases: UC-TRKSTATUS-001…006 (new).

Earlier catalogues hold up to TC-250. This change adds TC-251 onwards.

## Levels and boundaries

- **Server integration**: `server/tests/`, in process, the real device router (`POST /telemetry/{device}`, identity by
  the fingerprint header) and the real panel router (`GET /status/{device}`) over a temporary SQLite database. Nothing
  is faked.
- **Server browser (end-to-end)**: `server/tests/` with the existing `browser` harness (as `status_browser.rs`): the
  real server binary on loopback ports, a real headless browser in the `Europe/Madrid` time zone, telemetry only through
  `POST /telemetry/{device}` on the device listener, the page opened at `GET /map/{device}` on the panel listener.
- **Locator integration (JVM)**: `apps/locator/app/src/test/`, as in the #83 and #85 catalogues (`TrackingHarness`):
  the location service core with the real tracker, offline queue, sender, device id store over a temporary directory,
  a real OkHttp client and the local test server (`MockWebServer`, echo `200` unless said otherwise). Faked boundaries,
  and only these: battery, location permission, activity recognition, tracking location provider, one-shot location
  source, connectivity, notification surface, log sink, clock and virtual time. Nothing sleeps.
- **Review**: READMEs and test sources, checked by reading the files (server READMEs are also checked by an integration
  test, as `status_readme.rs` does).

## Example values (all fake)

- Device `dev-ejemplo-1` enrolled with fingerprint `FP_A` (64 × `a`); `dev-ejemplo-2` with `FP_B` (64 × `b`).
- Base sample `S(id, ts)` = `{ "id": id, "ts": ts, "battery": { "level": 12, "charging": false }, "network": { "type":
  "mobile" } }`. `S(id, ts) + T` is that sample with `"tracking": T`.
- Tracking values: `MOV` = `{ "state": "moving" }`; `STILL` = `{ "state": "still", "since": 1700000300000 }`; `RED` =
  `{ "state": "reduced" }`; `NOP` = `{ "state": "no_permission" }`.
- Browser times (`Europe/Madrid`): `SINCE_1005` = 1699952700000 (2023-11-14 10:05 CET); `SINCE_0930` = 1699950600000
  (09:30 CET); `SINCE_0007` = 1699916820000 (00:07 CET); `SINCE_SUMMER` = 1688198700000 (2023-07-01 10:05 CEST).
- Locator: `T0` = 1000000000000 ms; 1 min = 60000 ms. Battery `B(n, unplugged)` / `B(n, charging)` as in #85; every
  locator case starts at `B(72, unplugged)`, with permissions, recognition, network and Google Play services unless its
  Given says otherwise. "A sample" means a JSON object in the `samples` list of a batch the test server received.
- Texts: `L_MOV` = «Rastreo: en movimiento»; `L_STILL(hh:mm)` = «Rastreo: parado desde hh:mm»; `L_RED` = «Rastreo:
  reducido (batería baja)»; `L_NOP` = «Rastreo: sin permiso de ubicación».

## Server: batch intake

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-251 | FR-TRKSTATUS-001, FR-STATUS-003, FR-TRKSTATUS-017; UC-TRKSTATUS-001 A2, UC-TRKSTATUS-002 A3 | Integration | **Given** `dev-ejemplo-1` with no data. **When** it posts a batch with `S("sample-0001", 1700000000000)` (no `tracking`) and then the panel asks `GET /status/dev-ejemplo-1`. **Then** the post gets `200` with body `{"fixes":[],"samples":["sample-0001"]}` (the pre-change body); `sample` is exactly `{"ts":1700000000000,"battery":{"level":12,"charging":false},"network":{"type":"mobile"}}`, with no `tracking` key. | Old locator; absent field |
| TC-252 | FR-TRKSTATUS-002, FR-TRKSTATUS-005, FR-STATUS-003, FR-TRKSTATUS-017; UC-TRKSTATUS-001 main, UC-TRKSTATUS-002 main | Integration | **Given** `dev-ejemplo-1` with no data. **When** it posts `S("sample-0003", 1700000900000) + RED` and the panel asks `GET /status/dev-ejemplo-1`. **Then** the post gets `200` with `samples` = `["sample-0003"]`; `sample` is exactly `{"ts":1700000900000,"battery":{"level":12,"charging":false},"network":{"type":"mobile"},"tracking":{"state":"reduced"}}`; `last_contact` is present as before. | Feature path step 1–2 |
| TC-253 | FR-TRKSTATUS-002, FR-TRKSTATUS-005, FR-TRKSTATUS-017; UC-TRKSTATUS-001 A1, UC-TRKSTATUS-002 A1 | Integration | **Given** `dev-ejemplo-1` with no data. **When** it posts `S("sample-0002", 1700000600000) + STILL` and the panel asks for its status. **Then** `200`; `sample.tracking` is exactly `{"state":"still","since":1700000300000}`. | `since` round-trips unchanged |
| TC-254 | FR-TRKSTATUS-002, FR-TRKSTATUS-005, FR-TRKSTATUS-017; UC-TRKSTATUS-002 A2 | Integration | **Given** `dev-ejemplo-1` and `dev-ejemplo-2` with no data. **When** `dev-ejemplo-1` posts `S("sample-0001", 1700000000000) + MOV` and `dev-ejemplo-2` posts `S("sample-0001", 1700000000000) + NOP`, and the panel asks the status of each. **Then** `dev-ejemplo-1` has `sample.tracking` exactly `{"state":"moving"}` and `dev-ejemplo-2` exactly `{"state":"no_permission"}`; neither has a `since` key. | Same sample id on two devices; no cross-device leak (FR-STATUS-004) |
| TC-255 | FR-TRKSTATUS-002, FR-TRKSTATUS-005; UC-TRKSTATUS-001 A3 | Integration | **Given** `dev-ejemplo-1` with no data. **When** it posts `S("sample-0001", 1700000000000)` with `"tracking": {"state":"moving","extra":1}`. **Then** `200`; `sample.tracking` is exactly `{"state":"moving"}`. | Unknown field inside `tracking` |
| TC-256 | FR-TRKSTATUS-003, FR-TRKSTATUS-017; UC-TRKSTATUS-001 E1 | Integration | **Given** `dev-ejemplo-1` already has `S("sample-0001", 1700000000000) + MOV` stored. **When** it posts, one batch per row, a batch with a valid fix `fix-0009`, a valid `S("sample-0008", 1700000100000)` at position 0 and at position 1 `S("sample-0009", 1700000200000)` with `tracking` = each of: `"moving"` (a string); `[]`; `{}`; `{"state":"paused"}`; `{"state":"MOVING"}`; `{"state":null}`; `{"state":"still"}`; `{"state":"still","since":0}`; `{"state":"still","since":-5}`; `{"state":"still","since":1.5}`; `{"state":"still","since":"1700000300000"}`; `{"state":"moving","since":1700000300000}`; `{"state":"reduced","since":1700000300000}`; `{"state":"no_permission","since":1700000300000}`. **Then** every response is `400` with a text that contains `samples[1].tracking` (`samples[1].tracking.state` for the `state` rows, `samples[1].tracking.since` for the `since` rows); afterwards `GET /status/dev-ejemplo-1` still returns `sample` with `ts` 1700000000000 and `tracking` `{"state":"moving"}`, `last_contact` is unchanged and `fix-0009` is not in `GET /locations` of that day. Re-posting the same body gives the same `400` and text (FR-TELEMETRY-BATCH-016). | Wrong type, empty object, unknown state, case, null, missing/zero/negative/fractional/string `since`, `since` on each non-still state; atomic rejection; repeated request |
| TC-257 | FR-TRKSTATUS-004, FR-TRKSTATUS-017; UC-TRKSTATUS-001 A4 | Integration | **Given** `dev-ejemplo-1` posted `S("sample-0003", 1700000900000) + RED` and got `200`. **When** it re-posts `S("sample-0003", 1700000900000) + MOV`, then `S("sample-0003", 1700000900000)` without `tracking`. **Then** both get `200` with `samples` = `["sample-0003"]`; `GET /status/dev-ejemplo-1` still returns `sample.tracking` = `{"state":"reduced"}`. | Resend with other state; resend with none |
| TC-258 | FR-TRKSTATUS-005, FR-TRKSTATUS-006, FR-TRKSTATUS-017; UC-TRKSTATUS-002 A4 | Integration | **Given** `dev-ejemplo-1` posted `S("sample-0001", 1700000000000) + RED`. **When** it posts `S("sample-0002", 1700000060000)` without `tracking` and the panel asks for its status. **Then** `sample.ts` is 1700000060000 and `sample` has no `tracking` key. **And** in a second device with the two samples posted in one batch in reverse order (the older with `RED`, listed second), the result is the same. | Older state not carried over; order in the batch |
| TC-259 | FR-TRKSTATUS-005, FR-TRKSTATUS-006; UC-TRKSTATUS-002 A5, E1 | Integration | **Given** `dev-ejemplo-1` posted only a fix, `dev-ejemplo-2` never reported. **When** the panel asks both statuses, `GET /status/dev-ejemplo-3` (not enrolled), and `GET /status/dev-ejemplo-1` on the device listener. **Then** `sample` is `null` for both (no `tracking` anywhere); `404`; `404`. | Empty results; wrong listener |

## Panel: status block of the map

All cases: browser in `Europe/Madrid`; the device posts the samples through the device listener before the page is
opened; the page is `GET /map/dev-ejemplo-1`.

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-260 | FR-TRKSTATUS-007, FR-STATUS-011; UC-TRKSTATUS-003 main | E2E (browser) | **Given** the last sample is `S("sample-0001", 1700000000000) + {"state":"still","since":SINCE_1005}`. **When** the page loads. **Then** the status block shows `12 %`, «Datos móviles» and the line `L_STILL(10:05)`, exactly once. | Acceptance 1 |
| TC-261 | FR-TRKSTATUS-007; UC-TRKSTATUS-003 A4 | E2E (browser) | **Given** last sample `still` with `since` = `SINCE_0930`, then (separate page load per value) `SINCE_0007`, then `SINCE_SUMMER`. **When** the page loads. **Then** the line is `L_STILL(09:30)`, `L_STILL(00:07)`, `L_STILL(10:05)` respectively. | Leading zeros in hour and minute; hour 00; summer time offset |
| TC-262 | FR-TRKSTATUS-007, FR-STATUS-011; UC-TRKSTATUS-003 A1–A3 | E2E (browser) | **Given** the last sample has `MOV`, then (new sample and page load each) `RED`, then `NOP`. **When** the page loads. **Then** the line is `L_MOV`, then `L_RED`, then `L_NOP`. | Acceptance 3; feature path step 3 (`L_RED`) |
| TC-263 | FR-TRKSTATUS-008; UC-TRKSTATUS-003 A5 | E2E (browser) | **Given** `S("sample-0001", 1700000000000) + RED`, then `S("sample-0002", 1700000060000)` without `tracking`. **When** the page loads. **Then** the block shows battery, network and «última vez visto», and no text containing «Rastreo». | Acceptance 2; older state ignored |
| TC-264 | FR-TRKSTATUS-008; UC-TRKSTATUS-003 A6, A8, E1 | E2E (browser) | **Given**, one at a time: a device with only a fix; a device that never reported; the status request held open (loading); the status request failing (as in `status_browser.rs`). **When** the page loads. **Then** the block shows «No hay datos de batería ni de red.», «El device no ha reportado nunca.», «Cargando estado…», «No se ha podido cargar el estado.» respectively, and in none of them any text containing «Rastreo». | Empty, never, loading, error |
| TC-265 | FR-TRKSTATUS-009; UC-TRKSTATUS-003 step 4, A7 | E2E (browser) | **Given** the page is loaded showing `L_MOV`. **When** the person changes the selected day, and the device then posts a newer sample with `RED` without reloading. **Then** the line is still `L_MOV`, and `GET /status` was requested only once. After a reload the line is `L_RED`. | No auto refresh; day change |

## Locator: tracking state in samples

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-266 | FR-TRKSTATUS-013, FR-TRKSTATUS-014, FR-TRKSTATUS-018 (1); UC-TRKSTATUS-004 steps 1–3, A1 | Integration (JVM) | **Given** `B(72, unplugged)`. **When** the service starts, once per start event (boot start, restart in a new process, shell command). **Then** by T0+60000 the test server has received exactly one sample, with `tracking` = `{"state":"moving"}`, `battery.level` 72 and a non-empty client `id`. **And** with `B(10, unplugged)` the start sample has `tracking` = `{"state":"reduced"}`. | Each start event; low battery at start |
| TC-267 | FR-TRKSTATUS-011, FR-TRKSTATUS-012, FR-TRKSTATUS-010, FR-TRKSTATUS-018 (2); UC-TRKSTATUS-004 steps 4–5 | Integration (JVM) | **Given** the service started at T0 (`moving` start sample received). **When** at T0+300000 recognition reports `STILL`; at T0+2400000 a fix command (`REQUEST_LOCATION`) runs, the device still quiet. **Then** by T0+360000 the server has a new sample with `tracking` = `{"state":"still","since":1000000300000}`; the fix command's report sample carries the same `tracking` `{"state":"still","since":1000000300000}`. No other sample arrives in between. | `since` stable during one stop; one-shot sample carries state |
| TC-268 | FR-TRKSTATUS-011, FR-TRKSTATUS-012; UC-TRKSTATUS-004 step 4 (no movement) | Integration (JVM) | **Given** the service started at T0 and recognition reports nothing and the provider gives no reading farther than 50 m. **When** virtual time runs to T0+690000. **Then** the server has exactly one `still` sample; its `since` equals the virtual time at which the fake provider recorded the stop-point request being opened, and lies in [1000000000000, 1000000630000]; it arrived at most 60000 ms after that time. | Stop by lack of movement, not `STILL` |
| TC-269 | FR-TRKSTATUS-012, FR-TRKSTATUS-011, FR-TRKSTATUS-018 (3); UC-TRKSTATUS-004 step 6, A5 | Integration (JVM) | **Given** quiet since T0+300000 (as TC-267). **When** at T0+3600000 recognition reports moving (`WALKING`); at T0+5400000 `STILL` again; separately, a run where at T0+3600000 a passive reading 55.6 m from the last point arrives instead. **Then** by T0+3660000 a sample with `{"state":"moving"}` arrives; by T0+5460000 a sample with `{"state":"still","since":1000005400000}` arrives (not 1000000300000). The passive-reading run also produces the `moving` sample by T0+3660000. | Both ways back to moving; new stop gets new `since` |
| TC-270 | FR-TRKSTATUS-010, FR-TRKSTATUS-012, FR-TRKSTATUS-018 (4); UC-TRKSTATUS-004 A2–A4 | Integration (JVM) | **Given** the service started at T0, moving. **When** at T0+60000 the battery reports `B(14, unplugged)`; at T0+300000 recognition reports `STILL`; at T0+600000 the battery reports `B(14, charging)`. **Then** by T0+120000 a sample with `{"state":"reduced"}` arrives; no sample arrives between T0+120000 and T0+600000; by T0+660000 a sample with `{"state":"still","since":1000000300000}` arrives. **And** in a run without the `STILL` report, the sample after charging is `{"state":"moving"}`. **And** entering reduced while already quiet produces `{"state":"reduced"}`, not `still`. | Still in reduced produces nothing; leaving reduced to still or moving; reduced beats still |
| TC-271 | FR-TRKSTATUS-010, FR-TRKSTATUS-012; UC-TRKSTATUS-004 A6 | Integration (JVM) | **Given** the service running, moving, `B(10, unplugged)` (reduced). **When** at T0+120000 the location permission fake reports it revoked; at T0+600000 granted again. **Then** by T0+180000 a sample with `{"state":"no_permission"}` arrives; by T0+660000 a sample with `{"state":"reduced"}` arrives. | Permission beats reduced; recovery |
| TC-272 | FR-TRKSTATUS-010, FR-TRKSTATUS-018 (5); UC-TRKSTATUS-005 | Integration (JVM) | **Given** no location permission and `B(10, unplugged)`. **When** the shell one-shot command of FR-FGSERVICE-005 runs. **Then** the report sample received by the server has `tracking` = `{"state":"no_permission"}` and `battery.level` 10. **And** with boot start or restart without permission, the server receives no batch (FR-FGSERVICE-018 unchanged). | Priority over low battery; no sample when the service cannot run |
| TC-273 | FR-TRKSTATUS-014, FR-TRKSTATUS-018 (6); UC-TRKSTATUS-004 A7, E1, UC-TRKSTATUS-005 E1 | Integration (JVM) | **Given** the service started at T0 with network (start sample delivered). **When** the network is lost; at T0+300000 `STILL`; at T0+900000 moving; at T0+1200000 the network comes back; then the server answers `503` once and `200` after. **Then** no batch is received while offline; after the network returns the server receives the `still` (`since` 1000000300000) and the `moving` samples, each with a distinct client `id` different from the start sample's; after confirmation the queue count is 0; across the `503` retry each `id` reaches the server's confirmed set exactly once. | Offline; server error; no duplicates |
| TC-274 | FR-TRKSTATUS-015, FR-TRKSTATUS-018 (7) | Integration (JVM) | **Given** the runs of TC-266…TC-273. **When** every batch received by the test server is checked. **Then** in every sample `tracking` is an object whose `state` is one of `moving`, `still`, `reduced`, `no_permission`; `since` is present only with `still` and is a positive integer. | Contract of every produced sample |
| TC-275 | FR-TRKSTATUS-015; UC-TRKSTATUS-004 step 7 | Integration (server) | **Given** literal sample bodies copied from the locator test server's captured batches in the shape `{"state":"still","since":1000000300000}` and `{"state":"no_permission"}`. **When** they are posted to the real device router. **Then** `200`. | Cross-component contract |
| TC-276 | FR-TRKSTATUS-016; UC-TRKSTATUS-004 step 7 | Integration (JVM) | **Given** the runs of TC-267, TC-270 and TC-272 with the log sink fake. **When** all log lines are collected. **Then** none contains `10.0`, `20.0`, `1.234567` or any reading's `lat`/`lon` text. | Logs naming the state are allowed |

## Tests, examples and documentation

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-277 | FR-TRKSTATUS-017, FR-TRKSTATUS-018; UC-TRKSTATUS-006 steps 2, 4 | Review | **Given** the change. **When** the server and locator test suites run. **Then** TC-251…TC-259 and TC-266…TC-276 exist and pass; the locator tests use virtual time only (no `Thread.sleep`, no real-time waits). | Real-time wait rejected (UC-TRKSTATUS-006 E2) |
| TC-278 | FR-TRKSTATUS-019; UC-TRKSTATUS-006 step 5 | Review | **Given** the new and changed test sources and README examples. **When** they are read. **Then** ids are `dev-ejemplo-*`, `sample-*`, `fix-*`; fingerprints are repeated letters; coordinates are the fake values above; no real host, token or location. | Secret scanning gate also passes |
| TC-279 | FR-TRKSTATUS-020; UC-TRKSTATUS-006 step 1 | Integration (server README test) + Review | **Given** `server/README.md`. **When** it is read. **Then** it documents the optional sample field `tracking` with the values `moving`, `still`, `reduced`, `no_permission`, `since` (only with `still`) and that `GET /status/{device}` returns `tracking` in `sample` when the last sample carried it. | Field optional |
| TC-280 | FR-TRKSTATUS-021; UC-TRKSTATUS-006 steps 3, 6 | Review | **Given** `apps/locator/README.md`. **When** it is read. **Then** it describes the four values, the priority `no_permission` > `reduced` > `still`/`moving`, that a sample is produced at service start and at each state change, and the manual checklist items: still → «Rastreo: parado desde HH:MM»; walking → «Rastreo: en movimiento»; `dumpsys battery set level 10`, `dumpsys battery unplug` → «Rastreo: reducido (batería baja)» then `dumpsys battery reset`; revoked permission plus the FR-FGSERVICE-005 command → «Rastreo: sin permiso de ubicación». | Manual end-to-end on the reference device |

## Coverage

| Requirement | Test cases |
| --- | --- |
| FR-STATUS-003 | TC-251, TC-252 |
| FR-STATUS-011 | TC-260, TC-262 |
| FR-TRKSTATUS-001 | TC-251 |
| FR-TRKSTATUS-002 | TC-252, TC-253, TC-254, TC-255 |
| FR-TRKSTATUS-003 | TC-256 |
| FR-TRKSTATUS-004 | TC-257 |
| FR-TRKSTATUS-005 | TC-252, TC-253, TC-254, TC-255, TC-258, TC-259 |
| FR-TRKSTATUS-006 | TC-258, TC-259 |
| FR-TRKSTATUS-007 | TC-260, TC-261, TC-262 |
| FR-TRKSTATUS-008 | TC-263, TC-264 |
| FR-TRKSTATUS-009 | TC-265 |
| FR-TRKSTATUS-010 | TC-267, TC-270, TC-271, TC-272 |
| FR-TRKSTATUS-011 | TC-267, TC-268, TC-269, TC-270 |
| FR-TRKSTATUS-012 | TC-267, TC-268, TC-269, TC-270, TC-271 |
| FR-TRKSTATUS-013 | TC-266 |
| FR-TRKSTATUS-014 | TC-266, TC-273 |
| FR-TRKSTATUS-015 | TC-274, TC-275 |
| FR-TRKSTATUS-016 | TC-276 |
| FR-TRKSTATUS-017 | TC-251…TC-259, TC-277 |
| FR-TRKSTATUS-018 | TC-266…TC-274, TC-277 |
| FR-TRKSTATUS-019 | TC-278 |
| FR-TRKSTATUS-020 | TC-279 |
| FR-TRKSTATUS-021 | TC-280 |

User flows with an integration or end-to-end case: send state (TC-252), query by route (TC-252…TC-259), see it on the
map (TC-260…TC-265), report at start and on change (TC-266…TC-273), no permission (TC-272), verification (TC-279,
TC-280).

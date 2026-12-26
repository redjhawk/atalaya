# Test cases: ciclo del modo antirrobo (issue #145)

Component: `server`. Level "integration" = both routers in process, real SQLite in a temporary file, real handlers,
server clock controlled by the test. Fake data only: device ids `dev-a` / `dev-b`, fingerprints `AA:BB:...:01` style
examples, times such as `T0 = 1700000000000` ms. `H = 3 600 000` ms. "Panel" = panel router (8081); "Device API" =
device router (8080). The enrolled device `dev-a` has fingerprint `fp-a`, `dev-b` has `fp-b`.

## Activate

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-001 | FR-001, UC-001 | integration | Given `dev-a` without activations, clock T0. When panel POST activate. Then `201`, body has exactly the 6 fields: `started_at` 1700000000000, `ends_at` 1700003600000, `ended_at` null, `end_reason` null, one event `{ACTIVATED, panel, 1700000000000}`. | Exact key set; event has exactly `type`,`by`,`at`. |
| TC-002 | FR-002, UC-001 | integration | Given an active activation id N at T0. When clock T0+300000 and POST activate again. Then `200`, same `id`, `ends_at` 1700003600000, one event only; history still has one activation. | Repeat action; no new event. |
| TC-003 | FR-003, UC-001 | integration | Given an activation closed by deactivation (and, separately, closed by expiry). When POST activate. Then `201` with an `id` different from the closed one; the closed one in history is unchanged (`end_reason` intact, events intact). | Both closing causes. |
| TC-004 | FR-001, FR-002, FR-003 | integration | Given a body of arbitrary JSON / garbage and a fingerprint header present, absent, wrong; also `dev-a` revoked and `dev-a` enrolled without fingerprint. When POST activate on a fresh device each time. Then the status and body are identical in every variant (`201` with same shape). | Body ignored; header ignored; revoked / no-fingerprint device accepted. |
| TC-005 | FR-021, UC-001 | integration | Given no device `ghost`. When panel POST activate. Then `404`, and no row created (device list and `GET history` for `dev-a` unchanged). | Nothing created. |

## Renew

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-006 | FR-004, UC-002 | integration | Given activation at T0. When clock T0+600000 and POST renew. Then `200`, same `id`, `ends_at` 1700004200000 (not T0+2H), events `[ACTIVATED@T0, RENEWED panel @1700000600000]`. | Counted from renewal, not previous end. |
| TC-007 | FR-005, UC-002 | integration | Given an active activation. When renewing 5 times, each 10 min after the previous. Then each `200`, the history has 5 `RENEWED` events in order, and `ends_at` equals the last renewal time + H. | Repeated action; no cap. |
| TC-008 | FR-006, UC-002 | integration | Given (a) never activated, (b) deactivated, (c) clock exactly at `ends_at`, (d) clock past `ends_at` before the expiry job ran. When POST renew. Then each `409` with text containing "no active activation" wording (the spec's Spanish text: no hay activación vigente); history unchanged, no new activation, expired one not reopened. | Boundary instant `ends_at` is not vigente; four starting states. |
| TC-009 | FR-012, UC-002 | integration | Given activation ends at T0+H. When renew at T0+H-1 ms, then clock advances past T0+H and the expiry job runs. Then the activation is still active until T0+2H-1, no `EXPIRED` event at T0+H, and `GET /anti-theft/dev-a` returns it. | Renewal one ms before end. |
| TC-010 | FR-021, UC-002 | integration | Given unknown device. When POST renew. Then `404`. | |

## Deactivate

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-011 | FR-007, UC-003 | integration | Given activation at T0 with `ends_at` T0+H. When clock T0+120000 and POST deactivate. Then `200`, `ended_at` 1700000120000, `end_reason` "DEACTIVATED", `ends_at` unchanged, last event `{DEACTIVATED, panel, 1700000120000}`. | `ends_at` not moved. |
| TC-012 | FR-008, UC-003 | integration | Given no vigente activation (never activated; already deactivated; expired). When POST deactivate. Then `409` with the "no hay activación vigente" text and history identical to before. | Repeat deactivate; three states. |
| TC-013 | FR-013, UC-003, UC-004 | integration | Given an activation that is deactivated, then time passes beyond its `ends_at` and the job runs; and another expired then deactivate/renew attempted. Then each activation has at most one closing event and none after it. | Both orders. |
| TC-014 | FR-021, UC-003 | integration | Given unknown device. When POST deactivate. Then `404`. | |

## Expiry

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-015 | FR-009, UC-004 | integration | Given activation at T0 and the clock moved to T0+H. When the expiry runs (and for the clock at T0+H-1 ms before it). Then at T0+H-1 still vigente; at T0+H the activation has `ended_at` 1700003600000, `end_reason` "EXPIRED", last event `{EXPIRED, server, 1700003600000}`; `GET /anti-theft/dev-a` gives `{"activation": null}`. | Instant exact; `at` = `ends_at`, not the clock reading. |
| TC-016 | FR-009, FR-010, UC-004 | integration | Given activation at T0, server background task running, clock jumped to T0+H+59000 and no request made. When waiting for the task tick (test-controlled time). Then reading the DB/history shows the `EXPIRED` event with `at` T0+H, having needed no request in between except the final read. | No request trigger; at most 1 minute. |
| TC-017 | FR-011, UC-004 | integration | Given an activation at T0, server stopped (router and background task dropped) and clock set to T0+5H, then a new server started on the same database file. When the first request is `GET history`. Then the activation is `EXPIRED`, `ended_at` and event `at` equal T0+H (1700003600000), not the restart time. | Restart across the end; ended not = boot time. |
| TC-018 | FR-009, UC-004 | integration | Given an activation expired. When the job runs again repeatedly. Then no second `EXPIRED` event. | Idempotence. |
| TC-019 | FR-031, UC-004 | integration | Given the expiry write fails (e.g. a trigger or a read-only/locked state injected into the temporary DB), clock past `ends_at`. When the job runs. Then stderr (captured) contains a line saying the expiry failed and the cause; the panel keeps answering (`GET /anti-theft/dev-a` `200` with `{"activation": null}`, device status `active` false); once the failure is removed the next tick (≤1 minute) records the `EXPIRED` with `at` = `ends_at`. | Process survives; retry; not shown vigente meanwhile. |
| TC-020 | FR-009, FR-022, UC-004 | integration | Given `dev-a` and `dev-b` both active, `dev-a` ends first. When the clock passes `dev-a`'s end only. Then `dev-a` expired, `dev-b` still vigente with unchanged events. | Isolation. |

## Panel queries

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-021 | FR-014, UC-005 | integration | Given active activation. When `GET /anti-theft/dev-a`. Then `200` `{"activation": {...6 fields...}}`. Given none vigente (never activated / closed) then `{"activation": null}`. | Empty and closed states. |
| TC-022 | FR-015, UC-005 | integration | Given three activations started at T0, T0+2H, T0+4H (first two closed, last vigente), with renewals. When `GET history`. Then `200` `{"activations":[...]}` ordered T0+4H, T0+2H, T0, each with all its events in order of `at`. | Order; all events. |
| TC-023 | FR-015, UC-005 | integration | Given `dev-a` with no activations. When `GET history`. Then `200` and body exactly `{"activations":[]}`. | Empty. |
| TC-024 | FR-016, UC-005 | integration | Given each action activate, renew, deactivate in turn. When comparing the action's response body with the matching entry in `history` (and with `GET /anti-theft/dev-a` while vigente). Then equal JSON. | Three actions. |
| TC-025 | FR-014, FR-015, UC-005 | integration | Given any fingerprint header (none, wrong, another device's). When GET both queries. Then identical responses and the data unchanged afterwards. | Header ignored; read-only. |
| TC-026 | FR-021, UC-005 | integration | Given unknown device. When GET `/anti-theft/ghost` and `/anti-theft/ghost/history`. Then `404`. | |
| TC-027 | FR-018, FR-015, UC-005 | integration | Given an active activation with events with equal `at` (activate and renew in the same ms). When history. Then events in the order they happened (`ACTIVATED` then `RENEWED`). | Tie order. |

## Device API status

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-028 | FR-017, UC-006 | integration | Given `dev-a` with activation (`ends_at` 1700003600000). When Device API GET `/anti-theft-status/dev-a` with header `fp-a`. Then `200` `{"active":true,"ends_at":1700003600000}`, equal to the panel's `ends_at`. Without activation: `{"active":false,"ends_at":null}`. | Empty. |
| TC-029 | FR-018, UC-006 | integration | Given active. When renew then status; deactivate then status; separately clock reaches the end without renewal then status. Then new `ends_at` after renew; `{"active":false,"ends_at":null}` after deactivate and after the end (including before the expiry job has run). | Not-yet-persisted expiry. |
| TC-030 | FR-019, UC-006 | integration | Given requests (1) no header, (2) unknown fingerprint, (3) `fp-b` for `dev-a`, (4) nonexistent `ghost`, (5) revoked `dev-a` with its old fingerprint. When GET `/anti-theft-status/...`. Then all `401`, identical status, headers and body to each other and to `POST /telemetry/{device}` in the same five cases. | Five cases; no enumeration. |
| TC-031 | FR-020, UC-006 | integration | Given `dev-a` active, `dev-b` active with a different end, and `dev-a` has events and closed history. When `dev-a` queries with `fp-a`. Then the JSON keys are exactly `active` and `ends_at`; no `events`, `by`, `id`; `ends_at` is `dev-a`'s. `dev-b` with `fp-b` gets its own. | Exact key set; no cross device. |
| TC-032 | FR-017, FR-019 | integration | Given `dev-a` active. When status requested. Then the device's last contact (device list) is unchanged. | No last-contact side effect (exclusion). |

## Errors, concurrency, isolation

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-033 | FR-022, UC-001, UC-004, UC-007 | integration | Given `dev-a` and `dev-b`. When activate, renew, deactivate and expire on `dev-a` in turn. Then every route's response for `dev-b` is unchanged (`{"activation":null}`, `{"activations":[]}`, status inactive). | All four actions. |
| TC-034 | FR-023, UC-001 | integration | Given no activation. When two POST activate are launched concurrently (many repetitions). Then exactly one `201` and one `200` with the same `id`; history has one activation with one `ACTIVATED`. | Concurrency. |
| TC-035 | FR-023, UC-002, UC-003 | integration | Given an active activation. When renew and deactivate are launched concurrently (many repetitions). Then the outcome is either renew-then-deactivate (`200`,`200`, events end with `RENEWED`,`DEACTIVATED`) or deactivate-then-renew (`200`,`409`, events end with `DEACTIVATED`, no `RENEWED`); never an event after `DEACTIVATED`. | Both orders. |
| TC-036 | FR-024, UC-001, UC-002, UC-003, UC-005, UC-006 | integration | Given the database made to fail (e.g. a closed pool or a trigger raising on `anti_theft_events` insert). When each route is called. Then `503` on every route; after restoring the DB, no activation without `ACTIVATED`, no moved `ends_at` without `RENEWED`, no closing without its event (history of a pre-existing activation identical to before). | Atomicity for create, renew, close; read routes. |
| TC-037 | FR-025, UC-001, UC-002, UC-004 | integration | Given a sequence of activate, renew ×N, deactivate, activate, expiry, with clock advancing. When reading history after each step and DB rows directly. Then no activation has `ends_at` null, and for every vigente one `ends_at` ≤ (last `ACTIVATED`/`RENEWED` `at`) + H, in fact exactly equal. | Whole sequence. |

## Listeners

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-038 | FR-026, UC-001, UC-002, UC-003, UC-005 | integration | Given `dev-a` without activation. When on the Device API: POST `/anti-theft/dev-a/activate`, `/renew`, `/deactivate`, GET `/anti-theft/dev-a`, GET `/anti-theft/dev-a/history`, each with `fp-a` and without a header. Then every one `404`, and the panel's history is still `{"activations":[]}`. | Mutating routes create nothing; with/without header. |
| TC-039 | FR-027, UC-006 | integration | When on the panel: GET `/anti-theft-status/dev-a` with and without the `fp-a` header. Then `404` both. | |

## Deletion and retention

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-040 | FR-028, UC-007 | integration | Given `dev-a` with a vigente activation and a closed one with events, and `dev-b` with one. When `dev-a` is deleted (panel/CLI deletion path of device-deletion). Then the rows of `anti_theft_activations` and events for `dev-a` are gone (SQL count 0), `dev-b` intact. After `device add dev-a` again, history is `{"activations":[]}`, status inactive. | Vigente at deletion; re-enrol. |
| TC-041 | FR-029, UC-004 | integration | Given activations and events with `at` far older than the retention window (e.g. 10 years before the clock) and telemetry that retention does delete. When the retention purge runs. Then the telemetry is purged and all activations and events remain (counts unchanged). | Control: purge does work. |

## Documentation and acceptance

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-042 | FR-030 | unit (README text test, as `*_readme.rs` tests) | Given `server/README.md`. When read. Then it names the five panel routes with the panel listener, `/anti-theft-status/{device}` with the device listener, the activation object fields, the `{active, ends_at}` object, the 1 hour duration, automatic expiry and after restart, the events with `by`, and codes `200 201 401 404 409 503` with causes; it contains no real-looking fingerprint or host. | Every code listed. |
| TC-043 | FR-001–FR-008, FR-014, FR-017, FR-019, FR-026, FR-027, UC-001–UC-003, UC-005, UC-006 | integration (feature path) | Follow `feature-path.md` literally: runs 1, 2 and 3 in order with the clock fixed, observing the literal values of each step (statuses `201/200/200/409/409/201`, history of two activations, events `ACTIVATED, RENEWED, RENEWED, DEACTIVATED`, `404` in the wrong listener, `401` without header). | One flow per run. |
| TC-044 | FR-009–FR-012, FR-018, UC-004, UC-006 | integration (feature path, time) | Activate at T0; no renewal; clock to T0+H; the device sees `active` false; renew `409`; second run with restart over the end (see TC-017). | Time-controlled flows. |
| TC-045 | FR-028, UC-007 | integration | Given the feature path data and a deleted device. When `device add` again. Then `{"activations":[]}` (acceptance 9). | Duplicate of TC-040 across the CLI. |

## Coverage

In the tables above `FR-NNN` / `UC-NNN` stand for `FR-ANTITHEFT-NNN` / `UC-ANTITHEFT-NNN`. Full IDs:

- FR-ANTITHEFT-001: TC-001, TC-004, TC-043
- FR-ANTITHEFT-002: TC-002, TC-004
- FR-ANTITHEFT-003: TC-003
- FR-ANTITHEFT-004: TC-006
- FR-ANTITHEFT-005: TC-007
- FR-ANTITHEFT-006: TC-008
- FR-ANTITHEFT-007: TC-011
- FR-ANTITHEFT-008: TC-012
- FR-ANTITHEFT-009: TC-015, TC-016, TC-018, TC-020
- FR-ANTITHEFT-010: TC-016
- FR-ANTITHEFT-011: TC-017
- FR-ANTITHEFT-012: TC-009
- FR-ANTITHEFT-013: TC-013
- FR-ANTITHEFT-014: TC-021, TC-025
- FR-ANTITHEFT-015: TC-022, TC-023, TC-025, TC-027
- FR-ANTITHEFT-016: TC-024
- FR-ANTITHEFT-017: TC-028
- FR-ANTITHEFT-018: TC-029
- FR-ANTITHEFT-019: TC-030
- FR-ANTITHEFT-020: TC-031
- FR-ANTITHEFT-021: TC-005, TC-010, TC-014, TC-026
- FR-ANTITHEFT-022: TC-020, TC-033
- FR-ANTITHEFT-023: TC-034, TC-035
- FR-ANTITHEFT-024: TC-036
- FR-ANTITHEFT-025: TC-037
- FR-ANTITHEFT-026: TC-038
- FR-ANTITHEFT-027: TC-039
- FR-ANTITHEFT-028: TC-040, TC-045
- FR-ANTITHEFT-029: TC-041
- FR-ANTITHEFT-030: TC-042
- FR-ANTITHEFT-031: TC-019

Use cases: UC-ANTITHEFT-001: TC-001–005; UC-ANTITHEFT-002: TC-006–010; UC-ANTITHEFT-003: TC-011–014;
UC-ANTITHEFT-004: TC-015–020; UC-ANTITHEFT-005: TC-021–027; UC-ANTITHEFT-006: TC-028–032; UC-ANTITHEFT-007: TC-040, TC-045.

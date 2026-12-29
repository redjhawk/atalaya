# Test cases: desactivaciones hechas desde el móvil (issue #228)

Component: `server`. Level "integration" = both routers in process (device API 8080, panel 8081), real SQLite in a
temporary file, real handlers, server clock controlled by the test. Fake data only: devices `dev-a` / `dev-b` with
fingerprints `fp-a` / `fp-b`, times such as `T0 = 1700000000000` ms, `H = 3 600 000` ms. "Report" = `POST
/anti-theft-status/{device}/deactivate` (deactivation) or `/failed-deactivation` (failed attempt) with body
`{"activation_id": N, "at": ms}` and header of fingerprint `fp-a`. "Device status" = `GET /anti-theft-status/dev-a`.
Times are written as offsets from T0 (e.g. `T0+30m`); the 9:30/10:00 examples of the spec are T0 = 9:30.
Expected values are literals written in the case, not recomputed.

## Report accepted: response and basic effects

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-001 | FR-ANTITHEFT-052, FR-ANTITHEFT-053, FR-ANTITHEFT-058, UC-ANTITHEFT-012 | integration | Given panel activated `dev-a` at T0 (id N, `ends_at` T0+1h). When clock T0+30m and `deactivate` with `at` T0+30m. Then `200` with body exactly `{"active": false, "ends_at": null}`; history: `ended_at` T0+30m, `end_reason` "DEACTIVATED", `ended_by` "device", `ends_at` T0+1h unchanged, events `[ACTIVATED panel T0, DEACTIVATED device T0+30m]`; `GET /anti-theft/dev-a` `{"activation": null}`; Device status `{"active": false, "ends_at": null}`. | Exact key set of the response; `ends_at` not moved. |
| TC-002 | FR-ANTITHEFT-052, FR-ANTITHEFT-057, FR-ANTITHEFT-058, UC-ANTITHEFT-012 | integration | Given activated at T0. When clock T0+30m, `deactivate` with `at` T0+10m (reported late). Then closed at T0+10m (the device's time, not the reception time), `ended_by` "device"; `DEACTIVATED device` event has `at` T0+10m. | Delayed report keeps the real time. |
| TC-003 | FR-ANTITHEFT-052, FR-ANTITHEFT-058 | integration | Given activated at T0. When `deactivate` with extra body fields (`"credential": "x"`, `"by": "panel"`, `"ended_at": 1`). Then `200`, closed with `ended_by` "device" at `at`; extra fields have no effect and are stored nowhere visible in history. | Unknown fields ignored; no credential handling. |
| TC-004 | FR-ANTITHEFT-052, FR-ANTITHEFT-062, FR-ANTITHEFT-053, UC-ANTITHEFT-014 | integration | Given activated at T0 (`ends_at` T0+1h). When clock T0+20m and `failed-deactivation` with `at` T0+15m. Then `200` `{"active": true, "ends_at": 1700003600000}`; history: `ended_at` null, `end_reason` null, `ended_by` null, `ends_at` unchanged, events `[ACTIVATED panel T0, DEACTIVATION_FAILED device T0+15m]`; `GET /anti-theft/dev-a` returns the activation with that event. | Mode stays active; same `ends_at`. |
| TC-005 | FR-ANTITHEFT-062, FR-ANTITHEFT-063 | integration | Given an active activation. When two `failed-deactivation` with `at` T0+5m and T0+6m. Then `DEACTIVATION_FAILED` events at both times (two events), ordered by `at`. | Different times are two events. |
| TC-006 | FR-ANTITHEFT-061, FR-ANTITHEFT-063, UC-ANTITHEFT-012, UC-ANTITHEFT-014 | integration | Given TC-004 state. When the same `failed-deactivation` is sent again (and a third time); and, on another activation, the same `deactivate` is sent twice. Then every response is `200` with the same body; history has one `DEACTIVATION_FAILED`, resp. one `DEACTIVATED` of `device`; no new commands (see TC-030). | Repeated report, both routes. |
| TC-007 | FR-ANTITHEFT-053, FR-ANTITHEFT-065, UC-ANTITHEFT-012 | integration | Given a deactivated activation (TC-001). When the panel POSTs renew and POSTs deactivate. Then both `409` with "no hay activación vigente" wording; history unchanged. | Panel actions after a device deactivation. |
| TC-008 | FR-ANTITHEFT-053, FR-ANTITHEFT-065, FR-ANTITHEFT-062 | integration | Given an active activation with a `DEACTIVATION_FAILED`. When the panel renews. Then `200`; the activation keeps the `DEACTIVATION_FAILED` and gains `RENEWED`; panel deactivate then works (`200`). | Failed attempt leaves the mode manageable from the panel. |

## Collisions and time resolution

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-009 | FR-ANTITHEFT-058, FR-ANTITHEFT-013, UC-ANTITHEFT-013 | integration | Given activated at T0 (T0 = 9:30). Deactivation of the phone at 10:00 not yet reported; clock 10:20 panel renews (`ends_at` 11:20); clock 10:30 `deactivate` with `at` 10:00. Then `200` `{"active": false, "ends_at": null}`; `ended_at` 10:00, `end_reason` "DEACTIVATED", `ended_by` "device"; `ends_at` 11:20 (the renewal's); events `[ACTIVATED 9:30, DEACTIVATED device 10:00, RENEWED panel 10:20]` in that order; the 10:20 renewal is still in `events` after the closing. | Renewal after the device's time loses; event order by `at`; only the closing counts. |
| TC-010 | FR-ANTITHEFT-058, FR-ANTITHEFT-013, UC-ANTITHEFT-013 | integration | Given activated at 9:30, no renewal, the expiry job ran at 10:30 (`EXPIRED server 10:30`, `ended_at` 10:30, `end_reason` "EXPIRED", `ended_by` "server"). When clock 11:00 and `deactivate` with `at` 10:00. Then `200` `active` false; `ended_at` 10:00, `end_reason` "DEACTIVATED", `ended_by` "device"; `EXPIRED server 10:30` remains in `events` after the closing. | Expired history is corrected; the expiry event stays but is not the closing. |
| TC-011 | FR-ANTITHEFT-058, FR-ANTITHEFT-059, FR-ANTITHEFT-013, UC-ANTITHEFT-013 | integration | Given activated at 9:30 and deactivated in the panel at 10:20. When `deactivate` with `at` 10:00. Then `ended_at` 10:00, `ended_by` "device", `end_reason` "DEACTIVATED"; `DEACTIVATED panel 10:20` stays in `events`, not the closing. | The earlier deactivation wins over the panel's. |
| TC-012 | FR-ANTITHEFT-059, FR-ANTITHEFT-013, UC-ANTITHEFT-013 | integration | Given activated at 9:30 and deactivated in the panel at 9:50. When `deactivate` with `at` 10:00. Then `200`; still closed at 9:50 with `ended_by` "panel"; events unchanged (no `DEACTIVATED device`). | Later phone time loses. |
| TC-013 | FR-ANTITHEFT-059, FR-ANTITHEFT-013, UC-ANTITHEFT-013 | integration | Given an activation expired at 10:30 (`ends_at` 10:30, no renewal). When `deactivate` with `at` 10:35, and then with `at` exactly 10:30. Then both `200` and nothing changes: still `EXPIRED`, `ended_at` 10:30, `ended_by` "server", no `DEACTIVATED device`. | Equal to the limit and after it; boundary instant. |
| TC-014 | FR-ANTITHEFT-058, FR-ANTITHEFT-059 | integration | Given an active activation with `ends_at` 10:30 and the clock at 10:29:59.999. When `deactivate` with `at` 10:29:59.999. Then applied: `ended_at` 10:29:59.999, `ended_by` "device". (With `at` equal to an already-closed limit nothing changes: TC-013.) | One ms before the limit is applied. |
| TC-015 | FR-ANTITHEFT-061, FR-ANTITHEFT-013, UC-ANTITHEFT-013 | integration | Given an activation already closed by a device report with `at` 10:00. When `deactivate` with `at` 9:45 arrives. Then applied: `ended_at` 9:45, `ended_by` "device"; events hold `DEACTIVATED device 9:45` and `DEACTIVATED device 10:00` (both), ordered by `at`; the 9:45 one is the closing. Then `deactivate` with `at` 9:45 again changes nothing. | The earlier of two device reports wins; repeat still idempotent. |
| TC-016 | FR-ANTITHEFT-060, UC-ANTITHEFT-013 | integration | Given activation A deactivated by the phone at 10:00 (not yet reported), panel activated again at 10:10 (activation B, `ends_at` 11:10); at 10:30 `deactivate` with A's id and `at` 10:00. Then response `{"active": true, "ends_at": <B ends_at 11:10 as ms>}`; A closed at 10:00 `ended_by` "device"; B has `ended_at` null and exactly its previous events and `ends_at`. | Report applies only to its own activation, never a later one. |
| TC-017 | FR-ANTITHEFT-060, FR-ANTITHEFT-062 | integration | Given A closed and B active. When `failed-deactivation` with A's id and a time before A's closing; then with A's id and a time after A's closing. Then first adds `DEACTIVATION_FAILED` to A only; second changes nothing; B's events are never altered and B stays active. | Failed attempt for an old activation. |

## Adjusted time

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-018 | FR-ANTITHEFT-057, FR-ANTITHEFT-058, UC-ANTITHEFT-012 | integration | Given activated at T0. When clock T0+30m and `deactivate` with `at` T0-1h (before start). Then `ended_at` T0 (= `started_at`), `DEACTIVATED device` event at T0; `ended_at` ≥ `started_at`. | Past impossible time. |
| TC-019 | FR-ANTITHEFT-057, FR-ANTITHEFT-062 | integration | Given activated at T0. When clock T0+30m and `failed-deactivation` with `at` 0. Then the `DEACTIVATION_FAILED` event has `at` T0 (adjusted to `started_at`); `at` is `0` accepted (non-negative integer). | `at` = 0 boundary. |
| TC-020 | FR-ANTITHEFT-057, FR-ANTITHEFT-058 | integration | Given activated at T0. When clock T0+30m and `deactivate` with `at` T0+5h (future). Then `ended_at` T0+30m (reception time), `ended_by` "device"; `ended_at` not after `ends_at` T0+1h nor after reception. | Future impossible time. |
| TC-021 | FR-ANTITHEFT-057, FR-ANTITHEFT-062 | integration | Given activated at T0. When clock T0+30m and `failed-deactivation` with `at` T0+5h. Then event `DEACTIVATION_FAILED` at T0+30m. Repeating the same report (still clock T0+30m) adds nothing; repeating it at clock T0+40m with the same future `at` yields adjusted T0+40m (new time) and is a second event. | Adjusted time defines "same time"; document behaviour. |
| TC-022 | FR-ANTITHEFT-057, FR-ANTITHEFT-059 | integration | Given an activation expired at T0+1h. When clock T0+3h and `deactivate` with `at` T0+10h. Then adjusted to T0+3h, which is after the limit: nothing changes. | Future time can't close an already-expired activation. |

## Identity, listener and validation

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-023 | FR-ANTITHEFT-054, UC-ANTITHEFT-015 | integration | Given an active activation and `dev-b` enrolled. When each route is called (a) without fingerprint header, (b) with an unknown fingerprint, (c) with `fp-b` on `dev-a`, (d) on a `ghost` device, (e) on a revoked `dev-a`. Then each is `401` with status and body byte-identical to `POST /telemetry/{device}` in the same case and across the five cases; the activation, its events and `GET /anti-theft/dev-a` are unchanged. | Five identity cases × two routes. |
| TC-024 | FR-ANTITHEFT-055, UC-ANTITHEFT-015 | integration | Given an active activation and correct identity. When body is: not JSON; a JSON array; `null`; `{}`; `{"at": 1}`; `{"activation_id": N}`; `activation_id` 0, -1, 1.5, "7", null, true; `at` -1, 1.5, "1", null, true. Then each is `400` with a Spanish text naming `activation_id` or `at`; nothing changes. Both routes. | Each invalid shape; `at` 0 and `activation_id` 1 valid (TC-019). |
| TC-025 | FR-ANTITHEFT-055, FR-ANTITHEFT-054 | integration | Given an invalid body and also a wrong identity. When posted. Then `401` (identity first), not `400`. | Check order. |
| TC-026 | FR-ANTITHEFT-056, UC-ANTITHEFT-015 | integration | Given `dev-a` active with id N and `dev-b` with activation M. When `dev-a` (own fp) reports `deactivate` and `failed-deactivation` with a non-existent id 999999 and with M. Then `404` in both cases with identical body; M and N unchanged, `dev-b` still active. | Nonexistent vs another device's id indistinguishable. |
| TC-027 | FR-ANTITHEFT-069, UC-ANTITHEFT-015 | integration | Given an active activation. When the panel router receives both routes, with and without a fingerprint header, with a valid body. Then `404` each; nothing changes. Also the existing device routes are not mounted on the panel. | Both listeners. |
| TC-028 | FR-ANTITHEFT-066 | integration | Given `dev-a` with a known last contact L. When accepted and rejected (`404`, `400`) reports of both routes are sent. Then the device's last contact remains L. | Accepted and rejected. |

## Commands, alerts and the device

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-029 | FR-ANTITHEFT-064, UC-ANTITHEFT-016 | integration | Given an active activation with configured recipients. When `deactivate` is applied. Then the event has recipients fixed as for a panel `DEACTIVATED`; a `RELOAD_ANTI_THEFT` command exists, an `ANTI_THEFT_CHANGED` command exists (activation was vigente) per the FR-ANTITHEFT-044 rule (one only if one was pending); `GET /anti-theft/dev-a/alerts` lists the `DEACTIVATED device`; `pending` for the device shows them. | Alert is the same as the panel's. |
| TC-030 | FR-ANTITHEFT-064, FR-ANTITHEFT-059, UC-ANTITHEFT-014, UC-ANTITHEFT-016 | integration | Given an active activation, pending commands counted before. When `failed-deactivation` (registered), the same repeated (not registered), one with an adjusted-out time not applying, and a `deactivate` not applied (TC-012/013). Then no command is created in any, no recipients, `GET /anti-theft/dev-a/alerts` and `pending` show no `DEACTIVATION_FAILED`. | Counts unchanged; attempt is invisible to alerts. |
| TC-031 | FR-ANTITHEFT-064, UC-ANTITHEFT-016 | integration | Given an activation already expired (`EXPIRED` event with its alert). When a corrective `deactivate` (TC-010) is applied. Then a `RELOAD_ANTI_THEFT` is created and the `DEACTIVATED device` is in alerts/pending, but no `ANTI_THEFT_CHANGED` (it was already closed on reception). | Closed on reception: no `ANTI_THEFT_CHANGED`. |
| TC-032 | FR-ANTITHEFT-064, FR-ANTITHEFT-065 | integration | Given an activation closed by the panel at 10:20 and then corrected by a device report of 10:00. When commands are inspected. Then the device report creates `RELOAD_ANTI_THEFT` and a `DEACTIVATED` alert, not `ANTI_THEFT_CHANGED`; the earlier panel `DEACTIVATED` alert remains. | Applied over a closed activation. |
| TC-033 | FR-ANTITHEFT-065, FR-ANTITHEFT-013, UC-ANTITHEFT-016 | integration | Given TC-009 end state. When `GET /anti-theft/dev-a/history` is read. Then the activation equals the one in the report's effects: same closing fields and all events (ACTIVATED, DEACTIVATED device, RENEWED), nothing lost; most recent activation first when several exist. | History keeps what came before the closing. |

## Concurrency, failure and lifecycle

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-034 | FR-ANTITHEFT-067, UC-ANTITHEFT-013 | integration | Given an active activation. When concurrently (many tasks) the same `deactivate` report is sent 20 times and in the same moment panel renew/deactivate actions are sent. Then the end state equals some sequential order: exactly one `DEACTIVATED device` per time, at most one closing, `ended_at` = the lowest closing time among those applied; no response is `5xx`. | Same-time duplicates; concurrent panel. |
| TC-035 | FR-ANTITHEFT-067 | integration | Given an active activation. When concurrently `failed-deactivation` with the same `at` is sent 20 times. Then a single `DEACTIVATION_FAILED` event with that time. | Dedup under concurrency. |
| TC-036 | FR-ANTITHEFT-067, FR-ANTITHEFT-061 | integration | Given an active activation. When concurrently `deactivate` with `at` T0+10m, T0+5m and T0+20m. Then the closing is `ended_at` T0+5m, `ended_by` "device", and all events ordered by `at`. | Lowest time wins whatever the arrival order. |
| TC-037 | FR-ANTITHEFT-068, UC-ANTITHEFT-012 | integration | Given a database made to fail (e.g. a trigger or a dropped table making the write of commands, or of the closing, fail) during `deactivate`, then during `failed-deactivation`. Then both respond `503`; after restoring the database, history shows no `DEACTIVATED` without its closing, no closing without its event, no event without its commands or the reverse. | Partial writes (event/closing/commands) rolled back. |
| TC-038 | FR-ANTITHEFT-068 | integration | Given the database closed/unavailable before the request. When both routes are called with a valid body. Then `503`, not a panic, and the server keeps serving after the database returns. | Total failure. |
| TC-039 | FR-ANTITHEFT-070, FR-ANTITHEFT-013 | integration | Given an activation with a `DEACTIVATED device` and a `DEACTIVATION_FAILED device`. When the retention purge runs with a time past the retention window, then when the device is suppressed. Then the purge leaves the device-reported events untouched; suppressing `dev-a` removes the activations and all their events (including those two). | Retention vs suppression. |
| TC-040 | FR-ANTITHEFT-058, FR-ANTITHEFT-013 | integration | Given an activation closed by a device report at 10:00 with `ends_at` 10:30. When the clock passes 10:30 and the expiry job runs (also after a server restart). Then no `EXPIRED` is added and `ended_at` stays 10:00. | The server no longer expires it. |
| TC-041 | FR-ANTITHEFT-013, FR-ANTITHEFT-040 | integration | Given a `dev-a` that reported deactivations and attempts. When all events of every activation are listed. Then none is a `RENEWED` of `device`; a `DEACTIVATED` of `device` exists only after a report accepted by TC-001-like calls; the device API has no route that adds `RENEWED` (all device-API POST paths other than `activate`, `deactivate`, `failed-deactivation` return `404`). | Device cannot renew. |
| TC-042 | FR-ANTITHEFT-034, FR-ANTITHEFT-052 | integration | Given a device with the old behaviour assumption removed. When `POST /anti-theft-status/dev-a/deactivate` is called with the right identity and a valid body for an active activation. Then it is not `404`/`405`: it closes the activation (replaces the retired FR-ANTITHEFT-034 "no route"), and `GET /anti-theft-status/dev-a` still only returns the status without changing anything. | Retired requirement replaced. |

## End to end through the public interfaces

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-043 | FR-ANTITHEFT-052, FR-ANTITHEFT-053, FR-ANTITHEFT-062, FR-ANTITHEFT-058, FR-ANTITHEFT-065, FR-ANTITHEFT-061, UC-ANTITHEFT-012, UC-ANTITHEFT-014 | integration (feature path §1) | Given `dev-a` without activation. When panel activates (`ended_by` null, `ends_at` +1h); device reports failed attempt at `started_at`+5s → `200 active true` same `ends_at`; history shows `ACTIVATED panel` and `DEACTIVATION_FAILED device` at that time; same report again → same response, one event; device reports deactivation at `started_at`+10s → `200 active false ends_at null`; history: `ended_at` `started_at`+10s, "DEACTIVATED", `ended_by` "device", `DEACTIVATED device` after the attempt; `GET /anti-theft/dev-a` null; panel renew → `409`; device repeats deactivation → `active false`, one `DEACTIVATED`. | Feature path 1 steps 1–8. |
| TC-044 | FR-ANTITHEFT-054, FR-ANTITHEFT-056, FR-ANTITHEFT-069, UC-ANTITHEFT-015 | integration (feature path §2) | Given the panel activates again. When a deactivation is reported without fingerprint → `401`, panel still sees the activation; with a non-existent `activation_id` → `404`, still active; both routes requested on the panel → `404`. | Feature path 2 steps 1–4. |

## Documentation

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-045 | FR-ANTITHEFT-071 | integration (test reads `server/README.md`) | Given the repository. When the README is read by the test. Then it contains the paths `/anti-theft-status/{device}/deactivate` and `/failed-deactivation`, the device API listener, the fingerprint identity, the body fields `activation_id` and `at`, the words `ended_by`, `DEACTIVATION_FAILED`, the status codes `200`, `400`, `401`, `404`, `503`, and a statement that the credential is never received. | Each required topic (listener, identity, body, adjusting, collisions, repeat, no alert on attempt). |

## Coverage map

- FR-ANTITHEFT-013: TC-009, TC-010, TC-011, TC-012, TC-013, TC-015, TC-033, TC-039, TC-040, TC-041
- FR-ANTITHEFT-034 (retired, replaced by 052): TC-042
- FR-ANTITHEFT-052: TC-001–TC-004, TC-042, TC-043
- FR-ANTITHEFT-053: TC-001, TC-004, TC-007, TC-008, TC-043
- FR-ANTITHEFT-054: TC-023, TC-025, TC-044
- FR-ANTITHEFT-055: TC-024, TC-025
- FR-ANTITHEFT-056: TC-026, TC-044
- FR-ANTITHEFT-057: TC-002, TC-018–TC-022
- FR-ANTITHEFT-058: TC-001–TC-003, TC-009–TC-011, TC-014, TC-018, TC-020, TC-040
- FR-ANTITHEFT-059: TC-011–TC-014, TC-022, TC-030
- FR-ANTITHEFT-060: TC-016, TC-017
- FR-ANTITHEFT-061: TC-006, TC-015, TC-036
- FR-ANTITHEFT-062: TC-004, TC-005, TC-017, TC-019, TC-021
- FR-ANTITHEFT-063: TC-005, TC-006
- FR-ANTITHEFT-064: TC-029–TC-032
- FR-ANTITHEFT-065: TC-007, TC-008, TC-032, TC-033, TC-043
- FR-ANTITHEFT-066: TC-028
- FR-ANTITHEFT-067: TC-034–TC-036
- FR-ANTITHEFT-068: TC-037, TC-038
- FR-ANTITHEFT-069: TC-027, TC-044
- FR-ANTITHEFT-070: TC-039
- FR-ANTITHEFT-071: TC-045
- UC-ANTITHEFT-003/004/009 (panel deactivate and expiry unchanged, device cannot renew): TC-007, TC-010, TC-040, TC-041

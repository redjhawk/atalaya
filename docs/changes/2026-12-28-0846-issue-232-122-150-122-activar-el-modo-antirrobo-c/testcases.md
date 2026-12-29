# Test cases: activar el modo antirrobo desde el device, server (issue #232, part of #150)

Component `server`. This is the server part of `docs/changes/2026-12-26-2331-issue-150-122-desactivar-el-modo-antirrobo-con-un/testcases.md`
(TC-001 to TC-016 keep their IDs and FR/UC IDs) plus contract tests (TC-037 to TC-044) derived from
`docs/specifications/locator-anti-theft-button/contract.md`. Cases are Rust integration tests in `server/tests/`: both
routers run in process against a temporary SQLite database, with a fixed injectable clock.

Conventions: all ids and fingerprints are fake examples. Timestamps are Unix epoch milliseconds, as in the contract.
Fixed clock T = `1893495900000`; T+1h = `1893499500000`; T+2h = `1893503100000`. Device listener = port 8080 router; panel
listener = port 8081 router. Where a case says "events", read them from the database or the panel `history` route.

## Server

### TC-001 Device activates with no current activation
- Covers: FR-ANTITHEFT-043; UC-ANTITHEFT-008. Level: integration.
- Given a registered device with fingerprint `AA:BB:..` (fake) and no current activation, clock fixed at T.
- When it sends `POST /anti-theft-status/{device}/activate` on the device listener.
- Then `201 Created`, body `{"active":true,"ends_at":1893499500000}`; the database has exactly one activation with
  `ends_at` 1893499500000 and exactly one event, `ACTIVATED` with `by` `device`.

### TC-002 Activate again is idempotent
- Covers: FR-ANTITHEFT-033; UC-ANTITHEFT-008. Level: integration.
- Given the activation of TC-001 and the clock advanced 10 minutes (1893496500000).
- When the device activates again.
- Then `200 OK` with `{"active":true,"ends_at":1893499500000}`; still one activation and one event; `ends_at` not
  extended.
- Corner: repeated action; a third activation also answers `200` with the same value.

### TC-003 Activate when the panel already activated
- Covers: FR-ANTITHEFT-033, FR-ANTITHEFT-036; UC-ANTITHEFT-008. Level: integration.
- Given a current activation created through the panel (event `ACTIVATED` by `panel`).
- When the device activates.
- Then `200 OK` with the panel activation's `ends_at`; no new event; the single event is still by `panel`.

### TC-004 Panel sees the device activation
- Covers: FR-ANTITHEFT-036; UC-ANTITHEFT-005, UC-ANTITHEFT-008. Level: integration.
- Given TC-001 done.
- When the panel requests `GET /anti-theft/{device}` and `history`, and the device requests
  `GET /anti-theft-status/{device}`.
- Then the panel shows the activation with one `ACTIVATED` by `device`; the status response equals the activation
  response (`active` true, `ends_at` 1893499500000).

### TC-005 Panel renews and deactivates what the device activated
- Covers: FR-ANTITHEFT-036, FR-ANTITHEFT-040; UC-ANTITHEFT-009. Level: integration.
- Given a device-created activation.
- When the panel renews it and then deactivates it.
- Then the panel succeeds in both; history reads `ACTIVATED` (device), `RENEWED` (panel), `DEACTIVATED` (panel) in that
  order; device status then says `{"active":false,"ends_at":null}`.

### TC-006 Device cannot deactivate
- Covers: FR-ANTITHEFT-034; UC-ANTITHEFT-009. Level: integration.
- Given a current activation by the device and, in a second run, one by the panel.
- When the device sends `POST /anti-theft-status/{device}/deactivate` on the device listener, with its fingerprint and
  again without the header.
- Then `404 Not Found` in all four requests; the activation keeps the same `ends_at` and has no new events; device
  status still `active` true; no event `DEACTIVATED` exists.

### TC-007 Device cannot renew
- Covers: FR-ANTITHEFT-040; UC-ANTITHEFT-009. Level: integration.
- Given a current activation.
- When the device sends `POST /anti-theft-status/{device}/renew` (with and without header).
- Then `404`; `ends_at` and events unchanged; no `RENEWED` event exists.

### TC-008 Panel routes absent from the device listener
- Covers: FR-ANTITHEFT-034, FR-ANTITHEFT-040; UC-ANTITHEFT-009. Level: integration.
- When the device listener receives `POST /anti-theft/{device}/activate|renew|deactivate`, `GET /anti-theft/{device}`
  and `GET /anti-theft/{device}/history`, with the fingerprint.
- Then each is `404` and the database is unchanged.

### TC-009 Activate route absent from the panel listener
- Covers: FR-ANTITHEFT-041; UC-ANTITHEFT-008. Level: integration.
- When the panel listener receives `POST /anti-theft-status/{device}/activate`, with and without a fingerprint header.
- Then `404 Not Found`; the database has no activation and no event.

### TC-010 Identity rejections
- Covers: FR-ANTITHEFT-037; UC-ANTITHEFT-008. Level: integration.
- Given a registered device A (fingerprint FA), device B (FB) and a revoked device C.
- When `activate` is sent: with no fingerprint header; unknown fingerprint; FB on A's path; a `{device}` that does not
  exist; revoked device C's own fingerprint.
- Then each is `401 Unauthorized` with status and body byte-identical to `POST /telemetry/{device}` for the same case;
  no activation or event is created for any device; A stays inactive.

### TC-011 Activate does not touch last contact
- Covers: FR-ANTITHEFT-038. Level: integration.
- Given a device with a known last contact value L (literal).
- When it activates (201), activates again (200) and queries status.
- Then the device's last contact is still L.

### TC-012 Simultaneous activations from panel and device
- Covers: FR-ANTITHEFT-039; UC-ANTITHEFT-008. Level: integration.
- Given no activation.
- When the panel activates and the device activates concurrently; in a second run, two device activations concurrently.
- Then there is exactly one current activation and one `ACTIVATED` event; with two device requests exactly one
  response is `201` and the other `200`, with the same `ends_at`; with panel plus device the device answers `201` or
  `200` and the panel's answer is the matching counterpart, never two `201`.

### TC-013 Database failure leaves nothing half-done
- Covers: FR-ANTITHEFT-039; UC-ANTITHEFT-008. Level: integration.
- Given a database that fails when writing (e.g. the events table is made unwritable).
- When the device activates.
- Then `503 Service Unavailable` with a plain text body ending in `\n`; after restoring the database there is no
  activation and no event, and device status is `{"active":false,"ends_at":null}`.

### TC-014 Device activation expires and is suppressed like the panel's
- Covers: FR-ANTITHEFT-039, FR-ANTITHEFT-025; UC-ANTITHEFT-008. Level: integration.
- Given a device-created activation and the clock moved to T+1h.
- When the device queries status and then activates again.
- Then status is `{"active":false,"ends_at":null}`; the second activation answers `201` with `ends_at` 1893503100000
  and a second `ACTIVATED`; the first closed with `end_reason` `EXPIRED`. Separately, suppressing the device removes its
  device-created activations and events.

### TC-015 Activate then device query matches
- Covers: FR-ANTITHEFT-043, FR-ANTITHEFT-036; UC-ANTITHEFT-006. Level: integration.
- Given an inactive device whose first status query says `{"active":false,"ends_at":null}`.
- When it activates and queries.
- Then the query returns `active` true and `ends_at` 1893499500000, the same as the `201` body.

### TC-016 Server README documents the route
- Covers: FR-ANTITHEFT-042. Level: documentation check (a test reads `server/README.md`).
- Given the README after the change.
- When read.
- Then it states: device listener only, fingerprint identity, `201`/`200` with the object, `by` `device` of its
  `ACTIVATED`, that the device neither renews nor deactivates (deactivating from the phone arrives with #140), and
  `401`/`503` with their cause.

## Contract tests (provider side)

Each answers an example or rule of `docs/specifications/locator-anti-theft-button/contract.md` through the device
listener, checking status, `Content-Type`, and the exact body bytes.

### TC-037 Contract: query inactive example
- Covers: FR-ANTITHEFT-043 (object shape), FR-ANTITHEFT-038. Level: integration (contract).
- Given registered `device-example-1`, no activation.
- When `GET /anti-theft-status/device-example-1` with its fingerprint.
- Then `200`, `Content-Type: application/json`, body exactly `{"active":false,"ends_at":null}`: two fields, `ends_at`
  present (not omitted), no body needed on the request.

### TC-038 Contract: query active example
- Covers: FR-ANTITHEFT-043, FR-ANTITHEFT-036. Level: integration (contract).
- Given an activation current at clock 1893495900000 with `ends_at` 1893499500000.
- When the device queries.
- Then `200`, body exactly `{"active":true,"ends_at":1893499500000}`; `ends_at` is a JSON integer, not a string or
  decimal.

### TC-039 Contract: activate creates (201 example)
- Covers: FR-ANTITHEFT-043, FR-ANTITHEFT-039. Level: integration (contract).
- Given `device-example-1` with no current activation, clock 1893495900000.
- When `POST /anti-theft-status/device-example-1/activate` with an empty body, and in a second run with an arbitrary
  JSON body.
- Then both answer `201`, `Content-Type: application/json`, body exactly `{"active":true,"ends_at":1893499500000}`;
  the body of the request is ignored (same result, one `ACTIVATED` by `device`).

### TC-040 Contract: activate repeated 10 minutes later (200 example)
- Covers: FR-ANTITHEFT-033. Level: integration (contract).
- Given TC-039's activation and the clock 10 minutes later.
- When the device activates.
- Then `200`, body exactly `{"active":true,"ends_at":1893499500000}`; nothing created, extended or logged (event count
  unchanged).

### TC-041 Contract: activate without header (401 example)
- Covers: FR-ANTITHEFT-037. Level: integration (contract).
- Given `device-example-1`, no fingerprint header.
- When `POST /anti-theft-status/device-example-1/activate` and `POST /telemetry/device-example-1` (same request shape).
- Then status and body bytes of both responses are identical; for `GET /anti-theft-status/device-example-1` the five
  identity cases (no header, unknown fingerprint, other device's fingerprint, unknown `{device}`, revoked device) are
  each byte-identical to telemetry's response, and nothing is created.

### TC-042 Contract: query after activation or expiry
- Covers: FR-ANTITHEFT-036, FR-ANTITHEFT-025. Level: integration (contract).
- Given the `201` of TC-039.
- When the device queries immediately, at 1893499499999 (1 ms before the end), at 1893499500000 (the end), and after
  the panel deactivates.
- Then the query equals the `201` body at the first two instants; at the end instant and after deactivation it is
  `{"active":false,"ends_at":null}` (`null` if and only if `active` false).

### TC-043 Contract: deactivate and renew do not exist for the device
- Covers: FR-ANTITHEFT-034, FR-ANTITHEFT-040. Level: integration (contract).
- Given an active device activation.
- When `POST /anti-theft-status/device-example-1/deactivate` and `.../renew` are sent on the device listener (with
  fingerprint, without it, and `DELETE` on the activate and status paths).
- Then each `POST` answers `404 Not Found`; each `DELETE` answers a non-2xx status; the activation and events are
  unchanged.

### TC-044 Contract: simultaneous activations answer one 201
- Covers: FR-ANTITHEFT-039. Level: integration (contract).
- Given no activation.
- When two device activations run concurrently, repeated 20 times with fresh databases.
- Then in every run exactly one answer is `201`, the other `200`, both bodies equal
  `{"active":true,"ends_at":<same integer>}`, and the following `GET` returns the same body.

## Coverage matrix

| Requirement | Cases |
|---|---|
| FR-ANTITHEFT-043 | TC-001, TC-015, TC-037, TC-038, TC-039 |
| FR-ANTITHEFT-033 | TC-002, TC-003, TC-040 |
| FR-ANTITHEFT-034 | TC-006, TC-008, TC-043 |
| FR-ANTITHEFT-035 | retired (no case) |
| FR-ANTITHEFT-036 | TC-003, TC-004, TC-005, TC-015, TC-038, TC-042 |
| FR-ANTITHEFT-037 | TC-010, TC-041 |
| FR-ANTITHEFT-038 | TC-011, TC-037 |
| FR-ANTITHEFT-039 | TC-012, TC-013, TC-014, TC-039, TC-044 |
| FR-ANTITHEFT-040 | TC-005, TC-007, TC-008, TC-043 |
| FR-ANTITHEFT-041 | TC-009 |
| FR-ANTITHEFT-042 | TC-016 |
| FR-ANTITHEFT-025 | TC-014, TC-042 |

UCs: UC-ANTITHEFT-005 (TC-004), UC-ANTITHEFT-006 (TC-015), UC-ANTITHEFT-008 (TC-001 to TC-004, TC-009 to TC-015),
UC-ANTITHEFT-009 (TC-005 to TC-008).

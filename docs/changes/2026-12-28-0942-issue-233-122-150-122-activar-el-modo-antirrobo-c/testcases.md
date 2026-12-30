# Test cases: locator part of «activar el modo antirrobo con un botón» (issue #233, part of #150)

Component `locator` only. These are the locator cases TC-017 to TC-036 of
`docs/changes/2026-12-26-2331-issue-150-122-desactivar-el-modo-antirrobo-con-un/testcases.md` (same ids, same FR/UC ids),
plus contract cases TC-037 to TC-044 derived from `docs/specifications/locator-anti-theft-button/contract.md`. The
server cases TC-001 to TC-016 belong to the server sub-issue.

All tests are JVM tests: OkHttp MockWebServer as the device API, injected clock, injected time zone, fake logger, no
device, no emulator, no real waiting. Ids, times and fingerprints are fake examples.

Fixture: the mock server answers `GET /anti-theft-status/{device}` and `POST /anti-theft-status/{device}/activate`.
Timestamps are epoch milliseconds, as the contract says: `1893499500000` is `2030-01-01T12:05:00Z` and, in time zone
UTC+2 (the default of the fixture), must render `14:05`. The device id is `device-example-1`.

UCs: UC-LOCANTITHEFT-001 (see status), UC-LOCANTITHEFT-002 (activate with one tap), UC-LOCANTITHEFT-003 (verify).

## Presentation and flows

### TC-017 Section structure and single action
- Covers: FR-LOCANTITHEFT-001, FR-LOCSTATUS-007; UC-LOCANTITHEFT-001. Level: unit (presenter/state holder public
  interface).
- Given the screen in every state (consulting, active, inactive, query failed, activating, activation failed).
- When its presentation is read.
- Then there is a section «Modo antirrobo» with one status line and at most one button, and no other action on the
  screen; opening it requests no permission and changes no setting (the existing FR-LOCSTATUS-007 tests still pass).

### TC-018 Spanish texts regardless of locale
- Covers: FR-LOCANTITHEFT-002. Level: unit.
- Given the JVM default locale set to English, then Japanese.
- When each state is presented.
- Then the texts are exactly «Modo antirrobo: consultando…», «Modo antirrobo: activo hasta 14:05», «Modo antirrobo:
  inactivo», «Modo antirrobo: no se pudo consultar», «Modo antirrobo: activando…», «No se pudo activar el modo
  antirrobo», and buttons «Activar modo antirrobo», «Reintentar».

### TC-019 Query on open, consulting state
- Covers: FR-LOCANTITHEFT-003, FR-LOCANTITHEFT-011; UC-LOCANTITHEFT-001. Level: integration (mock server).
- Given the server holds the response until released.
- When the screen opens.
- Then the server received one `GET /anti-theft-status/device-example-1`; meanwhile the line is «Modo antirrobo:
  consultando…» with no tappable button; before the response no active/inactive state is shown.

### TC-020 Query on every return to foreground
- Covers: FR-LOCANTITHEFT-003, FR-LOCSTATUS-008. Level: integration.
- Given the screen opened once (1 GET).
- When it goes to background and returns twice.
- Then the server has received 3 GETs in total and no POST.

### TC-021 Active response, with time and no button
- Covers: FR-LOCANTITHEFT-004, FR-LOCANTITHEFT-015; UC-LOCANTITHEFT-001. Level: integration.
- Given response `200 {"active":true,"ends_at":1893499500000}`, zone UTC+2.
- When the screen opens.
- Then the line is «Modo antirrobo: activo hasta 14:05» and the section has no button and no other action.

### TC-022 Time format and zone
- Covers: FR-LOCANTITHEFT-004. Level: unit.
- Given `ends_at` for `2030-01-01T23:59:00Z` in zones UTC and UTC+2, and for `2030-01-01T13:07:00Z` in UTC.
- When presented.
- Then «activo hasta 23:59», «activo hasta 01:59» (next day, 24-hour, no date) and «activo hasta 13:07» (never
  «1:07 PM»), whatever the device's 12/24h setting.

### TC-023 Inactive response
- Covers: FR-LOCANTITHEFT-005; UC-LOCANTITHEFT-001. Level: integration.
- Given response `200 {"active":false,"ends_at":null}`.
- When the screen opens.
- Then line «Modo antirrobo: inactivo» and button «Activar modo antirrobo»; no POST was sent.

### TC-024 Query failures
- Covers: FR-LOCANTITHEFT-006, FR-LOCANTITHEFT-011; UC-LOCANTITHEFT-001. Level: integration.
- Given, one run each: connection refused, no answer for 15 s (injected timeout, no real wait), `401`, `500`, `503`,
  malformed JSON, JSON missing `active`, `active` true with `ends_at` null, `active` false with an integer `ends_at`,
  `200` with an empty body.
- When the screen opens.
- Then line «Modo antirrobo: no se pudo consultar» and button «Reintentar»; no POST was sent; the state is neither
  active nor inactive.

### TC-025 Retry repeats the query
- Covers: FR-LOCANTITHEFT-006, FR-LOCANTITHEFT-003. Level: integration.
- Given the first query failed (`500`) and the server then answers inactive.
- When «Reintentar» is tapped.
- Then a second GET arrives, the line goes «consultando…» without a button and then «inactivo» with «Activar modo
  antirrobo»; no POST was sent in between.

### TC-026 One tap activates immediately
- Covers: FR-LOCANTITHEFT-007; UC-LOCANTITHEFT-002. Level: integration.
- Given inactive state and the server answering `201 {"active":true,"ends_at":1893499500000}`, held until released.
- When «Activar modo antirrobo» is tapped once.
- Then exactly one `POST /anti-theft-status/device-example-1/activate` arrives with no confirmation step in between
  and no credential or extra header besides device identity; while held the line is «Modo antirrobo: activando…» with
  no tappable button; afterwards «Modo antirrobo: activo hasta 14:05» without a button.

### TC-027 Activation answered 200
- Covers: FR-LOCANTITHEFT-007, FR-LOCANTITHEFT-011. Level: integration.
- Given inactive shown (stale) and the server answering `200 {"active":true,"ends_at":1893499500000}` to the POST.
- When the button is tapped.
- Then the section shows «activo hasta 14:05» from that response, with no button.

### TC-028 Single in-flight request
- Covers: FR-LOCANTITHEFT-009; UC-LOCANTITHEFT-002. Level: integration.
- Given a held activation request; then, in another run, a held query (on open).
- When the button or «Reintentar» is tapped 5 more times while in flight, and a return to foreground happens during
  the activation.
- Then the server counts exactly one POST (or one GET for the query) and never two concurrent requests from the
  section; the foreground return during the activation starts no second request.

### TC-029 Activation failures leave nothing pending
- Covers: FR-LOCANTITHEFT-010, FR-LOCANTITHEFT-011; UC-LOCANTITHEFT-002. Level: integration.
- Given inactive state and, one run each: connection dropped, no answer in 15 s (injected), `401`, `500`, `503`,
  malformed body, `201` with `active` false.
- When the button is tapped.
- Then the section shows «No se pudo activar el modo antirrobo» with «Modo antirrobo: inactivo» and the button
  «Activar modo antirrobo»; then, with the clock advanced and the server answering success, no further request
  arrives (POST count stays 1, no automatic retry) and nothing is stored in the offline queue.

### TC-030 Retry after failure by tapping again
- Covers: FR-LOCANTITHEFT-010. Level: integration.
- Given a failed activation as in TC-029.
- When the button is tapped again and the server answers `201`.
- Then a second POST arrives and the section shows «activo hasta 14:05» without the failure message.

### TC-031 Never shows state without a server answer
- Covers: FR-LOCANTITHEFT-011. Level: integration.
- Given an active response followed by a failed re-query on return to foreground.
- When the failure happens.
- Then the line is «Modo antirrobo: no se pudo consultar», not the old «activo»; the section never shows «activo»
  unless the last response said so.

### TC-032 Device identity and no sensitive logs
- Covers: FR-LOCANTITHEFT-012; UC-LOCANTITHEFT-001, UC-LOCANTITHEFT-002. Level: integration.
- Given the mock server records the requests and a fake logger captures the app's log output.
- When query and activation (success and failure) run.
- Then both requests go through the device API client built like the other locator requests (same client, same TLS
  identity hook and same `{device}` id as telemetry requests); the captured logs contain neither the `ends_at`
  value, nor coordinates, nor the fake fingerprint, nor any response body text.

### TC-033 Only status query and activation are ever sent
- Covers: FR-LOCANTITHEFT-015, FR-LOCANTITHEFT-004; UC-LOCANTITHEFT-001, UC-LOCANTITHEFT-002. Level: integration.
- Given all flows run (open, active, inactive, failure, retry, activate, return to foreground) and the active state
  shown for a long time.
- When the recorded requests are inspected.
- Then every antitheft request is either `GET /anti-theft-status/device-example-1` or `POST
  /anti-theft-status/device-example-1/activate`; no path contains `deactivate` or `renew` and no `DELETE` was
  received; in the active state the presentation exposes no button.

### TC-034 No live refresh while foreground
- Covers: FR-LOCANTITHEFT-001, FR-LOCANTITHEFT-003, FR-LOCSTATUS-008 (exclusion). Level: integration.
- Given the active state shown, the injected clock advanced past `ends_at`, no lifecycle event.
- When time passes.
- Then no new request arrives and the line stays «activo hasta 14:05» until the next foreground return.

### TC-035 Manual checklist in locator README
- Covers: FR-LOCANTITHEFT-014; UC-LOCANTITHEFT-003. Level: documentation check (read of `apps/locator/README.md`).
- Given the README after the change.
- When read.
- Then the manual checklist has the steps: see status; activate with one tap and see «activo hasta HH:MM» without a
  button plus `ACTIVATED` of `device` in the panel history; a mode activated from the panel shows active without a
  button on return; after panel deactivation shows inactive on return; no network shows «no se pudo consultar» and, if
  the network drops on tap, «No se pudo activar el modo antirrobo» with no activation after the network returns.

### TC-036 JVM coverage and build
- Covers: FR-LOCANTITHEFT-013; UC-LOCANTITHEFT-003. Level: build.
- Given the tests TC-017 to TC-034 and TC-037 to TC-044 in JVM, with a mock server and injected clock and zone.
- When `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` runs.
- Then it passes; the tests assert on requests received (method and path) and on texts and button presented, and
  cover consulting, active with time and no button, inactive, query failed, activating, activation failed with
  nothing pending, and one request at a time.

## Contract tests (consumer side)

The locator is the consumer: it produces the requests and parses the answers of the contract examples.

### TC-037 Contract: query request and inactive answer
- Covers: FR-LOCANTITHEFT-003, FR-LOCANTITHEFT-005, FR-LOCANTITHEFT-012; UC-LOCANTITHEFT-001. Level: integration
  (contract).
- Given the mock server answers the contract example `200 {"active":false,"ends_at":null}` with
  `Content-Type: application/json`.
- When the screen opens.
- Then the recorded request is `GET /anti-theft-status/device-example-1` with no body and no header added by the
  locator beyond the client's usual ones (no `Authorization`, no cookie); the line is «Modo antirrobo: inactivo».

### TC-038 Contract: query active answer
- Covers: FR-LOCANTITHEFT-004; UC-LOCANTITHEFT-001. Level: integration (contract).
- Given the contract example `200 {"active":true,"ends_at":1893499500000}`, zone UTC+2.
- When the screen opens.
- Then the line is «Modo antirrobo: activo hasta 14:05» (the integer is read as epoch milliseconds, not seconds).

### TC-039 Contract: activation request and 201 answer
- Covers: FR-LOCANTITHEFT-007; UC-LOCANTITHEFT-002. Level: integration (contract).
- Given inactive state and the contract example `201 {"active":true,"ends_at":1893499500000}`.
- When the button is tapped.
- Then the recorded request is `POST /anti-theft-status/device-example-1/activate` with an empty body and no extra
  header or credential; the line is «activo hasta 14:05».

### TC-040 Contract: repeated activation answered 200
- Covers: FR-LOCANTITHEFT-007, FR-LOCANTITHEFT-011; UC-LOCANTITHEFT-002. Level: integration (contract).
- Given the contract example sequence: `201` with `ends_at` 1893499500000, then (screen re-opened 10 minutes later with
  the server answering inactive-stale on GET) a `200 {"active":true,"ends_at":1893499500000}` to the POST.
- When the button is tapped in each case.
- Then both answers show «activo hasta 14:05»; the same `ends_at` is shown, nothing else is requested.

### TC-041 Contract: 401 and 503 on both routes
- Covers: FR-LOCANTITHEFT-006, FR-LOCANTITHEFT-010; UC-LOCANTITHEFT-001, UC-LOCANTITHEFT-002. Level: integration
  (contract).
- Given the server answers `401` (body of a telemetry `401`) and `503` with plain text `database unavailable\n`, once
  for the GET and once for the POST.
- When the screen opens and the button is tapped.
- Then the GET failures show «no se pudo consultar» with «Reintentar»; the POST failures show «No se pudo activar el
  modo antirrobo» with the button; the body text appears nowhere on screen or in logs.

### TC-042 Contract: inconsistent or malformed success bodies are failures
- Covers: FR-LOCANTITHEFT-006, FR-LOCANTITHEFT-010, FR-LOCANTITHEFT-011. Level: unit (contract parser).
- Given bodies: `{"active":true}` (field missing), `{"active":true,"ends_at":null}`, `{"active":false,"ends_at":1893499500000}`,
  `{"active":"yes","ends_at":null}`, `{"active":true,"ends_at":"2030-01-01T12:05:00Z"}`, `[]`, empty, not JSON.
- When parsed as a query answer and as an activation answer (`200` and `201`).
- Then each is a failure; the valid pairs (`false`/`null`, `true`/integer) are accepted; an extra unknown field is
  ignored without failing.

### TC-043 Contract: success statuses only
- Covers: FR-LOCANTITHEFT-006, FR-LOCANTITHEFT-010. Level: unit (contract parser).
- Given a valid active body with statuses `200`, `201`, `202`, `204`, `301`, `404`, `500`.
- When treated as a query answer and as an activation answer.
- Then the query accepts only `200`; the activation accepts only `200` and `201`; every other status is a failure.

### TC-044 Contract: never retried, never stored, device id encoded
- Covers: FR-LOCANTITHEFT-010, FR-LOCANTITHEFT-012, FR-LOCANTITHEFT-015; UC-LOCANTITHEFT-002. Level: integration
  (contract).
- Given a device id with characters that need percent-encoding (`device/ex 1`, fake) and a first POST that times out
  (15 s, injected) after the clock advances.
- When the clock advances several minutes and the screen returns to foreground with the server answering success.
- Then the path of the requests is `/anti-theft-status/device%2Fex%201` (and `/activate`); the only extra POST is none:
  after the failed activation no POST arrives without a new tap; the pending-items count of the offline queue is 0.

## Coverage matrix

| Requirement | Cases |
|---|---|
| FR-LOCANTITHEFT-001 | TC-017, TC-034 |
| FR-LOCANTITHEFT-002 | TC-018 |
| FR-LOCANTITHEFT-003 | TC-019, TC-020, TC-025, TC-034, TC-037 |
| FR-LOCANTITHEFT-004 | TC-021, TC-022, TC-033, TC-038 |
| FR-LOCANTITHEFT-005 | TC-023, TC-037 |
| FR-LOCANTITHEFT-006 | TC-024, TC-025, TC-041, TC-042, TC-043 |
| FR-LOCANTITHEFT-007 | TC-026, TC-027, TC-039, TC-040 |
| FR-LOCANTITHEFT-008 | retired (no case) |
| FR-LOCANTITHEFT-009 | TC-028 |
| FR-LOCANTITHEFT-010 | TC-029, TC-030, TC-041, TC-042, TC-043, TC-044 |
| FR-LOCANTITHEFT-011 | TC-019, TC-024, TC-027, TC-029, TC-031, TC-040, TC-042 |
| FR-LOCANTITHEFT-012 | TC-032, TC-037, TC-044 |
| FR-LOCANTITHEFT-013 | TC-036 |
| FR-LOCANTITHEFT-014 | TC-035 |
| FR-LOCANTITHEFT-015 | TC-021, TC-033, TC-044 |
| FR-LOCSTATUS-007 | TC-017 |
| FR-LOCSTATUS-008 | TC-020, TC-034 |

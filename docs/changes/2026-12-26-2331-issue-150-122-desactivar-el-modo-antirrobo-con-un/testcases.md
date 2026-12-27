# Test cases: activar el modo antirrobo desde el device (issue #150)

Components: `server` (cases TC-001 to TC-016, Rust integration tests in `server/tests/`, routers in process against a
temporary SQLite database) and `locator` (cases TC-017 to TC-036, JVM tests with a local simulated HTTP server and an
injected clock and time zone). All ids, hours and fingerprints are fake examples. Times use a fixed injected clock.

UCs: UC-ANTITHEFT-008 (activate from device), UC-ANTITHEFT-009 (device does not deactivate or renew),
UC-ANTITHEFT-005/006 (panel and device status views), UC-LOCANTITHEFT-001 (see status), UC-LOCANTITHEFT-002 (activate
with one tap), UC-LOCANTITHEFT-003 (verify).

## Server

### TC-001 Device activates with no current activation
- Covers: FR-ANTITHEFT-032; UC-ANTITHEFT-008. Level: integration.
- Given a registered device with fingerprint `AA:BB:..` (fake) and no current activation, clock fixed at T.
- When it sends `POST /anti-theft-status/{device}/activate` on the device listener.
- Then `201 Created`, body `{"active": true, "ends_at": T+1h}` (literal expected timestamp); the database has exactly
  one activation with `ends_at` T+1h and exactly one event, `ACTIVATED` with `by` `device`.

### TC-002 Activate again is idempotent
- Covers: FR-ANTITHEFT-033; UC-ANTITHEFT-008. Level: integration.
- Given the activation of TC-001 and the clock advanced 10 minutes.
- When the device activates again.
- Then `200 OK` with `{"active": true, "ends_at": T+1h}` (same value); still one activation and one event; `ends_at`
  unchanged (not extended).

### TC-003 Activate when the panel already activated
- Covers: FR-ANTITHEFT-033, FR-ANTITHEFT-036; UC-ANTITHEFT-008. Level: integration.
- Given a current activation created through the panel (event `ACTIVATED` by `panel`).
- When the device activates.
- Then `200 OK` with the panel activation's `ends_at`; no new event; the single event is still by `panel`.

### TC-004 Panel sees the device activation
- Covers: FR-ANTITHEFT-036; UC-ANTITHEFT-005, UC-ANTITHEFT-008. Level: integration.
- Given TC-001 done.
- When the panel requests `GET /anti-theft/{device}`, `history`, and the device requests
  `GET /anti-theft-status/{device}`.
- Then the panel shows the activation with one `ACTIVATED` by `device`; the status response equals the activation
  response (`active` true, same `ends_at`).

### TC-005 Panel renews and deactivates what the device activated
- Covers: FR-ANTITHEFT-036, FR-ANTITHEFT-040; UC-ANTITHEFT-009 (A4). Level: integration.
- Given a device-created activation.
- When the panel renews it and then deactivates it.
- Then the panel succeeds in both; history reads `ACTIVATED` (device), `RENEWED` (panel), `DEACTIVATED` (panel) in that
  order; device status then says `active` false, `ends_at` null.

### TC-006 Device cannot deactivate
- Covers: FR-ANTITHEFT-034; UC-ANTITHEFT-009. Level: integration.
- Given a current activation (by device) and, in a second run, one by the panel.
- When the device sends `POST /anti-theft-status/{device}/deactivate` on the device listener, with its fingerprint and
  again without the header.
- Then `404 Not Found` in both; the activation keeps the same `ends_at` and no new events; device status still
  `active` true; no event `DEACTIVATED` has `by` `device`.

### TC-007 Device cannot renew
- Covers: FR-ANTITHEFT-040; UC-ANTITHEFT-009 (A2). Level: integration.
- Given a current activation.
- When the device sends `POST /anti-theft-status/{device}/renew` (with and without header).
- Then `404`; `ends_at` and events unchanged; no `RENEWED` has `by` `device`.

### TC-008 Panel routes absent from the device listener
- Covers: FR-ANTITHEFT-034, FR-ANTITHEFT-040; UC-ANTITHEFT-009 (A3). Level: integration.
- When the device listener receives `POST /anti-theft/{device}/activate|renew|deactivate` and `GET
  /anti-theft/{device}` and `history`, with the fingerprint.
- Then each is `404` and nothing changes.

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
- Given a device with a known last contact value L.
- When it activates (201), activates again (200) and queries status.
- Then the device's last contact is still L (literal compare).

### TC-012 Simultaneous activations from panel and device
- Covers: FR-ANTITHEFT-039; UC-ANTITHEFT-008. Level: integration.
- Given no activation.
- When the panel activates and the device activates concurrently (and two device activations concurrently).
- Then there is exactly one current activation and one `ACTIVATED` event; exactly one response is `201`, the others
  `200`/panel-equivalent success with the same `ends_at`.

### TC-013 Database failure leaves nothing half-done
- Covers: FR-ANTITHEFT-039; UC-ANTITHEFT-008. Level: integration.
- Given a database that fails when writing (e.g. the events table is made unwritable).
- When the device activates.
- Then `503 Service Unavailable`; after restoring the database there is no activation and no event, and device status
  is `active` false.

### TC-014 Device activation expires and is suppressed like the panel's
- Covers: FR-ANTITHEFT-039, FR-ANTITHEFT-025; UC-ANTITHEFT-004/007 behaviours. Level: integration.
- Given a device-created activation and the clock moved to T+1h.
- When the device queries status and then activates again.
- Then status is `active` false; the second activation answers `201` with a new `ends_at` of T+2h and a second
  `ACTIVATED`; the first closed with `end_reason` `EXPIRED`. Separately, suppressing the device removes its
  device-created activations and events.

### TC-015 Activate then device query matches
- Covers: FR-ANTITHEFT-032, FR-ANTITHEFT-036; UC-ANTITHEFT-006. Level: integration.
- Given an inactive device whose first status query says `active` false, `ends_at` null.
- When it activates and queries.
- Then the query returns the same `active` true and `ends_at` as the `201` body.

### TC-016 Server README documents the route
- Covers: FR-ANTITHEFT-042. Level: documentation check (read of `server/README.md`).
- Given the README after the change.
- When read.
- Then it states: device listener only, fingerprint identity, `201`/`200` with the object, `by` `device` of its
  `ACTIVATED`, that the device neither renews nor deactivates (deactivating from the phone arrives with #140), and
  `401`/`503` with their cause.

## Locator

Fixture: simulated HTTP server answering `GET /anti-theft-status/{device}` and `POST
/anti-theft-status/{device}/activate`; fixed clock; time zone UTC+2 unless stated; `ends_at` `2030-01-01T12:05:00Z`
expected to render `14:05`.

### TC-017 Section structure and single action
- Covers: FR-LOCANTITHEFT-001; UC-LOCANTITHEFT-001. Level: unit (JVM, through the presenter/state holder public
  interface).
- Given the screen in every state (consulting, active, inactive, query failed, activating, activation failed).
- When its presentation is read.
- Then there is a section «Modo antirrobo» with one status line and at most one button, and no other action in the
  screen; opening it requests no permission and changes no setting (existing FR-LOCSTATUS-007 tests still pass).

### TC-018 Spanish texts regardless of locale
- Covers: FR-LOCANTITHEFT-002. Level: unit.
- Given the JVM default locale set to English, then Japanese.
- When each state is presented.
- Then the texts are exactly «Modo antirrobo: consultando…», «Modo antirrobo: activo hasta 14:05», «Modo antirrobo:
  inactivo», «Modo antirrobo: no se pudo consultar», «Modo antirrobo: activando…», «No se pudo activar el modo
  antirrobo», and buttons «Activar modo antirrobo», «Reintentar».

### TC-019 Query on open, consulting state
- Covers: FR-LOCANTITHEFT-003, FR-LOCANTITHEFT-011; UC-LOCANTITHEFT-001. Level: integration (local HTTP server).
- Given the server holds the response until released.
- When the screen opens.
- Then the server received one `GET /anti-theft-status/{device}`; meanwhile the line is «Modo antirrobo: consultando…»
  and no tappable button; before the response, no active/inactive state is shown.

### TC-020 Query on every return to foreground
- Covers: FR-LOCANTITHEFT-003. Level: integration.
- Given the screen opened once (1 GET).
- When it goes to background and returns twice.
- Then the server has received 3 GETs in total, no POST.

### TC-021 Active response, with time and no button
- Covers: FR-LOCANTITHEFT-004, FR-LOCANTITHEFT-015; UC-LOCANTITHEFT-001. Level: integration.
- Given response `{"active": true, "ends_at": "2030-01-01T12:05:00Z"}`, zone UTC+2.
- When the screen opens.
- Then the line is «Modo antirrobo: activo hasta 14:05» and the section has no button and no other action.

### TC-022 Time format and zone
- Covers: FR-LOCANTITHEFT-004. Level: unit.
- Given `ends_at` `2030-01-01T23:59:00Z`, zones UTC and UTC+2, and `2030-01-01T13:07:00Z` in UTC.
- When presented.
- Then «activo hasta 23:59», «activo hasta 01:59» (next day, 24-hour, no date), and «activo hasta 13:07» (never
  «1:07 PM»), whatever the device's 12/24h setting.

### TC-023 Inactive response
- Covers: FR-LOCANTITHEFT-005; UC-LOCANTITHEFT-001. Level: integration.
- Given response `{"active": false, "ends_at": null}`.
- When the screen opens.
- Then line «Modo antirrobo: inactivo» and button «Activar modo antirrobo»; no POST was sent.

### TC-024 Query failures
- Covers: FR-LOCANTITHEFT-006, FR-LOCANTITHEFT-011; UC-LOCANTITHEFT-001. Level: integration.
- Given, one run each: connection refused (no network), no answer for 15 s (injected clock/timeout, no real wait),
  `401`, `500`, `503`, malformed JSON, JSON missing `active`, `active` true with missing `ends_at`.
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
- Given inactive state and the server answering `201` with `{"active": true, "ends_at": "2030-01-01T12:05:00Z"}`.
- When «Activar modo antirrobo» is tapped once.
- Then exactly one `POST /anti-theft-status/{device}/activate` arrives, with no confirmation step in between and no
  credential or extra header besides device identity; while held, the line is «Modo antirrobo: activando…» with no
  tappable button; afterwards «Modo antirrobo: activo hasta 14:05» without a button.

### TC-027 Activation answered 200
- Covers: FR-LOCANTITHEFT-007, FR-LOCANTITHEFT-011. Level: integration.
- Given inactive shown (stale), the server already has an activation and answers `200` with `ends_at` 12:05Z.
- When the button is tapped.
- Then the section shows «activo hasta 14:05» from that response, with no button.

### TC-028 Single in-flight request
- Covers: FR-LOCANTITHEFT-009; UC-LOCANTITHEFT-002. Level: integration.
- Given a held activation request; then a held query (on open).
- When the button/«Reintentar» is tapped 5 more times while in flight, and a return to foreground happens during the
  activation.
- Then the server counts exactly one POST (or one GET for the query) and never two concurrent requests from the
  section; the foreground return during the activation does not start a second request.

### TC-029 Activation failures leave nothing pending
- Covers: FR-LOCANTITHEFT-010, FR-LOCANTITHEFT-011; UC-LOCANTITHEFT-002. Level: integration.
- Given inactive state and, one run each: connection dropped, no answer in 15 s (injected), `401`, `500`, malformed
  body.
- When the button is tapped.
- Then the section shows «No se pudo activar el modo antirrobo» together with «Modo antirrobo: inactivo» and the
  button «Activar modo antirrobo»; then, with the clock advanced and the network restored (server answering success),
  no further request arrives (POST count stays 1, no automatic retry), and nothing is stored in the offline queue.

### TC-030 Retry after failure by tapping again
- Covers: FR-LOCANTITHEFT-010. Level: integration.
- Given a failed activation as in TC-029.
- When the button is tapped again and the server answers `201`.
- Then a second POST arrives and the section shows «activo hasta 14:05» without the failure message.

### TC-031 Never shows state without a server answer
- Covers: FR-LOCANTITHEFT-011. Level: integration.
- Given any failed query or failed activation after a previous active display.
- When the failure happens.
- Then the section never shows «activo» unless the last response said so: after an active response followed by a
  failed re-query on return to foreground, the line is «no se pudo consultar», not the old «activo».

### TC-032 Device identity and no sensitive logs
- Covers: FR-LOCANTITHEFT-012; UC-LOCANTITHEFT-001, UC-LOCANTITHEFT-002. Level: integration.
- Given the simulated server records the request and the capture of the app's log output (fake logger).
- When query and activation (success and failure) run.
- Then both requests go to the device API client built like the other locator requests (same client, TLS identity
  hook and `{device}` id as telemetry requests); the captured logs contain neither the `ends_at` string, nor
  coordinates, nor the fake fingerprint, nor any response body text.

### TC-033 Only status query and activation are ever sent
- Covers: FR-LOCANTITHEFT-015, FR-LOCANTITHEFT-004; UC-LOCANTITHEFT-001/002. Level: integration.
- Given all flows run (open, active, inactive, failure, retry, activate, return to foreground) and the active state
  shown for a long time.
- When the recorded server requests are inspected.
- Then every antitheft request is either `GET /anti-theft-status/{device}` or `POST
  /anti-theft-status/{device}/activate`; no path contains `deactivate` or `renew` and no `DELETE` was received; in
  the active state the presentation exposes no button.

### TC-034 No live refresh while foreground
- Covers: FR-LOCANTITHEFT-001, FR-LOCANTITHEFT-003 (exclusion). Level: integration.
- Given the active state shown, the injected clock advanced past `ends_at`, no lifecycle event.
- When time passes.
- Then no new request arrives and the line stays «activo hasta 14:05» until the next foreground return.

### TC-035 Manual checklist in locator README
- Covers: FR-LOCANTITHEFT-014; UC-LOCANTITHEFT-003. Level: documentation check (read of `apps/locator/README.md`).
- Given the README after the change.
- When read.
- Then the manual checklist has the steps: see status; activate with one tap and see «activo hasta HH:MM» without a
  button plus `ACTIVATED` of `device` in the panel history; mode activated from the panel shows active without a
  button on return; after panel deactivation shows inactive on return; no network shows «no se pudo consultar» and, if
  the network drops on tap, «No se pudo activar el modo antirrobo» with no activation after the network returns.

### TC-036 JVM coverage and build
- Covers: FR-LOCANTITHEFT-013; UC-LOCANTITHEFT-003. Level: build.
- Given the tests TC-017 to TC-034 in JVM, using a local mock server and injected clock and zone, with no device,
  emulator or real waiting.
- When `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` runs.
- Then it passes; the tests assert on requests received (method and path) and on texts and button presented, cover
  consulting, active with time and no button, inactive, query failed, activating, activation failed with nothing
  pending, and one request at a time.

## Coverage matrix

| Requirement | Cases |
|---|---|
| FR-ANTITHEFT-032 | TC-001, TC-015 |
| FR-ANTITHEFT-033 | TC-002, TC-003 |
| FR-ANTITHEFT-034 | TC-006, TC-008 |
| FR-ANTITHEFT-035 | retired (no case) |
| FR-ANTITHEFT-036 | TC-003, TC-004, TC-005, TC-015 |
| FR-ANTITHEFT-037 | TC-010 |
| FR-ANTITHEFT-038 | TC-011 |
| FR-ANTITHEFT-039 | TC-012, TC-013, TC-014 |
| FR-ANTITHEFT-040 | TC-005, TC-007, TC-008 |
| FR-ANTITHEFT-041 | TC-009 |
| FR-ANTITHEFT-042 | TC-016 |
| FR-LOCANTITHEFT-001 | TC-017, TC-034 |
| FR-LOCANTITHEFT-002 | TC-018 |
| FR-LOCANTITHEFT-003 | TC-019, TC-020, TC-025 |
| FR-LOCANTITHEFT-004 | TC-021, TC-022 |
| FR-LOCANTITHEFT-005 | TC-023 |
| FR-LOCANTITHEFT-006 | TC-024, TC-025 |
| FR-LOCANTITHEFT-007 | TC-026, TC-027 |
| FR-LOCANTITHEFT-008 | retired (no case) |
| FR-LOCANTITHEFT-009 | TC-028 |
| FR-LOCANTITHEFT-010 | TC-029, TC-030 |
| FR-LOCANTITHEFT-011 | TC-019, TC-027, TC-029, TC-031 |
| FR-LOCANTITHEFT-012 | TC-032 |
| FR-LOCANTITHEFT-013 | TC-036 |
| FR-LOCANTITHEFT-014 | TC-035 |
| FR-LOCANTITHEFT-015 | TC-021, TC-033 |

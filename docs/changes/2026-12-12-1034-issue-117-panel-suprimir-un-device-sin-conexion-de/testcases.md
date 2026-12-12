# Test cases: delete a device from the panel (#117)

Specification: `docs/specifications/device-deletion/functional.md`. Use cases: `UC-DELETE-001` (delete from the list),
`UC-DELETE-002` (reject a recent device), `UC-DELETE-003` (delete a device that never contacted), `UC-DELETE-004`
(reject the deleted device), `UC-DELETE-005` (enrol again after deleting). Also `FR-ENROL-016`. Feature path:
`feature-path.md`.

## Fixtures and conventions

- **Integration** cases run `device_router` and `panel_router` in process (`tower::ServiceExt::oneshot`) against one
  temporary SQLite database opened with `open_database`, both routers sharing the pool (as `server/tests/common`).
- **Controlled clock.** Time is a boundary. The server's "now" is controlled (the seam is chosen by the technical
  specification / tests stage); where it offers none, the cases seed `created_at` and last-contact values relative to
  a fixed "now" read around the request. "Now" is called `NOW`; `D` = 86 400 000 ms. The 7-day limit is `7·D`
  = 604 800 000 ms. Boundary cases (exactly 7 days) require the controlled clock; if the tests stage cannot get one it
  reports that as blocked instead of weakening them.
- **End-to-end (browser)** cases start the real server on loopback ports with a temporary database seeded with ages
  from the table below, and drive `GET /devices` page of the panel in headless Chrome. Dialogs (confirmation) are
  accepted or dismissed by the test; network is observed, and intercepted only where a case says so.
- **End-to-end (server)** cases use the real binary (`device add`, `serve`).
- Fake values: devices `dev-a`, `dev-b`, `dev-new`; names `Móvil A`, `Móvil <b>B</b>`; fingerprints `FP_A` (64 × `a`),
  `FP_B` (64 × `b`), `FP_C` (64 × `c`), `FP_UNKNOWN` (64 × `f`). Coordinates near `0, 0`.
- "Same rejection as an unenrolled device" = the response (status, content-type, body bytes) equals the response the same
  request gets from device `nobody`, never enrolled.
- "Nothing of the device remains" = after the request, the rows with the device id in `devices`, fixes, samples,
  commands and acks (every table that references a device) are zero, checked by listing the tables of the schema
  (not a hard-coded list) and reading rows by device id; read back additionally through the API (`GET /devices`,
  `/status`, `/locations`).
- Aging table (relative to `NOW`):

  | Case | `created_at` | `last_contact` | Deletable |
  | --- | --- | --- | --- |
  | seen 8 d | any | NOW − 8D | yes |
  | seen 6 d | NOW − 30D | NOW − 6D | no |
  | seen exactly 7 d | NOW − 30D | NOW − 7D | no |
  | seen 7 d + 1 ms | NOW − 30D | NOW − 7D − 1 | yes |
  | never, created 10 d | NOW − 10D | null | yes |
  | never, created 6 d | NOW − 6D | null | no |
  | never, created exactly 7 d | NOW − 7D | null | no |
  | seen 6 d, created 30 d ago | NOW − 30D | NOW − 6D | no (contact wins over old creation) |
  | seen 8 d, created 1 d ago (inconsistent) | NOW − 1D | NOW − 8D | yes (contact wins) |

## Summary

| TC | Level | Covers |
| --- | --- | --- |
| TC-001 | integration | FR-DELETE-001 |
| TC-002 | integration | FR-DELETE-001 |
| TC-003 | integration | FR-DELETE-002 |
| TC-004 | integration | FR-DELETE-003, FR-DELETE-005, UC-DELETE-001 |
| TC-005 | integration | FR-DELETE-003, FR-DELETE-004, UC-DELETE-003 |
| TC-006 | integration | FR-DELETE-003, FR-DELETE-005, UC-DELETE-002 |
| TC-007 | integration | FR-DELETE-006, FR-DELETE-012, UC-DELETE-001 |
| TC-008 | integration | FR-DELETE-007, UC-DELETE-002 |
| TC-009 | integration | FR-DELETE-008 |
| TC-010 | integration | FR-DELETE-009, FR-DELETE-014 |
| TC-011 | integration | FR-DELETE-010 |
| TC-012 | integration | FR-DELETE-011, FR-ENROL-016 |
| TC-013 | integration | FR-DELETE-012, FR-DELETE-013 |
| TC-014 | integration | FR-DELETE-014 |
| TC-015 | integration | FR-DELETE-015 |
| TC-016 | integration | FR-DELETE-016 |
| TC-017 | integration | FR-DELETE-017, UC-DELETE-004 |
| TC-018 | integration | FR-DELETE-018 |
| TC-019 | e2e server | FR-DELETE-019, UC-DELETE-005 |
| TC-020 | integration | FR-DELETE-020 (field), FR-DELETE-003 |
| TC-021 | e2e browser | FR-DELETE-020, UC-DELETE-001, UC-DELETE-002 |
| TC-022 | e2e browser | FR-DELETE-021 |
| TC-023 | e2e browser | FR-DELETE-022 |
| TC-024 | e2e browser | FR-DELETE-023 |
| TC-025 | e2e browser | FR-DELETE-024, FR-DELETE-018, UC-DELETE-001 |
| TC-026 | e2e browser | FR-DELETE-025 |
| TC-027 | e2e browser | FR-DELETE-025 |
| TC-028 | integration | FR-DELETE-026 |
| TC-029 | integration | FR-DELETE-027 |
| TC-030 | e2e server | feature path (recent device not deletable) |
| TC-031 | e2e server | FR-ENROL-016, FR-DELETE-001 |

## Cases

### TC-001 — `device add` stores the enrolment moment
- Covers: FR-DELETE-001. Level: integration (real CLI against temp database).
- Given an empty database and a known wall clock `t0`/`t1` around the call. When `device add dev-a "Móvil A" FP_A`.
  Then the device `dev-a` has a creation moment `c` with `t0 ≤ c ≤ t1` (ms), and with no contact it is not deletable
  in `GET /devices`.
- Corners: two devices added in sequence each get their own moment.

### TC-002 — `set-fingerprint` and `revoke` do not change the enrolment moment
- Covers: FR-DELETE-001. Level: integration.
- Given `dev-a` enrolled, creation moment `c` read back. When `set-fingerprint dev-a FP_B` and then `revoke dev-a`
  (time passing between). Then the creation moment is still exactly `c`.

### TC-003 — Legacy device takes the first-open moment
- Covers: FR-DELETE-002. Level: integration.
- Given a database in the previous schema holding `dev-a` (no creation moment, no contact) and `dev-b` (last contact
  NOW − 30D, no creation moment), opened by the updated server at `t`. When `GET /devices` and a direct delete of each.
  Then `dev-a` has `deletable: false`, delete → `409`; `dev-b` (contact 30 d old) is `deletable: true` and deletes
  with `204`. Corner: opening the database a second time does not move the creation moment of `dev-a`.

### TC-004 — Device with last contact is measured from it
- Covers: FR-DELETE-003, FR-DELETE-005, UC-DELETE-001. Level: integration.
- Given the rows "seen 8 d", "seen 7 d + 1 ms", "seen 8 d, created 1 d ago". When `GET /devices`. Then each is
  `deletable: true`. Includes one revoked device (fingerprint null) seen 8 d: `deletable: true`.

### TC-005 — Device that never contacted is measured from enrolment
- Covers: FR-DELETE-003, FR-DELETE-004, UC-DELETE-003. Level: integration.
- Given "never, created 10 d" and "never, created 6 d". When `GET /devices` and delete of each. Then the first is
  `deletable: true` and answers `204`; the second `deletable: false` and answers `409`. Corner: revoked variant of
  each behaves the same.

### TC-006 — Recent or exact-7-days devices are not deletable
- Covers: FR-DELETE-003, FR-DELETE-005, UC-DELETE-002. Level: integration (controlled clock).
- Given "seen 6 d", "seen exactly 7 d", "never, created exactly 7 d", "seen 6 d, created 30 d ago". When `GET
  /devices` and delete of each. Then all `deletable: false`, all `409`. Corner: 1 ms later (clock advanced) the
  exact-7-days ones become `true`.

### TC-007 — Deleting a deletable device answers 204 and removes it
- Covers: FR-DELETE-006, FR-DELETE-012, UC-DELETE-001. Level: integration.
- Given `dev-a` seen 8 d with 2 fixes, 2 samples, one pending and one acknowledged command. When `POST
  /devices/dev-a/delete` on the panel with an empty body. Then status `204`, empty body, and `GET /devices` lists no
  `dev-a`. Corners: body `{"x":1}` is ignored (same result); header `x-client-cert-sha256: FP_A` and with no header
  give the same response.

### TC-008 — Non-deletable existing device answers 409 and changes nothing
- Covers: FR-DELETE-007, UC-DELETE-002. Level: integration.
- Given `dev-a` seen 6 d with fixes, samples, commands. When delete. Then `409`; the device list, `/status/dev-a`,
  `/locations/dev-a` return exactly what they returned before; the device keeps its fingerprint and last contact.
  Corner: repeated twice, still `409`.

### TC-009 — Unknown or already deleted device answers 404
- Covers: FR-DELETE-008. Level: integration.
- Given `dev-a` seen 8 d and `dev-b` seen 8 d. When delete of `nobody` → `404`, `dev-b` unchanged. Delete `dev-a`
  → `204`; delete `dev-a` again → `404`. Corner: id with odd characters (`../x`, very long) → `404`, nothing deleted.

### TC-010 — Database failure answers 503
- Covers: FR-DELETE-009, FR-DELETE-014. Level: integration (pool closed / table dropped as the fault).
- Given the database unavailable (closed pool). When delete. Then `503`. Corner: also `503` when a fault is raised
  inside the transaction (e.g. a trigger on the `devices` delete that aborts), with the device kept (see TC-014).

### TC-011 — Route is protected like refresh
- Covers: FR-DELETE-010. Level: integration + e2e server.
- Given the panel in the same configuration as `POST /locations/{device}/refresh`. When delete is requested under the
  same access conditions that allow or deny refresh. Then the outcome class (reachable only on the panel listener
  behind the edge login; no device-fingerprint requirement) equals refresh's. Corner: the route is registered through
  the same panel routing as refresh (observable: it answers on port 8081 and not on 8080).

### TC-012 — The route does not exist on the device API
- Covers: FR-DELETE-011, FR-ENROL-016. Level: integration.
- Given `dev-a` seen 8 d enrolled with `FP_A`. When `POST /devices/dev-a/delete` on the device router with
  `x-client-cert-sha256: FP_A`, with another fingerprint and with no header. Then each answers `404` and `dev-a` is
  still in `GET /devices` with all its data. Corner: other methods (`GET`, `DELETE`) on that path → `404`/`405`
  without effect. No device API route creates, changes or revokes a device or its fingerprint: the device router
  serves only `GET /healthz` and `POST /telemetry/{device}` (and the commands routes already specified), checked by
  probing `POST /devices`, `PUT /devices/dev-a` and `POST /devices/dev-a/fingerprint` → `404`.

### TC-013 — Deletion removes everything of the device and nothing of another
- Covers: FR-DELETE-012, FR-DELETE-013. Level: integration.
- Given `dev-a` and `dev-b` both seen 8 d, each with 3 fixes, 3 samples, 2 commands with acks, different
  fingerprints. When delete `dev-a`. Then every table of the schema has zero rows for `dev-a` (including enrolment
  data: id, name, fingerprint, creation moment, last contact). `dev-b` has the same 3 fixes, 3 samples, 2 commands
  and acks, same name, fingerprint, creation moment and last contact as before; `/status/dev-b` and
  `/locations/dev-b` return identical bodies.

### TC-014 — Deletion is all or nothing
- Covers: FR-DELETE-014. Level: integration.
- Given `dev-a` seen 8 d with fixes, samples, commands, acks, and a fault injected after the first rows were deleted
  (a trigger on a later table raising an abort). When delete. Then `503` and every table still holds exactly the
  rows `dev-a` had, `GET /devices` still lists `dev-a` with the same `last_contact`.

### TC-015 — Check and delete are one operation (concurrency)
- Covers: FR-DELETE-015. Level: integration (concurrent requests on one pool, repeated many times).
- Given `dev-a` seen 7 d + 1 ms ago… with the clock such that it is deletable, and a batch ready. When the delete and
  `POST /telemetry/dev-a` with the batch (valid fix and sample, fingerprint `FP_A`) are launched concurrently, over
  N = 50 rounds with fresh devices. Then in each round exactly one of: (delete `409` and the batch `200` stored with
  its fix and sample present) or (delete `204` and the batch `401`, nothing of the device in any table). Never rows
  of fixes/samples/commands without a `devices` row (checked in every round). Corner: a batch accepted just before
  makes the device recent, so delete → `409`.

### TC-016 — Open command connection is closed on deletion
- Covers: FR-DELETE-016. Level: integration with real WebSocket (as `server/tests/ws_*`).
- Given `dev-a` seen 8 d with an open command connection and `dev-b` with another open one. When `dev-a` is deleted
  (`204`). Then the connection of `dev-a` ends with a close within a short wait (2 s), and `dev-b`'s stays open
  (answers a ping). Corner: deleting a device with no open connection → `204` with no error; a refused deletion
  (`409`) leaves its connection open.

### TC-017 — Deleted device is rejected like an unenrolled one
- Covers: FR-DELETE-017, UC-DELETE-004. Level: integration.
- Given `dev-a` (`FP_A`) deleted. When it sends `POST /telemetry/dev-a` with `FP_A` and with `FP_UNKNOWN`,
  `GET /commands/dev-a`, `POST /commands/dev-a/ack`, and opens the command connection. Then each response equals,
  byte for byte, the one `nobody` gets for the same request. No rows appear for `dev-a`. Corner: other device `dev-b`
  with `FP_B` keeps working with `200`; a request with `FP_A` for `dev-b` is rejected as before.

### TC-018 — Deleted device disappears from the panel API
- Covers: FR-DELETE-018. Level: integration + e2e browser for the page.
- Given `dev-a` deleted. When `GET /devices`, `GET /status/dev-a`, `GET /locations/dev-a`, its stops route and
  `POST /locations/dev-a/refresh`. Then the list has no `dev-a`; the others answer `404`; refresh creates no command.
  In the browser, `GET /map/dev-a` shows the device-does-not-exist message (FR-MAP-020) and makes no periodic requests.

### TC-019 — Enrolling again after deleting
- Covers: FR-DELETE-019, UC-DELETE-005. Level: e2e server (CLI + database).
- Given `dev-a` (`FP_A`) with fixes, samples, commands and last contact, deleted. When `device add dev-a "Móvil A2"
  FP_A` (same fingerprint), and in a second run (after deleting again) `device add dev-a "Móvil A3" FP_C`. Then each
  succeeds; the new device lists with last contact `null`, `deletable: false`, no fixes (`/locations/dev-a` empty),
  no samples (`/status/dev-a` without sample), no commands; its creation moment is that of the new `device add`
  (within `t0..t1`). With `FP_A` the new device is accepted at `POST /telemetry`. `FP_A` can also enrol `dev-new`
  after deleting `dev-a`. Corner: adding the id while it exists still fails as before.

### TC-020 — `deletable` field in the list
- Covers: FR-DELETE-020 (data), FR-DELETE-003. Level: integration.
- Given devices of the aging table. When `GET /devices`. Then every element has the boolean `deletable` with the
  values of the table; existing fields of FR-DEVLIST-001 are still present; `deletable` is computed against the
  server time at response (advance the clock across the limit between two requests: `false` then `true`).

### TC-021 — **Suprimir** shown only for deletable devices
- Covers: FR-DELETE-020, UC-DELETE-001, UC-DELETE-002. Level: e2e browser (normal and narrow 360 px viewport).
- Given `dev-a` seen 8 d, `dev-b` seen 6 d, `dev-c` seen exactly 7 d. When the list is open. Then only the entry of
  `dev-a` has a **Suprimir** control; the other two have none. Corners: the control is reachable and activatable with
  the keyboard (Tab, Enter) and is not cut off at 360 px; an empty list shows no control.

### TC-022 — Confirmation text
- Covers: FR-DELETE-021. Level: e2e browser.
- Given `dev-a` named `Móvil <b>B</b>` seen 8 d. When **Suprimir** is pressed. Then a confirmation appears whose text
  contains the literal `Móvil <b>B</b>` (as text, no bold element injected), says all its data is deleted and that it
  cannot be undone, and reminds to revoke its certificate in Cloudflare, which the server does not do. No request to
  `/devices/dev-a/delete` has been sent at that point; the list is unchanged.

### TC-023 — Cancel sends nothing
- Covers: FR-DELETE-022. Level: e2e browser.
- Given the confirmation shown. When it is dismissed. Then zero requests to any `/delete` path are observed, the
  list still shows `dev-a` and **Suprimir`, and no extra `GET /devices` is required. Corner: dismissing twice in a row
  still sends nothing.

### TC-024 — Action disabled while waiting
- Covers: FR-DELETE-023. Level: e2e browser (the delete response is held by interception).
- Given confirmation accepted and the response pending. Then the **Suprimir** of `dev-a` is disabled/ignored; clicking
  it again (and pressing Enter on it) sends no second request (exactly one `POST` observed). Another device's
  **Suprimir** stays usable. After the response, the state resolves per TC-025/TC-026.

### TC-025 — Success reloads the list
- Covers: FR-DELETE-024, FR-DELETE-018, UC-DELETE-001. Level: e2e browser, real server.
- Given `dev-a` seen 8 d, `dev-b` seen 8 d (both with data). When **Suprimir** of `dev-a` is accepted. Then one `POST
  /devices/dev-a/delete` answered `204`, the list is reloaded and shows `dev-b` but not `dev-a`, no error message; the
  map page of `dev-a` says the device does not exist; the database holds no row of `dev-a` and all of `dev-b`.

### TC-026 — Non-204 response shows the error and reloads
- Covers: FR-DELETE-025. Level: e2e browser (real server, with the device made recent before confirming).
- Given `dev-a` listed deletable, then it contacts the server (batch accepted) before confirming. When confirmed.
  Then the server answers `409`, the panel shows exactly «No se ha podido suprimir el device.», reloads the list
  (`dev-a` is still there, now without **Suprimir**). Corners: forced `404` (device removed meanwhile) and `503`
  responses by interception give the same message, with the list reloaded and without `dev-a` for the 404 case.

### TC-027 — Network error shows the error and reloads
- Covers: FR-DELETE-025. Level: e2e browser (request aborted by interception).
- Given confirmation accepted and the delete request failing at network level. Then the message «No se ha podido
  suprimir el device.» appears, the list is reloaded (a new `GET /devices` observed), `dev-a` is still listed and the
  control is usable again. Corner: if the reload fails too, the message stays and the page remains operable.

### TC-028 — README documents the route and the field
- Covers: FR-DELETE-026. Level: integration (reads `server/README.md`).
- Given the README. Then it names `POST /devices/{device}/delete`, the panel listener (8081), the 7-day rule (exactly
  7 days not enough), what is deleted, each of `204`, `404`, `409`, `503` with its cause, and `deletable` in
  `GET /devices`; examples use fake ids and fingerprints only (no 64-hex fingerprint other than the obvious
  repeated-character ones).

### TC-029 — OPERATIONS documents Cloudflare revocation
- Covers: FR-DELETE-027. Level: integration (reads `docs/OPERATIONS.md`).
- Given the document. Then it states that deleting a device does not revoke its certificate at the Cloudflare CA and
  describes the manual steps to revoke it there.

### TC-030 — Feature path: recent device is not deletable
- Covers: feature-path.md, FR-DELETE-007, FR-DELETE-005. Level: e2e server (real server, device `dev-test` enrolled).
- Given the freshly enrolled device. Steps: list shows `deletable: false`; the device sends a batch with a fix and a
  sample → success; delete → `409`; list again `deletable: false` with last contact set; status shows last contact
  and the sample; another batch is accepted.

### TC-031 — Deletion after the CLI add leaves enrolment rules intact
- Covers: FR-ENROL-016, FR-DELETE-001. Level: e2e server.
- Given the server running with `dev-a`. When the panel deletes it (seeded old) and the device API is probed for any
  route that creates or changes a device or fingerprint. Then none exists (`404`); the only way to get `dev-a` back is
  `device add`, and the deletion did not alter the fingerprint of `dev-b` (still `FP_B`).

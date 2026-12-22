# Test cases: delete a device from the panel (#117), component `server`

Specification: `docs/specifications/device-deletion/functional.md`; contract: `docs/specifications/device-deletion/contract.md`.
Use cases: `UC-DELETE-001` … `UC-DELETE-005`. Also `FR-ENROL-016`, `FR-DEVLIST-001` (field added).
The whole change is the component `server` (Rust server and the panel page `server/static/devices.js`), so this file takes
all the cases `TC-001` … `TC-031` of the whole-change catalogue
(`docs/changes/2026-12-12-1034-issue-117-panel-suprimir-un-device-sin-conexion-de/testcases.md`) with the same numbers,
fixtures, aging table and conventions (`NOW`, `D` = 86 400 000 ms, fake ids `dev-a`, `dev-b`, fingerprints `FP_A` …).
The cases below restate each Given / When / Then in short form and add the contract cases `TC-032` … `TC-040`.

Conventions repeated here: integration cases run `device_router` and `panel_router` in process against one temporary
SQLite database; the clock is a controlled seam (exact-7-day cases need it, otherwise the tests stage reports blocked
instead of weakening them); "nothing of the device remains" is checked over every table of the schema, listed from the
schema, by device id; "same rejection as an unenrolled device" is byte equality with the response for never-enrolled `nobody`.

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
| TC-018 | integration + e2e browser | FR-DELETE-018 |
| TC-019 | e2e server | FR-DELETE-019, UC-DELETE-005 |
| TC-020 | integration | FR-DELETE-020 (field), FR-DELETE-003, FR-DEVLIST-001 |
| TC-021 | e2e browser | FR-DELETE-020, UC-DELETE-001, UC-DELETE-002 |
| TC-022 | e2e browser | FR-DELETE-021 |
| TC-023 | e2e browser | FR-DELETE-022 |
| TC-024 | e2e browser | FR-DELETE-023 |
| TC-025 | e2e browser | FR-DELETE-024, FR-DELETE-018, UC-DELETE-001 |
| TC-026 | e2e browser | FR-DELETE-025 |
| TC-027 | e2e browser | FR-DELETE-025 |
| TC-028 | integration | FR-DELETE-026 |
| TC-029 | integration | FR-DELETE-027 |
| TC-030 | e2e server | feature path (recent device not deletable), FR-DELETE-005, FR-DELETE-007 |
| TC-031 | e2e server | FR-ENROL-016, FR-DELETE-001 |
| TC-032 | integration, contract | FR-DELETE-006, FR-DELETE-020 |
| TC-033 | integration, contract | FR-DELETE-006, FR-DELETE-012 |
| TC-034 | integration, contract | FR-DELETE-008 |
| TC-035 | integration, contract | FR-DELETE-007 |
| TC-036 | integration, contract | FR-DELETE-009, FR-DELETE-014 |
| TC-037 | integration, contract | FR-DELETE-011 |
| TC-038 | integration, contract | FR-DELETE-003 |
| TC-039 | e2e browser, contract | FR-DELETE-021, FR-DELETE-024 |
| TC-040 | e2e browser, contract | FR-DELETE-020, FR-DELETE-025 |

## Cases

### TC-001 — `device add` stores the enrolment moment
- Covers: FR-DELETE-001. Level: integration (CLI against a temp database).
- Given an empty database and wall clock reads `t0`, `t1` around the call. When `device add dev-a "Móvil A" FP_A`.
  Then the creation moment `c` of `dev-a` satisfies `t0 ≤ c ≤ t1` (ms) and `GET /devices` shows `deletable: false`.
- Corners: two devices added in sequence each get their own moment.

### TC-002 — `set-fingerprint` and `revoke` keep the enrolment moment
- Covers: FR-DELETE-001. Level: integration.
- Given `dev-a` enrolled, `c` read back. When `set-fingerprint dev-a FP_B`, then `revoke dev-a`, with time between.
  Then the creation moment is exactly `c`.

### TC-003 — Legacy device takes the first-open moment
- Covers: FR-DELETE-002. Level: integration.
- Given a database in the previous schema with `dev-a` (no contact) and `dev-b` (contact NOW − 30D), opened by the
  updated server at `t`. When `GET /devices` and delete of each. Then `dev-a` `deletable: false`, delete `409`;
  `dev-b` `deletable: true`, delete `204`. Corner: opening again does not move `dev-a`'s creation moment.

### TC-004 — Device with contact is measured from it
- Covers: FR-DELETE-003, FR-DELETE-005, UC-DELETE-001. Level: integration.
- Given "seen 8 d", "seen 7 d + 1 ms", "seen 8 d, created 1 d ago", and a revoked device seen 8 d. When `GET /devices`.
  Then all four `deletable: true`.

### TC-005 — Never-contacted device is measured from enrolment
- Covers: FR-DELETE-003, FR-DELETE-004, UC-DELETE-003. Level: integration.
- Given "never, created 10 d" and "never, created 6 d" (and revoked variants). When `GET /devices` and delete of each.
  Then 10 d: `deletable: true`, `204`; 6 d: `deletable: false`, `409`; revoked variants behave the same.

### TC-006 — Recent or exactly-7-days devices are not deletable
- Covers: FR-DELETE-003, FR-DELETE-005, UC-DELETE-002. Level: integration (controlled clock).
- Given "seen 6 d", "seen exactly 7 d", "never, created exactly 7 d", "seen 6 d, created 30 d ago". When `GET /devices`
  and delete of each. Then all `deletable: false`, all `409`. Corner: clock advanced 1 ms, the exact-7-day ones become `true`.

### TC-007 — Deleting a deletable device answers 204 and removes it
- Covers: FR-DELETE-006, FR-DELETE-012, UC-DELETE-001. Level: integration.
- Given `dev-a` seen 8 d with 2 fixes, 2 samples, one pending and one acknowledged command. When `POST
  /devices/dev-a/delete` on the panel, empty body. Then `204`, empty body, `GET /devices` has no `dev-a`.
- Corners: body `{"x":1}` ignored; header `x-client-cert-sha256: FP_A` and no header give the same response.

### TC-008 — Non-deletable existing device answers 409 and changes nothing
- Covers: FR-DELETE-007, UC-DELETE-002. Level: integration.
- Given `dev-a` seen 6 d with fixes, samples, commands. When delete. Then `409`; `GET /devices`, `/status/dev-a`,
  `/locations/dev-a` return what they returned before; fingerprint and last contact kept. Corner: twice → `409` both.

### TC-009 — Unknown or already deleted device answers 404
- Covers: FR-DELETE-008. Level: integration.
- Given `dev-a`, `dev-b` seen 8 d. When delete `nobody` → `404`, `dev-b` unchanged; delete `dev-a` → `204`, again → `404`.
  Corner: ids `../x`, `%zz` (undecodable) and a 5 000-character id → `404`, nothing deleted.

### TC-010 — Database failure answers 503
- Covers: FR-DELETE-009, FR-DELETE-014. Level: integration.
- Given a closed pool. When delete. Then `503`. Corner: also `503` when a trigger aborts the `devices` delete, device kept.

### TC-011 — Route is protected like refresh
- Covers: FR-DELETE-010. Level: integration + e2e server.
- Given the panel configured as for `POST /locations/{device}/refresh`. When delete is requested under the same access
  conditions. Then the outcome class equals refresh's: answers on port 8081, needs no device fingerprint, and is not
  answered on 8080.

### TC-012 — The route does not exist on the device API
- Covers: FR-DELETE-011, FR-ENROL-016. Level: integration.
- Given `dev-a` seen 8 d with `FP_A`. When `POST /devices/dev-a/delete` on the device router with `FP_A`, with another
  fingerprint, and with no header. Then each `404`; `dev-a` still listed with all data. Corners: `GET`/`DELETE` on it →
  `404`/`405` without effect; `POST /devices`, `PUT /devices/dev-a`, `POST /devices/dev-a/fingerprint` → `404`.

### TC-013 — Deletion removes everything of the device and nothing of another
- Covers: FR-DELETE-012, FR-DELETE-013. Level: integration.
- Given `dev-a`, `dev-b` seen 8 d, each with 3 fixes, 3 samples, 2 commands with acks. When delete `dev-a`. Then every
  schema table has zero rows for `dev-a`; `dev-b` keeps the same 3/3/2 rows, acks, name, fingerprint, creation moment,
  last contact; `/status/dev-b` and `/locations/dev-b` bodies identical to before.

### TC-014 — Deletion is all or nothing
- Covers: FR-DELETE-014. Level: integration.
- Given `dev-a` seen 8 d with data and a trigger on a later table that aborts after earlier rows were deleted. When
  delete. Then `503`, every table holds exactly the previous rows of `dev-a`, `GET /devices` lists it with the same `last_contact`.

### TC-015 — Check and delete are one operation (concurrency)
- Covers: FR-DELETE-015. Level: integration (concurrent, 50 rounds, fresh devices).
- Given `dev-a` deletable and a valid batch ready. When delete and `POST /telemetry/dev-a` (`FP_A`) run concurrently.
  Then each round is exactly one of: delete `409` and batch `200` with fix and sample stored; or delete `204` and batch
  `401` with nothing of the device anywhere. Never rows of fixes/samples/commands without a `devices` row.

### TC-016 — Open command connection is closed on deletion
- Covers: FR-DELETE-016. Level: integration with real WebSocket.
- Given `dev-a` (seen 8 d) and `dev-b` each with an open command connection. When `dev-a` is deleted (`204`). Then
  `dev-a`'s connection ends with a close within 2 s and `dev-b`'s still answers a ping. Corners: no open connection →
  `204`; refused deletion (`409`) leaves the connection open.

### TC-017 — Deleted device is rejected like an unenrolled one
- Covers: FR-DELETE-017, UC-DELETE-004. Level: integration.
- Given `dev-a` (`FP_A`) deleted. When `POST /telemetry/dev-a` with `FP_A` and `FP_UNKNOWN`, `GET /commands/dev-a`,
  `POST /commands/dev-a/ack`, and the command connection are tried. Then each response equals byte for byte the one
  `nobody` gets; no rows appear for `dev-a`. Corner: `dev-b` (`FP_B`) still gets `200`; `FP_A` for `dev-b` is rejected as before.

### TC-018 — Deleted device disappears from the panel
- Covers: FR-DELETE-018. Level: integration + e2e browser.
- Given `dev-a` deleted. When `GET /devices`, `/status/dev-a`, `/locations/dev-a`, its stops route,
  `POST /locations/dev-a/refresh`. Then the list lacks `dev-a`; the rest `404`; refresh creates no command. In the
  browser `GET /map/dev-a` shows the device-does-not-exist message (FR-MAP-020) and makes no periodic requests.

### TC-019 — Enrolling again after deleting
- Covers: FR-DELETE-019, UC-DELETE-005. Level: e2e server (CLI + database).
- Given `dev-a` (`FP_A`) with data, deleted. When `device add dev-a "Móvil A2" FP_A`, and after another deletion
  `device add dev-a "Móvil A3" FP_C`. Then each succeeds; the new device has `last_contact: null`, `deletable: false`,
  empty `/locations/dev-a`, no sample in `/status/dev-a`, no commands, creation moment within `t0..t1`; `FP_A` is
  accepted at `POST /telemetry` for the first re-add; `FP_A` can enrol `dev-new` after deleting `dev-a`. Corner: adding
  an existing id still fails as before.

### TC-020 — `deletable` field in the list
- Covers: FR-DELETE-020 (data), FR-DELETE-003, FR-DEVLIST-001. Level: integration.
- Given the devices of the aging table. When `GET /devices`. Then each element has boolean `deletable` as the table says
  and still has `id`, `name`, `revoked`, `last_contact`; no fingerprint appears. Advancing the clock across the limit
  between two requests turns `false` into `true`.

### TC-021 — **Suprimir** only for deletable devices
- Covers: FR-DELETE-020, UC-DELETE-001, UC-DELETE-002. Level: e2e browser (normal and 360 px).
- Given `dev-a` seen 8 d, `dev-b` seen 6 d, `dev-c` seen exactly 7 d. When the list opens. Then only `dev-a` has a
  **Suprimir** control. Corners: reachable and activatable with Tab and Enter; not cut off at 360 px; empty list shows none.

### TC-022 — Confirmation text
- Covers: FR-DELETE-021. Level: e2e browser.
- Given `dev-a` named `Móvil <b>B</b>` seen 8 d. When **Suprimir** is pressed. Then the confirmation contains the
  literal `Móvil <b>B</b>` as text, says all its data is deleted and it cannot be undone, and reminds to revoke the
  certificate in Cloudflare (the server does not). No `/delete` request has been sent; the list is unchanged.

### TC-023 — Cancel sends nothing
- Covers: FR-DELETE-022. Level: e2e browser.
- Given the confirmation shown. When dismissed (also twice in a row). Then zero `/delete` requests, `dev-a` and its
  **Suprimir** still listed.

### TC-024 — Action disabled while waiting
- Covers: FR-DELETE-023. Level: e2e browser (response held by interception).
- Given confirmation accepted, response pending. Then `dev-a`'s **Suprimir** is disabled; a click and Enter send no
  second request (exactly one `POST`); another device's **Suprimir** stays usable.

### TC-025 — Success reloads the list
- Covers: FR-DELETE-024, FR-DELETE-018, UC-DELETE-001. Level: e2e browser, real server.
- Given `dev-a`, `dev-b` seen 8 d with data. When **Suprimir** of `dev-a` is accepted. Then one `POST
  /devices/dev-a/delete` answered `204`, the list reloads showing `dev-b` only, no error message; `/map/dev-a` says
  the device does not exist; the database has no row of `dev-a` and all rows of `dev-b`.

### TC-026 — Non-204 response shows the error and reloads
- Covers: FR-DELETE-025. Level: e2e browser (real server).
- Given `dev-a` listed deletable, then a batch accepted before confirming. When confirmed. Then `409`, the message is
  exactly «No se ha podido suprimir el device.», the list reloads with `dev-a` without **Suprimir**. Corners: forced
  `404` (list reloaded without `dev-a`) and `503` give the same message.

### TC-027 — Network error shows the error and reloads
- Covers: FR-DELETE-025. Level: e2e browser (request aborted).
- Given confirmation accepted and the request failing at network level. Then the message appears, a new `GET /devices`
  is observed, `dev-a` is still listed, the control is usable again. Corner: if the reload fails too, the message stays.

### TC-028 — README documents the route and the field
- Covers: FR-DELETE-026. Level: integration (reads `server/README.md`).
- Given the README. Then it names `POST /devices/{device}/delete`, the panel listener (8081), the 7-day rule (exactly
  7 days is not enough), what is deleted, `204`/`404`/`409`/`503` with their causes, and `deletable` in `GET /devices`;
  examples use fake ids and only obvious repeated-character fingerprints.

### TC-029 — OPERATIONS documents Cloudflare revocation
- Covers: FR-DELETE-027. Level: integration (reads `docs/OPERATIONS.md`).
- Given the document. Then it states that deleting a device does not revoke its certificate at the Cloudflare CA and
  lists the manual steps to revoke it. (The document is outside this component's editable paths: if the docs stage did
  not deliver it, the tests stage reports it instead of weakening the case.)

### TC-030 — Feature path: recent device is not deletable
- Covers: feature path, FR-DELETE-005, FR-DELETE-007. Level: e2e server (device `dev-test`).
- Given a freshly enrolled device. Steps: list shows `deletable: false`; the device sends a batch with a fix and a
  sample → success; delete → `409`; list again `deletable: false` with last contact set; status shows last contact and
  the sample; another batch is accepted.

### TC-031 — Deletion leaves enrolment rules intact
- Covers: FR-ENROL-016, FR-DELETE-001. Level: e2e server.
- Given the server running with `dev-a` (seeded old) and `dev-b` (`FP_B`). When the panel deletes `dev-a` and the device
  API is probed for routes that create or change a device or fingerprint. Then all `404`; the only way back is
  `device add`; `dev-b` still has `FP_B`.

## Contract cases (derived from `contract.md`)

Each states the exact wire values of the contract. Use fake ids; the clock is controlled.

### TC-032 — Contract: `GET /devices` shape and headers
- Covers: FR-DELETE-006, FR-DELETE-020. Level: integration, contract (provider).
- Given `dev-a` named `Phone A`, not revoked, `last_contact` 1700000000000, with `NOW` 8 days later. When `GET /devices`
  on the panel. Then `200`, `Cache-Control: no-store`, `Content-Type: application/json`, and the body is exactly
  `{"devices":[{"id":"dev-a","name":"Phone A","revoked":false,"last_contact":1700000000000,"deletable":true}]}`
  (parsed JSON equality; no other fields, no fingerprint). Corners: ordering by name ignoring ASCII case, then id;
  `last_contact: null` for a never-seen device; `503` with body `database unavailable\n` on a closed pool.

### TC-033 — Contract: `204` on delete, empty body
- Covers: FR-DELETE-006, FR-DELETE-012. Level: integration, contract (provider).
- Given deletable `dev-a`. When `POST /devices/dev-a/delete` (no body, no headers). Then status `204`, body zero
  bytes; a repeat is `404` (not idempotent by status). Corner: percent-encoded id `dev%2Da` and an id with a space
  (`dev%20x`, enrolled) resolve to the decoded id and delete it.

### TC-034 — Contract: `404 device not found`
- Covers: FR-DELETE-008. Level: integration, contract (provider).
- Given no device `ghost`. When `POST /devices/ghost/delete`, and after a successful delete the same again, and with
  an undecodable id (`%ff%fe`). Then each is `404` with the body exactly `device not found\n`.

### TC-035 — Contract: `409 device not deletable`
- Covers: FR-DELETE-007. Level: integration, contract (provider).
- Given `dev-recent` with last contact 1 d ago. When `POST /devices/dev-recent/delete`. Then `409`, body exactly
  `device not deletable\n`, and every table is byte-identical before and after (nothing written). Corner: never-seen
  device created exactly 7 d ago → `409`.

### TC-036 — Contract: `503 database unavailable`
- Covers: FR-DELETE-009, FR-DELETE-014. Level: integration, contract (provider).
- Given a database fault (closed pool; separately a trigger aborting mid-transaction). When `POST
  /devices/dev-a/delete`. Then `503`, body exactly `database unavailable\n`, and after the trigger case the device and
  all its rows are intact (rolled back).

### TC-037 — Contract: route absent on the device listener
- Covers: FR-DELETE-011. Level: integration, contract (provider).
- Given `dev-a` deletable. When `POST /devices/dev-a/delete` on `device_router`. Then `404` and `dev-a` is untouched.
  Corner: body and headers on the panel request (`x-client-cert-sha256`, any body) are ignored: same `204`.

### TC-038 — Contract: `deletable` rule is strictly greater than 604 800 000 ms
- Covers: FR-DELETE-003. Level: integration, contract (provider).
- Given controlled `NOW`; devices with `NOW − COALESCE(last_contact, created_at)` of 604 800 000 (exact), 604 800 001,
  604 799 999, one with contact set and `created_at` older, one with `last_contact` null. When `GET /devices`. Then
  `deletable` is `false`, `true`, `false`, measured from contact, measured from `created_at` respectively. Corner: `now`
  is read once per request (two devices with identical ages within one response give the same value).

### TC-039 — Contract: page request and success handling
- Covers: FR-DELETE-021, FR-DELETE-024. Level: e2e browser, contract (consumer).
- Given a deletable device with id `dev a/ñ?` listed. When the confirmation is accepted. Then the observed request is
  `POST /devices/dev%20a%2F%C3%B1%3F/delete` (encodeURIComponent of the id) with no body requirement; on a `204` the
  page requests `GET /devices` again and shows the updated list.

### TC-040 — Contract: page parses `deletable` strictly
- Covers: FR-DELETE-020, FR-DELETE-025. Level: e2e browser, contract (consumer).
- Given `GET /devices` intercepted to return the contract example with `deletable: true` for `dev-a` and `deletable:
  false` for `dev-b`, and a variant where `deletable` is missing or the string `"true"`. When the list renders. Then
  **Suprimir** appears only for `dev-a` (`=== true`) and never for the missing or string variants; a delete answered
  `409`, `404` or `503` shows «No se ha podido suprimir el device.» and triggers a new `GET /devices`.

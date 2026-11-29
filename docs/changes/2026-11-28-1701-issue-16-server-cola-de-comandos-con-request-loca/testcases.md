# Test cases: command queue with REQUEST_LOCATION, query and ack (#16)

Specification: `docs/specifications/command-queue/functional.md`. Use cases: `UC-COMMAND-001`
(refresh from the panel), `UC-COMMAND-002` (device queries its commands), `UC-COMMAND-003` (device
acks a command).

## Fixtures and conventions

- **Integration** cases run `device_router` and `panel_router` in process (`tower::ServiceExt::oneshot`)
  against one temporary SQLite database opened with `open_database`, both routers sharing the pool,
  as in `server/tests/health.rs`. **End-to-end** cases start the real `Server` on port `0` and talk
  HTTP/1.1 over TCP to both listeners.
- Devices are enrolled and revoked through the enrolment interface delivered by #12 (blocking issue);
  the 401 reference response comes from `POST /telemetry/{device}` delivered by #12.
- Example values, obviously fake: devices `dev-a` and `dev-b`; fingerprints `FP_A` and `FP_B`
  (e.g. 64 × `a` and 64 × `b`, in whatever format #12 accepts); `FP_UNKNOWN` (64 × `f`) is enrolled
  for no device. The fingerprint header is the configured default `x-client-cert-sha256`.
- "Command object" means a JSON object whose key set is exactly `{id, type, status, created_at}`.
- "Identical response" means same status code, same `content-type` and same body bytes.
- State is verified through the public routes only: a command still `pending` is one the next
  `GET /commands/{device}` delivers; a command still `sent` is one an `ok` ack moves to `ok` with
  `200`; a command already `ok` answers a `error` ack with `409`.

## Summary

| TC | Title | FR | UC | Level |
| --- | --- | --- | --- | --- |
| TC-001 | Feature path over both real listeners | 004, 005, 006, 010, 011, 012, 015 | 001, 002, 003 | end-to-end |
| TC-002 | Refresh creates a pending REQUEST_LOCATION command | 004 | 001 | integration |
| TC-003 | Refresh works for a revoked device | 004 | 001 | integration |
| TC-004 | Repeated refresh returns the same pending command | 005 | 001 (A1) | integration |
| TC-005 | Refresh after delivery creates a new command | 006, 011 | 001 (A2), 002 (A2) | integration |
| TC-006 | Refresh after an ok or error ack creates a new command | 006 | 001 (A2), 003 | integration |
| TC-007 | Simultaneous refreshes leave one pending command | 007 | 001 (A3) | integration |
| TC-008 | Refresh of an unknown device is 404 and creates nothing | 008 | 001 (E1) | integration |
| TC-009 | Refresh ignores the body and the fingerprint header | 009 | 001 (A4) | integration |
| TC-010 | Refresh does not exist on the device API | 020 | 001 (E2) | integration |
| TC-011 | Query delivers the pending command as sent | 010, 011 | 002 | integration |
| TC-012 | Query orders commands by created_at, then id | 010 | 002 | integration |
| TC-013 | Query with no commands returns an empty list | 012 | 002 (A1) | integration |
| TC-014 | A second query does not deliver again | 011, 012 | 002 (A2) | integration |
| TC-015 | Query returns only the route device's commands | 013 | 002 (A4) | integration |
| TC-016 | Simultaneous queries deliver each command once | 014 | 002 (A3) | integration |
| TC-017 | Ack ok moves a sent command to ok; extra fields ignored | 015 | 003 | integration |
| TC-018 | Ack error moves a sent command to error | 015 | 003 | integration |
| TC-019 | A repeated ack with the same status succeeds unchanged | 016 | 003 (A1) | integration |
| TC-020 | Ack of a pending command is 409 | 017 | 003 (E4) | integration |
| TC-021 | Ack with the opposite final status is 409 | 017 | 003 (E4) | integration |
| TC-022 | Ack of an unknown or foreign id is an identical 404 | 018 | 003 (E3) | integration |
| TC-023 | Ack with an invalid body is 400 and changes nothing | 019 | 003 (E2) | integration |
| TC-024 | Query without a valid identity is an identical 401 | 001 | 002 (E1) | integration |
| TC-025 | Ack without a valid identity is an identical 401 | 001 | 003 (E1) | integration |
| TC-026 | Identity is checked before the body and the command id | 002 | 003 (E1) | integration |
| TC-027 | A 401 request changes no command | 003 | 002 (E1), 003 (E1) | integration |
| TC-028 | Device routes do not exist on the panel | 021 | 002 (E2), 003 (E5) | integration |
| TC-029 | Database failure is 503 and leaves no partial change | 022 | 001 (E3), 002 (E3), 003 (E6) | integration |
| TC-030 | README documents routes, command and ack | 023 | 002, 003 | inspection |

## Cases

### TC-001: Feature path over both real listeners

- Covers: FR-COMMAND-004, 005, 006, 010, 011, 012, 015; UC-COMMAND-001, 002, 003. Level: end-to-end.
- Given the real server running on two loopback ports and `dev-a` enrolled with `FP_A`.
- When, over TCP: (1) `POST /locations/dev-a/refresh` on the panel; (2) the same again;
  (3) `GET /commands/dev-a` on the device API with `x-client-cert-sha256: FP_A`; (4) the same GET
  again; (5) `POST /commands/dev-a/ack` with `FP_A` and `{"id": <id from 1>, "status": "ok"}`;
  (6) `POST /locations/dev-a/refresh` on the panel.
- Then (1) is `201` with a command object, `type` `"REQUEST_LOCATION"`, `status` `"pending"`;
  (2) is `200` with the same `id` and `created_at` and `status` `"pending"`; (3) is `200` with
  `{"commands": [ ... ]}` holding exactly one command, that `id`, `status` `"sent"`; (4) is `200` with
  body `{"commands":[]}`; (5) is `200` with that `id` and `status` `"ok"`; (6) is `201`, `status`
  `"pending"`, and an `id` different from the one in (1).

### TC-002: Refresh creates a pending REQUEST_LOCATION command

- Covers: FR-COMMAND-004; UC-COMMAND-001. Level: integration.
- Given `dev-a` enrolled with `FP_A` and no commands; `t0` = system time in ms read just before the
  request.
- When `POST /locations/dev-a/refresh` on the panel router with an empty body.
- Then status `201`; body is a command object with `type` `"REQUEST_LOCATION"`, `status`
  `"pending"`, `id` an integer ≥ 1, and `created_at` an integer with `t0 ≤ created_at ≤ t1` (`t1` read
  just after the response).
- Corner cases: response has no fields beyond the four.

### TC-003: Refresh works for a revoked device

- Covers: FR-COMMAND-004; UC-COMMAND-001. Level: integration.
- Given `dev-a` enrolled with `FP_A` and then revoked.
- When `POST /locations/dev-a/refresh` on the panel.
- Then status `201` with `type` `"REQUEST_LOCATION"` and `status` `"pending"`.

### TC-004: Repeated refresh returns the same pending command

- Covers: FR-COMMAND-005; UC-COMMAND-001 A1. Level: integration.
- Given `dev-a` enrolled; a first refresh answered `201` with command `C`.
- When `POST /locations/dev-a/refresh` is sent twice more, one after the other.
- Then both answers are `200` with a body equal to `C` (same `id`, `type`, `status` `"pending"`,
  `created_at`); a following `GET /commands/dev-a` with `FP_A` returns exactly one command, `C.id`.
- Corner cases: repeated action (three calls).

### TC-005: Refresh after delivery creates a new command

- Covers: FR-COMMAND-006, FR-COMMAND-011; UC-COMMAND-001 A2, UC-COMMAND-002 A2. Level: integration.
- Given `dev-a` enrolled; a refresh created `C1`; `GET /commands/dev-a` with `FP_A` delivered `C1`.
- When `POST /locations/dev-a/refresh` on the panel, then `GET /commands/dev-a` with `FP_A`.
- Then the refresh is `201`, `status` `"pending"`, `id` ≠ `C1.id`; the GET returns exactly one
  command, with the new `id` (not `C1.id`), `status` `"sent"`.

### TC-006: Refresh after an ok or error ack creates a new command

- Covers: FR-COMMAND-006; UC-COMMAND-001 A2, UC-COMMAND-003. Level: integration.
- Given, for each final status `ok` and `error` in its own database: `dev-a` enrolled, a command `C1`
  created, delivered and acked with that status (`200`).
- When `POST /locations/dev-a/refresh` on the panel.
- Then `201`, `status` `"pending"`, `id` ≠ `C1.id`.

### TC-007: Simultaneous refreshes leave one pending command

- Covers: FR-COMMAND-007; UC-COMMAND-001 A3. Level: integration (multi-thread runtime, file-backed
  pool with several connections).
- Given `dev-a` enrolled with no commands.
- When 10 `POST /locations/dev-a/refresh` requests are started at once on clones of the panel router
  and all awaited.
- Then exactly one answer is `201` and the other nine are `200`; all ten bodies carry the same `id`;
  a following `GET /commands/dev-a` with `FP_A` returns exactly one command, with that `id`.
- Corner cases: concurrency.

### TC-008: Refresh of an unknown device is 404 and creates nothing

- Covers: FR-COMMAND-008; UC-COMMAND-001 E1. Level: integration.
- Given no device `dev-ghost` exists.
- When `POST /locations/dev-ghost/refresh` on the panel; then `dev-ghost` is enrolled with `FP_A`
  and queries `GET /commands/dev-ghost` with `FP_A`.
- Then the refresh is `404`; the later query is `200` with `{"commands":[]}`.

### TC-009: Refresh ignores the body and the fingerprint header

- Covers: FR-COMMAND-009; UC-COMMAND-001 A4. Level: integration.
- Given `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled, no commands.
- When (1) `POST /locations/dev-a/refresh` with header `x-client-cert-sha256: FP_B` and body
  `not json`; (2) `POST /locations/dev-a/refresh` without the header and with body
  `{"type": "OTHER", "status": "ok", "id": 999}`; (3) `POST /locations/dev-b/refresh` without header
  and with an empty body.
- Then (1) is `201` with `type` `"REQUEST_LOCATION"`, `status` `"pending"`; (2) is `200` with the
  same `id` as (1), `type` `"REQUEST_LOCATION"`, `status` `"pending"`; (3) is `201` with an `id` ≠
  (1)'s: a foreign fingerprint header did not attach the command to `dev-b`.
- Corner cases: invalid body, foreign header, missing header.

### TC-010: Refresh does not exist on the device API

- Covers: FR-COMMAND-020; UC-COMMAND-001 E2. Level: integration.
- Given `dev-a` enrolled with `FP_A`, no commands.
- When `POST /locations/dev-a/refresh` on the device router, with and without `FP_A`; then the same
  on the panel router.
- Then both device-router calls are `404`; the panel call is `201` (no pending command existed).

### TC-011: Query delivers the pending command as sent

- Covers: FR-COMMAND-010, FR-COMMAND-011; UC-COMMAND-002. Level: integration.
- Given `dev-a` enrolled with `FP_A`; a refresh created `C` (`status` `"pending"`).
- When `GET /commands/dev-a` on the device router with `FP_A`.
- Then `200`; body is an object with the single key `commands`, an array of one command object equal
  to `C` except `status` `"sent"` (same `id`, `type` `"REQUEST_LOCATION"`, `created_at`).

### TC-012: Query orders commands by created_at, then id

- Covers: FR-COMMAND-010; UC-COMMAND-002. Level: integration.
- Given `dev-a` enrolled with `FP_A`, and three `REQUEST_LOCATION` commands in `pending` seeded
  directly in the database (the public routes keep at most one pending command per device):
  `id` 5 with `created_at` 1000, `id` 3 with `created_at` 2000, `id` 4 with `created_at` 1000.
- When `GET /commands/dev-a` with `FP_A`.
- Then `200` with ids in the order `[4, 5, 3]`, each with `status` `"sent"`.
- Corner cases: tie on `created_at`; `id` order differs from `created_at` order.

### TC-013: Query with no commands returns an empty list

- Covers: FR-COMMAND-012; UC-COMMAND-002 A1. Level: integration.
- Given `dev-a` enrolled with `FP_A`, never refreshed.
- When `GET /commands/dev-a` with `FP_A`.
- Then `200` with body `{"commands":[]}`.
- Corner cases: empty result.

### TC-014: A second query does not deliver again

- Covers: FR-COMMAND-011, FR-COMMAND-012; UC-COMMAND-002 A2. Level: integration.
- Given `dev-a` enrolled; a refresh created `C`; a first `GET /commands/dev-a` delivered `C`.
- When `GET /commands/dev-a` with `FP_A` again, twice.
- Then both are `200` with `{"commands":[]}`.
- Corner cases: repeated action.

### TC-015: Query returns only the route device's commands

- Covers: FR-COMMAND-013; UC-COMMAND-002 A4. Level: integration.
- Given `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled; a refresh for each created `CA` and `CB`.
- When `GET /commands/dev-a` with `FP_A`, then `GET /commands/dev-b` with `FP_B`.
- Then the first returns exactly `[CA.id]`; the second returns exactly `[CB.id]` with `status`
  `"sent"`: `CB` was neither returned to `dev-a` nor changed by its query.

### TC-016: Simultaneous queries deliver each command once

- Covers: FR-COMMAND-014; UC-COMMAND-002 A3. Level: integration (multi-thread runtime, file-backed
  pool).
- Given `dev-a` enrolled with `FP_A`; a refresh created `C`.
- When 10 `GET /commands/dev-a` with `FP_A` are started at once on clones of the device router.
- Then all ten are `200`; exactly one body contains `C.id` and the other nine are
  `{"commands":[]}`.
- Corner cases: concurrency.

### TC-017: Ack ok moves a sent command to ok; extra fields ignored

- Covers: FR-COMMAND-015; UC-COMMAND-003. Level: integration.
- Given `dev-a` enrolled with `FP_A`; command `C` created and delivered (`sent`).
- When `POST /commands/dev-a/ack` with `FP_A` and body
  `{"id": <C.id>, "status": "ok", "detail": "example text", "extra": 1}`.
- Then `200` with a command object (exactly four keys): `id` `C.id`, `type` `"REQUEST_LOCATION"`,
  `status` `"ok"`, `created_at` equal to `C.created_at`.
- Corner cases: unknown extra fields are ignored and not echoed.

### TC-018: Ack error moves a sent command to error

- Covers: FR-COMMAND-015; UC-COMMAND-003. Level: integration.
- Given as TC-017.
- When `POST /commands/dev-a/ack` with `FP_A` and `{"id": <C.id>, "status": "error"}`.
- Then `200` with `id` `C.id` and `status` `"error"`; a following ack `{"id": <C.id>, "status": "ok"}`
  is `409` (the state is final `error`).

### TC-019: A repeated ack with the same status succeeds unchanged

- Covers: FR-COMMAND-016; UC-COMMAND-003 A1. Level: integration.
- Given, for each status `ok` and `error` separately: command `C` delivered and acked once with that
  status (`200`).
- When the same ack is sent again, twice.
- Then both are `200` with `id` `C.id`, that same `status` and `created_at` `C.created_at`.
- Corner cases: repeated action (device retry).

### TC-020: Ack of a pending command is 409

- Covers: FR-COMMAND-017; UC-COMMAND-003 E4. Level: integration.
- Given `dev-a` enrolled with `FP_A`; refresh created `C`, not yet queried.
- When `POST /commands/dev-a/ack` with `FP_A` and `{"id": <C.id>, "status": "ok"}`; then
  `GET /commands/dev-a` with `FP_A`.
- Then the ack is `409`; the GET returns `C.id` with `status` `"sent"` (it was still `pending`).

### TC-021: Ack with the opposite final status is 409

- Covers: FR-COMMAND-017; UC-COMMAND-003 E4. Level: integration.
- Given command `C` delivered and acked `ok` (`200`).
- When ack `{"id": <C.id>, "status": "error"}` with `FP_A`; then ack `{"id": <C.id>, "status": "ok"}`.
- Then the first is `409`; the second is `200` with `status` `"ok"` (unchanged). The mirrored order
  (`error` first, then `ok` → `409`, then `error` → `200` with `"error"`) holds too.

### TC-022: Ack of an unknown or foreign id is an identical 404

- Covers: FR-COMMAND-018; UC-COMMAND-003 E3. Level: integration.
- Given `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled; `dev-b`'s command `CB` created and delivered
  (`sent`); no command has id `999999`.
- When `dev-a` sends, with `FP_A`, `POST /commands/dev-a/ack` with `{"id": <CB.id>, "status": "error"}`
  and with `{"id": 999999, "status": "error"}`; then `dev-b` acks `{"id": <CB.id>, "status": "ok"}` with
  `FP_B`.
- Then both `dev-a` acks are `404` and the two responses are identical; `dev-b`'s ack is `200` with
  `status` `"ok"` (`CB` was still `sent`).
- Corner cases: cross-device access, no information leak.

### TC-023: Ack with an invalid body is 400 and changes nothing

- Covers: FR-COMMAND-019; UC-COMMAND-003 E2. Level: integration (table-driven).
- Given `dev-a` enrolled with `FP_A`; command `C` delivered (`sent`).
- When `POST /commands/dev-a/ack` with `FP_A` and each body:
  empty body; `not json`; `[]`; `{}`; `{"status": "ok"}`; `{"id": <C.id>}`;
  `{"id": "<C.id>", "status": "ok"}` (string id); `{"id": 7.5, "status": "ok"}`;
  `{"id": 0, "status": "ok"}`; `{"id": -1, "status": "ok"}`; `{"id": null, "status": "ok"}`;
  `{"id": <C.id>, "status": "OK"}`; `{"id": <C.id>, "status": "done"}`;
  `{"id": <C.id>, "status": "pending"}`; `{"id": <C.id>, "status": "sent"}`;
  `{"id": <C.id>, "status": null}`.
- Then every answer is `400`; afterwards ack `{"id": <C.id>, "status": "ok"}` is `200` with `status`
  `"ok"` (`C` was still `sent`).
- Corner cases: invalid input of every kind listed in the requirement, wrong case, non-final states.

### TC-024: Query without a valid identity is an identical 401

- Covers: FR-COMMAND-001; UC-COMMAND-002 E1. Level: integration (table-driven).
- Given `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled; `dev-r` enrolled with `FP_R` and then revoked;
  reference response `R` = `POST /telemetry/dev-a` without the fingerprint header.
- When `GET /commands/{device}` on the device router for each case:
  (a) `dev-a` without the header; (b) `dev-a` with `FP_UNKNOWN`; (c) `dev-a` with `FP_B`;
  (d) `dev-ghost` (not enrolled) with `FP_A`; (e) `dev-r` with `FP_R`.
  Exact-match corners: (f) `dev-a` with `FP_A` in a different letter case; (g) `dev-a` with `FP_A`
  plus a trailing space; (h) `dev-a` with an empty header value.
- Then every answer is `401` and identical to each other and to `R`.
- Corner cases: missing, unknown, foreign, nonexistent device, revoked, near-miss fingerprint.

### TC-025: Ack without a valid identity is an identical 401

- Covers: FR-COMMAND-001; UC-COMMAND-003 E1. Level: integration (table-driven).
- Given as TC-024, plus `dev-a`'s command `C` delivered (`sent`).
- When `POST /commands/{device}/ack` with the valid body `{"id": <C.id>, "status": "ok"}` for the
  cases (a)–(h) of TC-024.
- Then every answer is `401` and identical to each other and to `R`.

### TC-026: Identity is checked before the body and the command id

- Covers: FR-COMMAND-002; UC-COMMAND-003 E1. Level: integration.
- Given `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled; `dev-a`'s command `C` created, still
  `pending`.
- When `POST /commands/dev-a/ack` (a) without the header and body `not json`; (b) with `FP_B` and
  `{"id": 999999, "status": "ok"}`; (c) with `FP_UNKNOWN` and `{"id": <C.id>, "status": "ok"}`
  (`C` pending, which would be `409`); (d) `GET /commands/dev-ghost` with `FP_UNKNOWN`.
- Then all four are `401`, identical to TC-024's `R`, never `400`, `404` or `409`.

### TC-027: A 401 request changes no command

- Covers: FR-COMMAND-003; UC-COMMAND-002 E1, UC-COMMAND-003 E1. Level: integration.
- Given `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled; `dev-a` has command `C1` delivered (`sent`)
  and, after a new refresh, command `C2` `pending`.
- When `GET /commands/dev-a` with `FP_B`; and `POST /commands/dev-a/ack` with `FP_B` and
  `{"id": <C1.id>, "status": "error"}`.
- Then both are `401`; afterwards `GET /commands/dev-a` with `FP_A` returns exactly `[C2.id]` (it was
  still `pending`), and ack `{"id": <C1.id>, "status": "ok"}` with `FP_A` is `200` with `status`
  `"ok"` (`C1` was still `sent`).

### TC-028: Device routes do not exist on the panel

- Covers: FR-COMMAND-021; UC-COMMAND-002 E2, UC-COMMAND-003 E5. Level: integration.
- Given `dev-a` enrolled with `FP_A`; command `C1` delivered (`sent`); command `C2` `pending` after a
  new refresh.
- When on the panel router: `GET /commands/dev-a` without and with `FP_A`;
  `POST /commands/dev-a/ack` with `{"id": <C1.id>, "status": "error"}` without and with `FP_A`.
- Then all four are `404`; afterwards on the device router `GET /commands/dev-a` with `FP_A` returns
  exactly `[C2.id]`, and ack `{"id": <C1.id>, "status": "ok"}` is `200` with `status` `"ok"`.

### TC-029: Database failure is 503 and leaves no partial change

- Covers: FR-COMMAND-022; UC-COMMAND-001 E3, UC-COMMAND-002 E3, UC-COMMAND-003 E6. Level:
  integration.
- Given a database file with `dev-a` (`FP_A`) and `dev-b` (`FP_B`) enrolled; `dev-a` has command `C1`
  delivered (`sent`) and command `C2` `pending`; `dev-b` has no commands. The pool is then closed and
  the routers are built on the closed pool.
- When `POST /locations/dev-b/refresh` on the panel; `GET /commands/dev-a` with `FP_A`;
  `POST /commands/dev-a/ack` with `FP_A` and `{"id": <C1.id>, "status": "ok"}`.
- Then all three are `503`. After reopening the same file with `open_database`: `GET /commands/dev-b`
  with `FP_B` returns `{"commands":[]}` (nothing created); `GET /commands/dev-a` with `FP_A` returns
  exactly `[C2.id]` with `status` `"sent"` (not marked earlier); ack `{"id": <C1.id>, "status": "error"}`
  is `200` with `status` `"error"` (`C1` was still `sent`).
- Corner cases: errors on every route.

### TC-030: README documents routes, command and ack

- Covers: FR-COMMAND-023; UC-COMMAND-002, UC-COMMAND-003. Level: inspection, partly automated in
  `server/tests/commands_readme.rs` (sections, fields, states, ack body and codes per route); the
  fake-values rule is checked by the standards and spec review.
- Given the change's `server/README.md`.
- When it is read.
- Then it names `POST /locations/{device}/refresh` on the panel and `GET /commands/{device}` and
  `POST /commands/{device}/ack` on the device API; describes the command object with `id`, `type`,
  `status`, `created_at` and the four states `pending`, `sent`, `ok`, `error` with their transitions;
  describes the ack body `{"id": …, "status": "ok" | "error"}`; lists for each route every response
  code of the specification (`200`, `201`, `400`, `401`, `404`, `409`, `503`, as they apply) with its
  cause; and every example uses obviously fake devices, ids and fingerprints.

## Coverage check

| FR | Cases |
| --- | --- |
| FR-COMMAND-001 | TC-024, TC-025 |
| FR-COMMAND-002 | TC-026 |
| FR-COMMAND-003 | TC-027 |
| FR-COMMAND-004 | TC-001, TC-002, TC-003 |
| FR-COMMAND-005 | TC-001, TC-004 |
| FR-COMMAND-006 | TC-001, TC-005, TC-006 |
| FR-COMMAND-007 | TC-007 |
| FR-COMMAND-008 | TC-008 |
| FR-COMMAND-009 | TC-009 |
| FR-COMMAND-010 | TC-001, TC-011, TC-012 |
| FR-COMMAND-011 | TC-001, TC-005, TC-011, TC-014 |
| FR-COMMAND-012 | TC-001, TC-013, TC-014 |
| FR-COMMAND-013 | TC-015 |
| FR-COMMAND-014 | TC-016 |
| FR-COMMAND-015 | TC-001, TC-017, TC-018 |
| FR-COMMAND-016 | TC-019 |
| FR-COMMAND-017 | TC-020, TC-021 |
| FR-COMMAND-018 | TC-022 |
| FR-COMMAND-019 | TC-023 |
| FR-COMMAND-020 | TC-010 |
| FR-COMMAND-021 | TC-028 |
| FR-COMMAND-022 | TC-029 |
| FR-COMMAND-023 | TC-030 |

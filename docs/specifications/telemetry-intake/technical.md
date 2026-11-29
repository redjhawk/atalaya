# Technical specification: telemetry intake authenticated by fingerprint

Functional specification: `functional.md` (this folder). Origin: issue #12; body, success response and storage
changed by issue #13 (`docs/specifications/telemetry-batch/technical.md`). Test cases:
`docs/changes/2026-11-28-1237-issue-12-server-alta-de-device-por-cli-y-primer-f/testcases.md` and, for #13,
`docs/changes/2026-11-28-1657-issue-13-server-telemetria-completa-lotes-de-fixe/testcases.md`.
Decision: ADR 0003. Schema: `docs/specifications/device-enrolment/technical.md` (`devices`, `fixes`) and
`docs/specifications/telemetry-batch/technical.md` (`fixes.client_id`, `samples`).

Sensitive change (AGENTS.md rule 6, device identification): the PR needs human approval.

This file is the #12 technical specification on `main` with the #13 updates applied. Rows and sections marked
**(#13)** replace the #12 text; everything else is unchanged.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, device API | `POST /telemetry/{device}`; the router reads the configured fingerprint header. **(#13)** The body is a batch and success is `200` with the ids (telemetry-batch). |
| Server HTTP, panel | Not affected: no telemetry route, so `POST /telemetry/{device}` there is `404` by construction. |
| Server persistence (SQLite) | Writes `fixes` rows and `devices.last_contact`. **(#13)** Also `samples` rows and client ids; new migration in telemetry-batch. |
| Server static files (`server/static/`) | Not affected: no map or panel UI in this change. |
| Locator app (`apps/locator/`) | Not affected: the client is a later change. |
| Agent (`agent/`) | Not affected. |

No new dependency: `serde`/`serde_json` for the body, `std::time::SystemTime` for the clock.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-TELEMETRY-001 | FR-TELEMETRY-001, FR-TELEMETRY-008 | `device_router(pool: SqlitePool, fingerprint_header: HeaderName) -> Router` serves `GET /healthz` and `POST /telemetry/{device}`. `Server` keeps `config.fingerprint_header` from `bind` and passes it in `run`. `panel_router(pool)` is unchanged. |
| TS-TELEMETRY-002 | FR-TELEMETRY-003, FR-TELEMETRY-007 | Identity check: the request carries exactly one value of the configured header, it is valid visible ASCII, and `SELECT 1 FROM devices WHERE id = ?path AND fingerprint = ?header` returns a row. The comparison is SQLite's default binary `=`, so only the exact lowercase value matches. Read at request time, no cache. |
| TS-TELEMETRY-003 | FR-TELEMETRY-003 | Every identity failure returns the same response: `401`, `content-type: text/plain; charset=utf-8`, body `unauthorized\n`, built by one function. |
| TS-TELEMETRY-004 | FR-TELEMETRY-004 | The body is taken as `axum::body::Body` (last extractor) and read only after the identity check passes. |
| TS-TELEMETRY-005 | FR-TELEMETRY-005 | **(#13)** Body read (1 MiB limit) and `telemetry::batch::parse`; any failure returns `400` with `invalid batch: <first problem>\n` (TS-TELEMETRY-BATCH-002, TS-TELEMETRY-BATCH-003). |
| TS-TELEMETRY-006 | FR-TELEMETRY-001, FR-TELEMETRY-002, FR-TELEMETRY-006, FR-TELEMETRY-007 | Storage in one transaction that re-checks the fingerprint: **(#13)** every fix and sample insert and the `last_contact` update all happen or none does (TS-TELEMETRY-BATCH-007). |
| TS-TELEMETRY-007 | FR-TELEMETRY-001, FR-TELEMETRY-002 | Reception time `received_at` = Unix ms from `SystemTime::now()` taken once at the start of the handler, before any database access; it is written to `received_at` of every new fix and sample, and `devices.last_contact` takes it only when it is later than the stored value. |
| TS-TELEMETRY-008 | FR-TELEMETRY-001 | **(#13)** Success returns `200 OK` with `{"fixes":[…],"samples":[…]}` (TS-TELEMETRY-BATCH-008), replacing `201 Created` with an empty body. |

## Components

Module `server/src/telemetry.rs`, used by `device_router`:

- `struct DeviceState { pool: SqlitePool, fingerprint_header: HeaderName }` (`Clone`), with
  `FromRef<DeviceState> for SqlitePool` so the `health` handler keeps `State<SqlitePool>`.
- `async fn receive(State<DeviceState>, Result<Path<String>, PathRejection>, HeaderMap, Body) -> Response`.
- **(#13)** The body format (`Batch`, `Fix`, `Sample`, `Provider`, `NetworkType`, `parse`) is in the submodule
  `server/src/telemetry/batch.rs`; the #12 `Report`, `Fix` and `Fix::validate` are removed. See telemetry-batch.

`lib.rs`: `pub mod telemetry;` and `device_router(pool, fingerprint_header)`; `Server` has a
`fingerprint_header: HeaderName` field. Unchanged by #13.

## Data flow

`POST /telemetry/{device}` on the device listener:

1. `received_at = now_ms()`.
2. Identity (TS-TELEMETRY-002). Path segment not decodable, header missing, repeated, not `to_str()`-able, or no
   matching row → `401` (TS-TELEMETRY-003). Covers: no header, unknown fingerprint, another device's fingerprint,
   unknown `{device}`, revoked device (`fingerprint IS NULL` never equals a value), wrong case, surrounding spaces,
   `sha256:` prefix, colon form. The `{device}` path segment is not validated against the id rules: an id that
   cannot exist simply finds no row. A database error → `503`.
3. **(#13)** Body: `axum::body::to_bytes(body, 1 MiB)`, then `batch::parse`; failure → `400` with the message.
4. **(#13)** Store, in one `BEGIN IMMEDIATE` transaction: re-check `SELECT 1 FROM devices WHERE id = ? AND
   fingerprint = ?` (no row → roll back, `401`, FR-TELEMETRY-007); insert each fix and each sample with
   `ON CONFLICT (device_id, client_id) DO NOTHING`; `UPDATE devices SET last_contact =
   MAX(COALESCE(last_contact, 0), ?) WHERE id = ?`; `COMMIT` → `200`. Requests can commit out of order (a slow
   body, a lock wait), so the last contact never moves backwards; the `COALESCE` is needed because SQLite's
   multi-argument `MAX` returns `NULL` if any argument is `NULL`. `BEGIN IMMEDIATE` takes the write lock before the
   first read, so concurrent requests queue on the busy timeout instead of failing on a stale read snapshot
   (`SQLITE_BUSY_SNAPSHOT`, which the busy timeout does not retry).
5. A database error at any step → `503`, body `database unavailable\n`, as `GET /healthz` does; nothing is stored
   (the transaction rolls back on drop).

The header value is compared exactly as received; the server never normalises it. The edge forwards lowercase hex
(ADR 0003) and the CLI stores lowercase (device-enrolment TS-ENROL-002).

## Validation notes

- Content type is not checked: the edge and the locator send JSON, and the body is parsed regardless.
- `last_contact` is set from `received_at`, not from `ts`: the device clock is kept apart from reception time.
- **(#13)** Deduplication by client id (telemetry-batch TS-TELEMETRY-BATCH-005/006): an identical resend stores
  nothing new and still moves the last contact (TC-030 redefined).

## Errors

| Condition | Status | Body |
| --- | --- | --- |
| Accepted **(#13)** | `200` | `{"fixes":[…],"samples":[…]}` |
| Identity failure (step 2 or the re-check in step 4) | `401` | `unauthorized\n` |
| Body unreadable, over 1 MiB, or not a valid batch **(#13)** | `400` | `invalid batch: <first problem>\n` |
| Database error | `503` | `database unavailable\n` |
| Other method on `/telemetry/{device}` | `405` (axum) | axum default |
| Any telemetry request on the panel | `404` (no route) | axum default |

## Concurrency and compatibility

- Each request runs its own transaction; the pool and the busy timeout serialise writers. The CLI may change a
  fingerprint at any time; the re-check in step 4 makes the decision use the row as it is when the items are written.
- The device API listener and the panel listener stay separate; nothing on the panel reads the fingerprint header.
- **(#13)** Breaking for clients: the `location` body gets `400` and success is `200` with a body. No client exists
  yet.

## Files to change (#13)

| File | Change |
| --- | --- |
| `server/src/telemetry.rs` | Batch body, new `store`, `200` response (telemetry-batch). |
| `server/src/telemetry/batch.rs` | New: batch format and `parse`. |
| `server/migrations/20261129000000_client_ids_and_samples.sql` | New migration (telemetry-batch). |
| `server/README.md` | Batch contract replaces the `location` section. |

## Test files

Shared helpers in `server/tests/common/mod.rs`. Devices are enrolled with the CLI binary on the temporary database
file; requests go through `tower::ServiceExt::oneshot` on the routers, or over TCP for end-to-end cases.

| File | Test cases |
| --- | --- |
| `server/tests/telemetry.rs` | TC-027–TC-037 (TC-027–TC-031 and TC-035–TC-037 redefined by #13; TC-032, TC-033 expect `200`) |
| `server/tests/routes.rs` | TC-025, TC-026 (TC-025 expects `200`) |
| `server/tests/operator_flows.rs` | TC-038–TC-041 (redefined or `200` by #13) |

TC-032 builds the router from `Config::from_lookup` with `ATALAYA_FINGERPRINT_HEADER=x-test-fingerprint`
and passes `config.fingerprint_header` to `device_router`. TC-031 sends ten `oneshot` calls on clones
of one router, each in `tokio::spawn`, and awaits every handle (no `futures` crate needed).

The #13 cases TC-042–TC-068 are mapped in `docs/specifications/telemetry-batch/technical.md`.

## Refactoring

None in this subject. The #13 move of `Provider` into `telemetry::batch` is recorded in telemetry-batch.

## Manual follow-ups

None required. The edge transform rule that sets `X-Client-Cert-Sha256` is the operator's Cloudflare configuration
(ADR 0003), outside this repository.

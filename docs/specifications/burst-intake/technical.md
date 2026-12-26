# Technical specification: burst intake (issue #155)

Functional specification: `functional.md` (same folder). Test cases: `docs/changes/2026-12-25-2346-issue-155-141-recibir-y-registrar-una-rafaga-de-c/testcases.md`.
Decisions respected: ADR 0003 (identity by forwarded fingerprint, device listener only).

## Components

| Tier | Status |
|---|---|
| `server` | Changed (the only component). |
| `locator` | Not affected: capture and resend are another part of #141. |
| `agent` | Not affected: the module never talks to the network. |
| Panel UI / API contract | Not affected: no panel route shows bursts. API contract file: none. |

## Design

A new module `server/src/bursts.rs` with two handlers on the device router. It follows `telemetry::receive`: take `received_at`
first, `identity::authenticate` before anything else (FR-BURST-001/002), then read the body, validate, and store in one
`BEGIN IMMEDIATE` transaction that re-checks `identity::still_enrolled`. Rejections `Unauthorized` and `DatabaseUnavailable`
reuse `identity::unauthorized()` / `database_unavailable()` so the 401 is byte-identical to telemetry.

### Routes (`server/src/lib.rs`, `device_routes` only)

- `.route("/bursts/{device}", post(bursts::register))`
- `.route("/bursts/{device}/{burst}/{file}", put(bursts::upload))`

Nothing is added to `panel_routes`, so the panel answers `404` (FR-BURST-019). `lib.rs` also gets `pub mod bursts;` and
`use axum::routing::put`.

### Register: `POST /bursts/{device}`

1. `authenticate` (path `Result<Path<String>, PathRejection>`, as telemetry).
2. `axum::body::to_bytes(body, 64 * 1024)`; error → `400 "invalid burst: body is larger than 64 KiB\n"`.
   The limit is inclusive (65 536 accepted, 65 537 rejected).
3. Parse (`bursts::parse_register`), checking in fixed order so the first problem is named deterministically:
   JSON valid → object → `id` (rule of `batch::client_id`) → `ts` (integer > 0) → `fix` (object, then `lat`, `lon`, `acc`,
   `ts`, `prov` with the telemetry rules). Unknown fields are never read. Message: `invalid burst: <problem>\n`, status 400.
4. Fix validation is shared with the batch: in `telemetry/batch.rs` add `pub(crate) fn read_burst_fix(value: &Value,
   path: &str) -> Result<Fix, Invalid>` that builds `Fields::at(value, path)` and calls the existing `read_fix` with an empty
   id; also make `ID_RULE`, `TS_RULE`, `client_id` and `timestamp` `pub(crate)`. No behaviour of the batch changes.
   Path used in messages: `fix`, so errors read `fix.lat must be ...`. Top-level fields use the `Fields` helper with path
   `body`... only for messages, so `Fields` needs a `pub(crate)` constructor; if that is more than needed, `parse_register`
   builds messages `id ...`, `ts ...` itself with the same rule texts. Either is acceptable; messages must name the field.
5. Store (one transaction): `INSERT INTO bursts (...) VALUES (...) ON CONFLICT (device_id, id) DO NOTHING` (first values win,
   FR-BURST-005), then `UPDATE devices SET last_contact = MAX(COALESCE(last_contact, 0), ?)` as in telemetry
   (FR-BURST-017), then read `burst_files.name` for the burst and commit. The response lists them in canonical order.
6. Response: `200` JSON `{"id": ..., "files": [...]}` (serde struct `Status`). `files` order: `front_photo`, `back_photo`,
   `audio` (a fixed `FILES` array filtered by presence).

### Upload: `PUT /bursts/{device}/{burst}/{file}`

Path extractor: `Result<Path<(String, String, String)>, PathRejection>`; the `authenticate` function takes `Path<String>`, so
the handler builds the device `Result<Path<String>, _>` from the tuple (a rejected extraction → `Rejection::Unauthorized`
as telemetry does; add a small `identity::authenticate_device(state, Option<String>, headers)` only if it avoids duplication;
otherwise the handler maps `Ok(Path((d, _, _)))` to `Ok(Path(d))`).

Order of checks (after identity), which fixes the status when several problems coincide:

1. `{file}` is one of the three names, and the burst exists for the device → else `404` (checked in the transaction below; the
   file name is checked before the DB, the burst existence is read with a plain query before the type check).
   Per TC-023 the burst existence check precedes the `Content-Type` check, so the handler reads `SELECT 1 FROM bursts` first.
   A DB error here → `503`.
2. `Content-Type` exactly `image/jpeg` (photos) or `audio/mp4` (audio), exactly one header → else `415`.
3. Body: `to_bytes(body, 10 MiB)`; over the limit → `413`; empty → `400 "invalid file: body is empty\n"`.
   (415 precedes the body check, TC-027; 401 precedes everything and the body is never read on a rejection, TC-032.)
4. Transaction (`BEGIN IMMEDIATE`): re-check enrolment (`false` → `401`), re-check the burst exists (`404` if not), `INSERT
   INTO burst_files ... ON CONFLICT DO NOTHING` (first bytes win, FR-BURST-010), update last contact, list files, commit.

`413` is returned by mapping the `to_bytes` error: the body limit is the only cause that matters; a broken body stream is also
mapped to `413` only if the length limit caused it, otherwise `400`. Implementation: the simplest rule that satisfies TC-026 is
`Err(_) → 413`, as telemetry maps any read error to its limit message.

### Errors

| Status | Cause |
|---|---|
| 400 | register body not JSON/over 64 KiB/invalid rule; empty file body |
| 401 | identity (all five cases) or enrolment changed during the request |
| 404 | `{burst}` not registered for the device, unknown `{file}` |
| 413 | file body over 10 MiB |
| 415 | missing or wrong `Content-Type` for the file |
| 503 | any database error; the transaction rolls back, nothing stored (FR-BURST-020) |

Text bodies end in `\n` as in the other routes.

### Persistence: migration `server/migrations/20261225230000_bursts.sql`

Newest existing migration is `20261223170000_call_policy_panel.sql`; this one sorts after it.

```sql
-- Anti-theft capture bursts (issue #155). Not part of the trace: a burst fix never goes in `fixes`.
CREATE TABLE bursts (
    device_id   TEXT    NOT NULL REFERENCES devices (id),
    id          TEXT    NOT NULL,           -- id the device gave the burst
    ts          INTEGER NOT NULL,           -- Unix ms, device clock
    lat         REAL    NOT NULL,
    lon         REAL    NOT NULL,
    acc         REAL    NOT NULL,
    fix_ts      INTEGER NOT NULL,           -- Unix ms, device clock
    prov        TEXT    NOT NULL,
    received_at INTEGER NOT NULL,           -- Unix ms, server clock
    PRIMARY KEY (device_id, id)
);
CREATE TABLE burst_files (
    device_id TEXT NOT NULL,
    burst_id  TEXT NOT NULL,
    name      TEXT NOT NULL CHECK (name IN ('front_photo', 'back_photo', 'audio')),
    content   BLOB NOT NULL,
    PRIMARY KEY (device_id, burst_id, name),
    FOREIGN KEY (device_id, burst_id) REFERENCES bursts (device_id, id)
);
```

Case-sensitive ids: SQLite `TEXT` primary keys compare with the default `BINARY` collation, so `burst-a` and `BURST-A` differ
(FR-BURST-006). Files are BLOBs in SQLite (up to 10 MiB each, accepted tradeoff for a single-file self-hosted store; the
read of `files` selects only `name`, never the BLOB).

Migration is additive: no data is changed, so rollback is dropping `burst_files` then `bursts`; no data at risk before
first use. The factory need not leave this merge to a human.

### Deletion (FR-BURST-018): `server/src/device_deletion.rs`

Add `"DELETE FROM burst_files WHERE device_id = ?"` then `"DELETE FROM bursts WHERE device_id = ?"` to `CHILD_DELETES`
(array length 8 → 10), before the device row, inside the existing transaction. Order matters because of the composite foreign
key (foreign keys are on). Re-enrolment under the same name starts clean.

### Concurrency

`BEGIN IMMEDIATE` as telemetry: concurrent writers wait on the 5 s busy timeout. Two concurrent first uploads of the same
file: the second hits `ON CONFLICT DO NOTHING`; the first bytes win. Last contact only moves forward (`MAX`).

### Compatibility

New routes and tables only; existing responses, the `fixes` queries and the retention purge are untouched (retention does
not delete bursts, as the functional spec excludes it). `locations`, `latest`, `stops` and `map` read `fixes` only, so
FR-BURST-007 holds without code change; TC-013 guards it.

### Documentation (FR-BURST-021)

`server/README.md`: new section `## Burst intake: POST /bursts/{device} and PUT /bursts/{device}/{burst}/{file}` after the
telemetry section, with the items listed in TC-043 (listeners, identity header, order, fields and `id` rule, 64 KiB,
file names and types, 1 byte to 10 MiB, success body and `files` order, idempotent repeats, each status with cause and
whether to repeat), fake example values. Update the `## Schema` section with the two tables.

## Files to change

- `server/src/bursts.rs` (new)
- `server/src/lib.rs` (module, routes, `put` import)
- `server/src/telemetry/batch.rs` (expose the fix reader and rule constants, `pub(crate)`)
- `server/src/device_deletion.rs` (`CHILD_DELETES`)
- `server/migrations/20261225230000_bursts.sql` (new)
- `server/README.md`
- Tests (new unless noted), all under `server/tests/`, using `server/tests/common/mod.rs` helpers:
  - `bursts_register.rs`: TC-001 to TC-010, TC-012
  - `bursts_files.rs`: TC-011, TC-013 to TC-027
  - `bursts_identity.rs`: TC-028 to TC-035, TC-041, TC-042 (listener checks may extend `routes.rs` style requests)
  - `bursts_deletion.rs`: TC-036, TC-037
  - `bursts_faults.rs`: TC-038 to TC-040
  - `bursts_readme.rs`: TC-043
  - `bursts_flows.rs`: TC-044 to TC-047
  Files are named `.rs`, so the factory's test-file regex does not lock them; the tests stage owns them.

## Technical IDs

| TS | Content | Requirements |
|---|---|---|
| TS-BURST-001 | `bursts::register` / `upload` call `identity::authenticate` first; 401 via `identity::unauthorized()`; no body read before it | FR-BURST-001, FR-BURST-002 |
| TS-BURST-002 | `parse_register` with fixed check order, 64 KiB `to_bytes` limit, messages naming the first problem | FR-BURST-003, FR-BURST-013 |
| TS-BURST-003 | `bursts` table, `INSERT ... ON CONFLICT DO NOTHING`, `received_at` from the handler's clock, composite key per device, `BINARY` collation | FR-BURST-003, FR-BURST-004, FR-BURST-005, FR-BURST-006 |
| TS-BURST-004 | Burst fix stored in `bursts`, never in `fixes`; panel queries unchanged | FR-BURST-007 |
| TS-BURST-005 | `burst_files` BLOB table, `ON CONFLICT DO NOTHING`, composite FK to the burst of the path | FR-BURST-008, FR-BURST-010, FR-BURST-011 |
| TS-BURST-006 | `Status.files` built from the fixed `FILES` order | FR-BURST-009 |
| TS-BURST-007 | Upload check order: file name + burst (404), `Content-Type` (415), body size (413), empty (400) | FR-BURST-012, FR-BURST-014, FR-BURST-015 |
| TS-BURST-008 | One transaction per request; rejection happens before any write; rollback on error | FR-BURST-016, FR-BURST-020 |
| TS-BURST-009 | `UPDATE devices SET last_contact = MAX(...)` in the accepting transaction only | FR-BURST-017 |
| TS-BURST-010 | `CHILD_DELETES` gains `burst_files`, `bursts` | FR-BURST-018 |
| TS-BURST-011 | Routes added to `device_routes` only | FR-BURST-019 |
| TS-BURST-012 | README section and schema update | FR-BURST-021 |

## Test-case mapping

| TC | Test file |
|---|---|
| TC-001 to TC-010, TC-012 | `server/tests/bursts_register.rs` |
| TC-011, TC-013 to TC-027 | `server/tests/bursts_files.rs` |
| TC-028 to TC-035, TC-041, TC-042 | `server/tests/bursts_identity.rs` |
| TC-036, TC-037 | `server/tests/bursts_deletion.rs` |
| TC-038 to TC-040 | `server/tests/bursts_faults.rs` |
| TC-043 | `server/tests/bursts_readme.rs` |
| TC-044 to TC-047 | `server/tests/bursts_flows.rs` |

## Refactoring

Only the visibility change in `telemetry/batch.rs` (reason: one fix rule for batches and bursts, FR-BURST-013 requires the
same verdicts; scope: `pub(crate)` and one small function; risk: none, existing batch tests cover the behaviour).

## Manual follow-ups

None. No new dependency (`axum`, `serde_json`, `sqlx` are enough). The production device deployment of the new migration is
part of the normal release process.

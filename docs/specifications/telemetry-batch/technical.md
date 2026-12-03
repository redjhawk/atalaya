# Technical specification: telemetry batches with idempotency

Functional specification: `functional.md` (this folder). Origin: issue #13 (parent #2, on top of #12).
Test cases: `docs/changes/2026-11-28-1657-issue-13-server-telemetria-completa-lotes-de-fixe/testcases.md`.
Identity, listeners and the transaction pattern: `docs/specifications/telemetry-intake/technical.md`
(TS-TELEMETRY-001…008, updated by this change). Decision: ADR 0003 (unchanged).

Issue #86 adds the optional sample field `tracking`, its input rules and two `samples` columns:
`../tracking-status/technical.md` (TS-TRKSTATUS-001 – -004).

**Hard to undo**: this change adds a schema migration (see "Persistence and migration"), so the merge is left to a
human. The identity check is not changed, but it is in the request path this change rewrites; review it as a
device-identification change (AGENTS.md rule 6).

**Base**: the code this change builds on (`server/src/telemetry.rs`, the `devices`/`fixes` migration,
`server/tests/common/mod.rs` and the #12 tests) is the #12 merge on `main` (`2d1b1a7`). This work branch was cut
before it; the tests stage merges `main` first (WORKFLOW.md stage 5), and every path below refers to the merged tree.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, device API | `POST /telemetry/{device}` takes a batch instead of `{ "location": … }`; success is `200` with the ids; new `400` messages; body limit 1 MiB. Same route, same identity check. |
| Server HTTP, panel | Not affected: still no telemetry route, so `404` by construction (FR-TELEMETRY-BATCH-010). |
| Server persistence (SQLite) | New migration: `fixes.client_id` with a unique index per device, new `samples` table. |
| Server static files (`server/static/`) | Not affected: nothing reads fixes or samples yet (excluded by the spec). |
| Server CLI | Not affected: `device add`/`set-fingerprint`/`revoke` keep fixes, samples and client ids, because they never touch those tables. |
| Locator app (`apps/locator/`) | Not affected in this change. The README contract is what the locator client will follow (later change). |
| Agent (`agent/`) | Not affected. |

No new dependency: `serde_json::Value` for the parsing with paths, `serde::Serialize` and `axum::Json` (axum default
feature `json`, already enabled) for the response, `std::collections::HashSet` for duplicate ids.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-TELEMETRY-BATCH-001 | FR-TELEMETRY-BATCH-009, FR-TELEMETRY-BATCH-010 | The handler keeps the #12 order: reception time, identity (TS-TELEMETRY-002/003), only then the body. Identity failures get the unchanged `401` `unauthorized\n`, whatever the body (invalid, oversized, duplicate ids). The route stays on `device_router` only. |
| TS-TELEMETRY-BATCH-002 | FR-TELEMETRY-BATCH-007 | The body is read with `axum::body::to_bytes(body, 1_048_576)`; a body of exactly 1 MiB is read; any read error is answered `400` with the size message (below). |
| TS-TELEMETRY-BATCH-003 | FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-015, FR-TELEMETRY-BATCH-016 | `batch::parse(&[u8]) -> Result<Batch, Invalid>` parses into `serde_json::Value`, then walks it in a fixed order and returns the first problem as a path and a rule. It is a pure function of the bytes, so the same body always gets the same message. |
| TS-TELEMETRY-BATCH-004 | FR-TELEMETRY-BATCH-001 | Validated items are typed: `Fix { id, lat, lon, acc, ts, prov }`, `Sample { id, ts, battery_level, charging, network_type, signal: Option<i64> }`. Fields not in the rules are never read, so they are never stored (SSID, `location`, `alt`). |
| TS-TELEMETRY-BATCH-005 | FR-TELEMETRY-BATCH-003, FR-TELEMETRY-BATCH-006, FR-TELEMETRY-BATCH-013, FR-TELEMETRY-BATCH-014 | Idempotency is enforced by the database: `UNIQUE (device_id, client_id)` on `fixes` and on `samples`, with SQLite's binary (case-sensitive) comparison. Keyed by device id, not by fingerprint, and persisted, so it survives a fingerprint change and a restart. |
| TS-TELEMETRY-BATCH-006 | FR-TELEMETRY-BATCH-003, FR-TELEMETRY-BATCH-004, FR-TELEMETRY-BATCH-005 | Each item is written with `INSERT … ON CONFLICT (device_id, client_id) DO NOTHING`: a known id keeps its first values and first `received_at`. |
| TS-TELEMETRY-BATCH-007 | FR-TELEMETRY-BATCH-008, FR-TELEMETRY-BATCH-012 | One `BEGIN IMMEDIATE` transaction per request: fingerprint re-check, every fix, every sample, the `last_contact` update, `COMMIT`. Any database error drops the transaction (rollback) and answers `503`. |
| TS-TELEMETRY-BATCH-008 | FR-TELEMETRY-BATCH-002, FR-TELEMETRY-BATCH-003 | Success: `200`, `content-type: application/json`, body `{"fixes":[…],"samples":[…]}` serialised from the parsed batch (ids in request order, known and new alike), never from the database. Identical batches therefore give byte-identical bodies. |
| TS-TELEMETRY-BATCH-009 | FR-TELEMETRY-BATCH-012 | `last_contact = MAX(COALESCE(last_contact, 0), received_at)` on every accepted request, also when every item was already known (TS-TELEMETRY-007 unchanged). |
| TS-TELEMETRY-BATCH-010 | FR-TELEMETRY-BATCH-011 | `server/README.md` replaces the `location` section with the batch contract; the heading names `POST /telemetry/{device}` and its first `json` block is a valid example batch (TC-064). |

## Components

`server/src/telemetry.rs` (existing, the handler and storage) and a new submodule `server/src/telemetry/batch.rs`
(the batch format). The split keeps a deep module for the format: one function in, a typed batch or one message out,
testable without HTTP or a database.

### `telemetry::batch`

```rust
pub const MAX_ITEMS: usize = 500;

pub struct Batch { pub fixes: Vec<Fix>, pub samples: Vec<Sample> }
pub struct Fix { pub id: String, pub lat: f64, pub lon: f64, pub acc: f64, pub ts: i64, pub prov: Provider }
pub struct Sample {
    pub id: String, pub ts: i64,
    pub battery_level: i64, pub charging: bool,
    pub network_type: NetworkType, pub signal: Option<i64>,
}
pub enum Provider { Gps, Fused, Network }        // as_str(): "gps" | "fused" | "network"
pub enum NetworkType { Wifi, Mobile, None }      // as_str(): "wifi" | "mobile" | "none"

/// The first problem of an invalid body; Display gives the response text.
pub struct Invalid(String);

pub fn parse(bytes: &[u8]) -> Result<Batch, Invalid>;
```

`Provider` moves here from `telemetry.rs` (with `as_str`). `Report`, the old `Fix` and `Fix::validate` are removed.
None of them is used outside `telemetry.rs` (checked on `main`).

### `telemetry` (handler)

- `DeviceState`, `FromRef<DeviceState> for SqlitePool`, `single_header`, `is_enrolled`, `unauthorized`,
  `database_unavailable`, `now_ms`: unchanged.
- `const BODY_LIMIT: usize = 1024 * 1024` (was 64 KiB).
- `receive` returns `200` + `Json(Ack)`; `invalid_fix()` is replaced by `invalid(message)`: `400`, `text/plain;
  charset=utf-8`, body `invalid batch: <message>\n`.
- `#[derive(Serialize)] struct Ack<'a> { fixes: Vec<&'a str>, samples: Vec<&'a str> }`; field order gives the JSON
  key order.
- `store(pool, device, fingerprint, &Batch, received_at) -> Result<bool, sqlx::Error>` replaces the one-fix `store`.

`lib.rs`: unchanged (`telemetry::receive` keeps its signature).

## Data flow

`POST /telemetry/{device}` on the device listener:

1. `received_at = now_ms()`, once.
2. Identity, unchanged: undecodable path, header missing or repeated or not visible ASCII, or no
   `devices` row with that id and fingerprint → `401`. Database error → `503`.
3. `to_bytes(body, BODY_LIMIT)`; error → `400` size message (TS-TELEMETRY-BATCH-002).
4. `batch::parse(&bytes)`; `Err(invalid)` → `400` with its message. Nothing has been written.
5. `store`, in one transaction:
   1. `BEGIN IMMEDIATE` (`pool.begin_with("BEGIN IMMEDIATE")`), as in #12, so concurrent requests queue on the
      busy timeout instead of failing on a stale snapshot.
   2. `SELECT 1 FROM devices WHERE id = ? AND fingerprint = ?`; no row → return `false` (rollback) → `401`
      (fingerprint replaced or revoked since step 2, FR-TELEMETRY-007). The #12 trick of using `INSERT … SELECT`'s
      row count no longer works, because `DO NOTHING` also gives 0 rows.
   3. For each fix, in order:
      `INSERT INTO fixes (device_id, client_id, lat, lon, acc, ts, prov, received_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT (device_id, client_id) DO NOTHING`.
   4. For each sample, in order:
      `INSERT INTO samples (device_id, client_id, ts, battery_level, battery_charging, network_type,
      network_signal, received_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (device_id, client_id) DO NOTHING`.
      `battery_charging` is bound as `i64` 0/1; `network_signal` as `Option<i64>` (`NULL` when absent).
   5. `UPDATE devices SET last_contact = MAX(COALESCE(last_contact, 0), ?) WHERE id = ?`.
   6. `COMMIT` → `true`.
6. `true` → `200` with `Ack` built from `batch.fixes[*].id` and `batch.samples[*].id`; `false` → `401`; `Err` →
   `503` `database unavailable\n`.

One statement per item keeps the SQL static; sqlx caches the prepared statement per connection, so a batch of
1 000 items is 1 000 executions of two prepared statements inside one write lock. Multi-row `VALUES` is not needed.

## Validation (`batch::parse`)

Steps, in this order; the first failure is returned. `<p>` is the path of the value being checked.

1. `serde_json::from_slice::<Value>`; error → `body is not valid JSON`. This also covers an empty body, truncated
   JSON and the parser's own limits (a number beyond `f64`, nesting deeper than 128): those are reported as not valid
   JSON.
2. The value is an object, else `body must be a JSON object` (`[]`, `null`, `"x"`).
3. `fixes`: absent → empty list. Present: must be an array (`null` included, it is a present value) else
   `fixes must be a list`; more than 500 elements → `fixes has more than 500 items`. Same for `samples`.
4. Both lists empty → `the batch has no fixes and no samples` (`{}`, `{"fixes":[],"samples":[]}`, the #12
   `{"location":…}` body, FR-TELEMETRY-BATCH-015).
5. Each `fixes[i]`, in order, then each `samples[i]`, in order. Element not an object → `fixes[i] must be an object`.
   Inside an element, fields in the order of the table below. An absent field → `<p> is missing`; a present field
   that breaks the rule → `<p> <rule>`.
6. Duplicate id: checked when the element's `id` is read, with one `HashSet<&str>` per list. The later occurrence is
   named: `fixes[2].id repeats an earlier id`.

| Path | Rule (message suffix) | Check |
| --- | --- | --- |
| `fixes[i].id`, `samples[i].id` | `must be 1 to 64 characters A-Z, a-z, 0-9, - or _` | `Value::String`, byte length 1..=64, every byte `is_ascii_alphanumeric()` or `-` or `_`. Non-ASCII (`ñ`) fails on its bytes. |
| `fixes[i].lat` | `must be a number between -90 and 90` | `Value::Number`, `as_f64()`, `-90.0..=90.0`. Integers accepted. |
| `fixes[i].lon` | `must be a number between -180 and 180` | as `lat`. |
| `fixes[i].acc` | `must be a number greater than or equal to 0` | `as_f64() >= 0.0`. |
| `fixes[i].ts`, `samples[i].ts` | `must be an integer greater than 0` | `as_i64()` is `Some(n)`, `n > 0`. `1.5`, `1.0`, `1e3`, strings and values above `i64::MAX` fail. |
| `fixes[i].prov` | `must be one of gps, fused, network` | `Value::String`, exact, case-sensitive. |
| `samples[i].battery` | `must be an object` | `Value::Object`. |
| `samples[i].battery.level` | `must be an integer between 0 and 100` | `as_i64()`, `0..=100`. |
| `samples[i].battery.charging` | `must be true or false` | `Value::Bool`. |
| `samples[i].network` | `must be an object` | `Value::Object`. |
| `samples[i].network.type` | `must be one of wifi, mobile, none` | `Value::String`, exact. |
| `samples[i].network.signal` | with `none`: `must be absent when network.type is none`; otherwise `must be an integer between -150 and 0` | Key present (even `null`) with `none` fails; with `wifi`/`mobile`, absent → `None`, else `as_i64()` in `-150..=0`. |

Unknown keys are not looked at, at any level. JSON objects with a repeated key keep the last value (`serde_json`).
Paths use zero-based positions and the field names of the JSON, so a message always contains the path the test
cases look for (`fixes[1].lat`, `samples[0].network.signal`, `fixes[2].id`).

## Errors

| Condition | Status | Body |
| --- | --- | --- |
| Accepted | `200` | `{"fixes":[…],"samples":[…]}` (`application/json`) |
| Identity failure (step 2 or 5.2) | `401` | `unauthorized\n` (unchanged) |
| Body not readable or over 1 MiB | `400` | `invalid batch: body is larger than 1 MiB\n` |
| Not JSON | `400` | `invalid batch: body is not valid JSON\n` |
| Any other rule (validation table) | `400` | `invalid batch: <path> <rule>\n` or `invalid batch: <path> is missing\n` |
| Database error, including a failed insert | `503` | `database unavailable\n` (unchanged) |
| Other method | `405` | axum default (unchanged) |
| Panel | `404` | axum default (unchanged) |

The size limit answers `400`, not `413` (FR-TELEMETRY-BATCH-007, TC-059). `to_bytes` reports a body cut off by
the client with the same error type as an oversized one; such a client is gone and never reads the answer, so both
share the size message rather than adding a dependency (`http-body-util`) to tell them apart.

## Persistence and migration

New file `server/migrations/20261129000000_client_ids_and_samples.sql`. The existing migration is not edited
(sqlx checks the checksum of applied migrations).

```sql
-- Client ids for fixes and the samples table (issue #13).

ALTER TABLE fixes ADD COLUMN client_id TEXT;   -- NULL only on rows stored before #13

CREATE UNIQUE INDEX fixes_by_client_id ON fixes (device_id, client_id);

CREATE TABLE samples (
    id               INTEGER PRIMARY KEY,
    device_id        TEXT NOT NULL REFERENCES devices (id),
    client_id        TEXT NOT NULL,
    ts               INTEGER NOT NULL,     -- Unix ms, device clock
    battery_level    INTEGER NOT NULL CHECK (battery_level BETWEEN 0 AND 100),
    battery_charging INTEGER NOT NULL CHECK (battery_charging IN (0, 1)),
    network_type     TEXT NOT NULL CHECK (network_type IN ('wifi', 'mobile', 'none')),
    network_signal   INTEGER CHECK (network_signal BETWEEN -150 AND 0),  -- dBm; NULL when absent
    received_at      INTEGER NOT NULL,     -- Unix ms, server clock
    UNIQUE (device_id, client_id),
    CHECK (network_type <> 'none' OR network_signal IS NULL)
) STRICT;
```

- **Why nullable**: SQLite cannot add a `NOT NULL` column without a default, and any default would be a fake client
  id that a device could later send. Rows from #12 keep `NULL`; a unique index treats `NULL`s as distinct, so they
  never conflict. The server always writes a client id from #13 on.
- **Test contract**: tests read state from the database file, so these names are fixed: `fixes.client_id`, table
  `samples` with the columns above. TC-062 adds a trigger on `fixes` (`BEFORE INSERT … WHEN NEW.lat = 10.5 BEGIN
  SELECT RAISE(ABORT, '…'); END`) and drops it; the server must surface that error as `503`, which step 5 does.
- **Data at risk (forward)**: none. No row is deleted or rewritten; existing fixes and devices are kept.
- **Rollback**: an older binary refuses to start on a migrated file (sqlx reports an applied migration it does not
  know). To go back: stop the server, copy the file, then run
  `DROP TABLE samples; DROP INDEX fixes_by_client_id; ALTER TABLE fixes DROP COLUMN client_id;
  DELETE FROM _sqlx_migrations WHERE version = 20261129000000;` (SQLite 3.35+ for `DROP COLUMN`; the bundled one is
  newer). Lost on rollback: every sample and every client id, so the old server could not recognise resends — it
  rejects batches anyway.
- **Migration race**: as in #12, two processes opening the file at once: the loser fails to migrate and changes
  nothing (the migration runs in a transaction).

## Concurrency

- Concurrent requests serialise on `BEGIN IMMEDIATE` and the 5 s busy timeout. Two requests with the same new id
  (TC-053, TC-054): the second one's insert hits the unique index and does nothing; both answer `200` with their own
  ids. No in-memory state, so nothing to lock in the process.
- The CLI may change a fingerprint at any time; the re-check inside the transaction decides with the row as it is
  when the items are written.
- A batch of 1 000 items holds the write lock for one transaction; at this scale (one device) that is milliseconds.

## Compatibility

- **Breaking for clients**: `{ "location": … }` now gets `400`, and success is `200` with a JSON body instead of
  `201` empty. No client exists yet (the locator client is a later change).
- **Library API**: `telemetry::Report`, `telemetry::Fix` and `Fix::validate` are removed; `telemetry::Provider`
  moves to `telemetry::batch::Provider`. Only `telemetry.rs` used them.
- The unit tests inside `server/src/telemetry.rs` (`VALID` with `location`, `StatusCode::CREATED`) are updated by the
  implementation to a batch body and `200`; they are not locked test files.

## Files to change

| File | Change |
| --- | --- |
| `server/migrations/20261129000000_client_ids_and_samples.sql` | New migration (above). |
| `server/src/telemetry/batch.rs` | New: `Batch`, `Fix`, `Sample`, `Provider`, `NetworkType`, `Invalid`, `parse`, `MAX_ITEMS`; unit tests of `parse` (order of checks, messages). |
| `server/src/telemetry.rs` | `mod batch;` (`pub mod`), 1 MiB limit, new `store` with the re-check and upserts, `200` + `Json(Ack)`, `invalid(message)`; remove `Report`, old `Fix`, `invalid_fix`; update its unit tests. |
| `server/README.md` | Replace the "Telemetry intake" section with the batch contract (below); "Current state" and "Schema" mention samples and client ids. |

## README contract (FR-TELEMETRY-BATCH-011)

The section heading names the route, e.g. `## Telemetry intake: POST /telemetry/{device}`. The first `json` block
after it is the example batch of the functional specification (fake values); the old `location` example is removed,
since TC-064 sends the first block. The section states: the two lists and that an absent list is empty; every rule
of the input table, including that `signal` must be absent with `none` and that `null` counts as present; unknown
fields ignored; limits (500 fixes, 500 samples, 1 MiB, at least one item, no repeated `id` in a list); the success
body and that it lists known and new ids alike; and the statuses `200`, `400`, `401`, `503` with the retry rule:
`401` and `503` may be resent unchanged, `400` must not (the same body is always rejected), drop it from the queue.

## Test files

All in `server/tests/` (locked after the tests stage). Helpers in `server/tests/common/mod.rs`.

| File | Test cases |
| --- | --- |
| `server/tests/common/mod.rs` | Helpers only: `VALID` = `{"fixes":[F1]}`, `VALID_2`, `F1`, `F2`, `S1`, `BATCH_3_2`, `R_3_2`; `FixRow` gains `client_id`; `SampleRow`, `read_samples`, `count_all_samples`; a padder to an exact byte length; a TCP helper returning status line and body. |
| `server/tests/telemetry.rs` | TC-027–TC-031, TC-035–TC-037 (redefined); TC-032, TC-033 (`200`). |
| `server/tests/telemetry_batch.rs` | TC-042–TC-048 (accepted), TC-049–TC-054 (resends; TC-051 uses the CLI, TC-052 reopens with `open_database`, TC-053 on `#[tokio::test(flavor = "multi_thread")]`). |
| `server/tests/telemetry_batch_rejected.rs` | TC-055–TC-061 (rejected), TC-062–TC-063 (storage failure: trigger through a separate connection; `pool.close()`). |
| `server/tests/contract.rs` | TC-064, TC-065 (`README.md` read from `env!("CARGO_MANIFEST_DIR")`). |
| `server/tests/operator_flows.rs` | TC-038–TC-041 (redefined or `200`), TC-066–TC-068 (end-to-end; TC-068 stops the binary with `SIGTERM` and starts it again). |
| `server/tests/enrolment_cli.rs`, `server/tests/enrolment_http.rs`, `server/tests/routes.rs` | TC-002, TC-009–TC-012, TC-014, TC-015, TC-017–TC-020, TC-025: `201` → `200` with the new `VALID`. |

Every test names its `TC-NNN` in a doc comment, as the #12 tests do; the red gate greps for it.

## Refactoring

- Move `Provider` to `batch.rs` and drop the single-fix `Report`/`Fix`: the feature replaces the single-fix body
  (FR-TELEMETRY-BATCH-015). Scope: `server/src/telemetry.rs` only. Risk: low; the identity code is not touched and
  its #12 tests (TC-032–TC-035) stay.

## Manual follow-ups

None required. The locator client (cola offline, batches of up to 500 + 500, retry rules) is a later issue.

# Technical specification: delete a device from the panel

Functional specification: `functional.md` (this folder). Origin: issue #117. Test cases: `testcases.md` of the change
folder `docs/changes/*-issue-117-*`. Decisions: ADR 0003 (identity by fingerprint on the device listener only; the panel
is behind the edge login). No new ADR: the change takes no architectural decision. Single component: `server`.

## Tiers

| Tier | Change |
| --- | --- |
| Database | New nullable column `devices.created_at` (Unix ms) by migration. No new table. |
| Server (Rust) | `devices::add` stores `created_at`; new `device_deletion` module; `GET /devices` gains `deletable`; `Connections::close_device`; panel route `POST /devices/{device}/delete`; injectable clock on the panel router. |
| Panel page (JS/CSS) | **Suprimir** button, confirmation, request, reload. |
| Device API | Not affected: no route is added. `POST /devices/{device}/delete` is registered in `panel_routes` only, so the device router answers `404` (FR-DELETE-011). Identity checks need no change: with the `devices` row gone, `still_enrolled` fails exactly as for an unenrolled device (FR-DELETE-017). |
| Android app, agent | Not affected (out of scope); no file of theirs changes. |
| API contract | `contract.md` (this folder) fixes the panel endpoint and the `deletable` field; also documented in `server/README.md` (FR-DELETE-026). |

## Persistence and migration

New file `server/migrations/20261212100000_device_created_at.sql` (later than the newest, `20261203120000`):

```sql
-- Enrolment moment of a device (issue #117), server clock, Unix ms.
ALTER TABLE devices ADD COLUMN created_at INTEGER;
-- Devices enrolled before this version take the moment this migration runs.
UPDATE devices SET created_at = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER);
```

- The column is nullable in the schema (SQLite cannot add a `NOT NULL` column without a constant default); the code
  always writes it and reads it with `COALESCE(last_contact, created_at)`. A row with both null is treated as not
  deletable (defensive; unreachable after the migration and `add`).
- FR-DELETE-002: the migration runs once, when the updated server (or CLI) first opens the database; a second open does
  not move it (sqlx records the version).
- Rollback: the column is additive and ignored by the previous binary, so the previous binary runs on the migrated
  file. Dropping it is not needed. Data at risk: none by the migration. The deletion itself is irreversible by design
  (no trash, no copy; FR-DELETE-012 and the exclusions). A human reviews that behaviour at merge.

## Server

### Clock seam

`PanelState` gains `clock: Clock` (`retention::Clock`, which already has `system()`, `manual()`, `set()`, `advance()`).
`panel_router(pool)` keeps its signature and uses `Clock::system()`. New public
`panel_router_with_clock(pool: SqlitePool, clock: Clock) -> Router` is the seam for tests with a controlled "now".
`routers(...)` keeps its signature and uses the system clock. `Server` passes `self.clock.clone()` to the panel state in
`run`, so tests that call `Server::with_clock` control it too. The same clock reads "now" for `deletable` and for the
delete decision. Telemetry `last_contact` and `device add` still read the wall clock; tests seed them by SQL where they
need other values.

### Enrolment (FR-DELETE-001, FR-DELETE-019)

`devices::add` inserts `created_at = identity::now_ms()` with the row. `set_fingerprint` and `revoke` do not touch it.
`add` after a deletion needs no change: the row and fingerprint are gone, so the existing checks pass and a new row
with a new `created_at` is created.

### Rule (FR-DELETE-003..005)

`server/src/device_deletion.rs`:

```rust
pub(crate) const INACTIVITY_LIMIT_MS: i64 = 7 * 86_400_000;
/// Deletable when `reference` (last contact, else created_at) is more than 7 days before `now`.
pub(crate) fn deletable(reference: Option<i64>, now_ms: i64) -> bool {
    reference.is_some_and(|r| now_ms.saturating_sub(r) > INACTIVITY_LIMIT_MS)
}
```

Strictly greater: exactly 7 days is not deletable. The reference is `last_contact` when present, else `created_at`, so
contact wins over an older or newer creation moment.

### Listing (FR-DELETE-020 data)

`device_list::list` takes `State<PanelState>`, reads `now = state.clock.now_ms()` once, selects
`id, name, fingerprint IS NULL, last_contact, COALESCE(last_contact, created_at)` and adds `deletable: bool` to each
`Device`. Existing fields and order unchanged; `Cache-Control: no-store` unchanged. A fingerprint value never leaves the
query.

### Route `POST /devices/{device}/delete` (FR-DELETE-006..011, 014, 015)

Registered in `panel_routes` next to the other panel routes; handler
`device_deletion::delete(State<PanelState>, Path<String>) -> Response`. Body and headers are never read (the fingerprint
header is irrelevant). A path segment that does not decode, or any id that matches no row, gives `404 device not found`
(same text as `commands::device_not_found`).

Single operation:

1. `now = clock.now_ms()`.
2. `pool.begin_with("BEGIN IMMEDIATE")` (the write lock serialises against `telemetry` and `commands` writers, which also
   use `BEGIN IMMEDIATE`; this is what makes check and delete atomic, FR-DELETE-015).
3. `SELECT COALESCE(last_contact, created_at) FROM devices WHERE id = ?`. No row → `404` (transaction dropped).
   Not `deletable` → `409 Conflict` (`device not deletable\n`), nothing written.
4. `DELETE FROM fixes WHERE device_id = ?`, `samples`, `commands`, then `devices WHERE id = ?`, in that order (foreign
   keys are on, children first). Command acks are the `status` of `commands` rows; there is no other table. When a later
   migration adds a table referencing `devices`, it must be added here; `TC-013` reads the schema, not a fixed list, so
   it fails if one is forgotten.
5. `commit`. Any `sqlx` error at any step drops the transaction (rollback) → `503 database unavailable` (via
   `identity::database_unavailable`). All or nothing (FR-DELETE-014).
6. After a commit: `state.connections.close_device(&device)` and answer `204 No Content` with an empty body.

Outcome enum `Deletion { Deleted, NotDeletable, NoDevice }` returned by an inner `async fn delete_device(pool, id, now)`
keeps the handler a status mapping.

A telemetry batch racing with the delete takes the write lock first or second: first → batch stored, `last_contact`
becomes recent, delete `409`; second → the `devices` row is gone, `still_enrolled` fails, batch `401` (FR-DELETE-015).
Telemetry already checks identity inside its own transaction; no change there (verify by `TC-015`).

### Closing the command connection (FR-DELETE-016)

`Connections::close_device(&self, device: &str)`: under the `entries` lock, `entries.remove(device)`. Dropping the
`Entry` drops the request `Sender`, so the connection task's `requests.recv()` returns `None` and it ends with
`End::Close(NORMAL)` (existing path used when a newer connection replaces an old one). `Registration::drop` finds no
entry of its `conn_id` and leaves the map alone. Nothing is awaited under the lock. No change to `serve`. The connection
also ends on its next command or ack by `still_enrolled` (`POLICY`), a second line of defence.

The panel and device routers must share `Connections`: `routers()` already does; `panel_router`/`panel_router_with_clock`
build their own, so the connection test (`TC-016`) uses `routers`, as `ws_*` tests do. `Server::run` uses `routers`.

### Errors and compatibility

| Case | Response |
| --- | --- |
| deleted | `204`, empty body |
| exists, not deletable | `409 device not deletable` |
| no such device (also already deleted, undecodable id) | `404 device not found` |
| database error, pool closed, fault in the transaction | `503 database unavailable` |
| same path on the device listener, any method/headers | `404` (no route) |

`GET /devices` adds one field; clients that ignore unknown fields keep working (the page is the only client).

## Panel page

- `server/static/devices.js`: for each device with `deletable === true`, `item()` appends
  `<button type="button" class="delete">Suprimir</button>` (a real button: keyboard-reachable, Enter activates). The
  handler:
  1. `window.confirm(text)` where `text` is built with string concatenation from `device.name` (plain text, no HTML),
     and says: all data of the device is deleted, it cannot be undone, and its certificate must be revoked in
     Cloudflare because the server does not do it. Cancel → return, no request, no reload (FR-DELETE-022).
  2. `button.disabled = true`; `fetch('/devices/' + encodeURIComponent(id) + '/delete', { method: 'POST' })`
     (FR-DELETE-023).
  3. `204` → reload the list (FR-DELETE-024). Any other status or a rejected fetch → show the message
     «No se ha podido suprimir el device.» in a `#delete-error` element, then reload the list (FR-DELETE-025). A failed
     reload leaves the message and re-enables nothing it should not; the existing `error` state of the list applies.
  4. The initial fetch becomes a `load()` function reused by the reload. The reload keeps the message shown after a
     failed deletion (cleared only at the next deletion attempt).
- `server/static/devices.html`: adds `<p id="delete-error" role="alert" hidden></p>` above the list.
- `server/static/devices.css`: style for `.delete` and `#delete-error`; the entry wraps at 360 px.
- CSP unchanged: no inline script, `connect-src 'self'` covers the POST.

## Documentation

- `server/README.md`: new section for `POST /devices/{device}/delete` (panel listener, 7-day rule with "exactly 7 days
  is not enough", what is deleted, `204`/`404`/`409`/`503` with causes, no body, no fingerprint needed) and the
  `deletable` field in the `GET /devices` section; example ids `dev-a`, fingerprints of one repeated digit only
  (FR-DELETE-026).
- `docs/OPERATIONS.md`: section "Retirar un device" stating that deletion does not revoke the certificate in the
  Cloudflare CA and the manual steps (Zero Trust dashboard → Access → Service auth / mTLS certificates → remove or
  disable the certificate; or, with the Cloudflare API, delete the client certificate of the zone) (FR-DELETE-027).

## Files to change

| File | Change |
| --- | --- |
| `server/migrations/20261212100000_device_created_at.sql` | new, as above |
| `server/src/device_deletion.rs` | new: rule, `delete_device`, handler |
| `server/src/lib.rs` | `mod device_deletion`; `clock` in `PanelState`; route; `panel_router_with_clock`; pass the server clock |
| `server/src/device_list.rs` | `PanelState`, `deletable` |
| `server/src/devices.rs` | `add` stores `created_at` |
| `server/src/command_connection.rs` | `Connections::close_device` |
| `server/static/devices.js`, `devices.html`, `devices.css` | button, confirmation, request, reload |
| `server/README.md`, `docs/OPERATIONS.md` | documentation |

### Manual follow-up

The code stages may edit `server/src/**`, `server/tests/**`, `server/migrations/**`, `server/static/**` and
`server/README.md`; the migration, the static files and the README are applied by the developer stage. Only
`docs/OPERATIONS.md` is outside those paths: a human (or a stage with wider rights) adds its «Retirar un device»
section as specified here. Until it lands, `TC-029` cannot pass. No dependency is added; `Cargo.toml` is unchanged.

## Tests (test case → file)

Existing helpers in `server/tests/common/mod.rs` are extended (`Db::panel_router_with_clock`, a `delete_request`
builder, `seed_device(id, created_at, last_contact)` by SQL, a schema-wide row counter reading `sqlite_master`).

| Test file | TCs |
| --- | --- |
| `server/tests/device_deletion.rs` (in process, `panel_router_with_clock`, `device_router`) | TC-001..TC-015, TC-017, TC-018 (API part), TC-020 |
| `server/tests/device_deletion_ws.rs` (real WebSocket, `routers`) | TC-016 |
| `server/tests/device_deletion_cli.rs` (binary: `device add`, `serve`, SQL seeding) | TC-019, TC-030, TC-031, TC-011 (e2e part) |
| `server/tests/device_deletion_browser.rs` (headless Chrome, `tests/browser`) | TC-018 (page), TC-021..TC-027 |
| `server/tests/device_deletion_readme.rs` | TC-028, TC-029 |

TC-010/TC-014 fault: closed pool, and a `BEFORE DELETE` trigger on `devices` raising `ABORT` after children were
deleted (`Db::execute`). TC-015 runs 50 rounds with concurrent `oneshot` calls on cloned routers over one pool. TC-006
boundary cases use `Clock::manual` and `advance`.

## Requirement map

| TS | Covers | Statement |
| --- | --- | --- |
| TS-DELETE-001 | FR-DELETE-001, 002 | Migration adds and backfills `devices.created_at`; `add` sets it; other writes keep it. |
| TS-DELETE-002 | FR-DELETE-003..005 | `deletable(reference, now)`: strictly more than 7 days, reference = last contact else `created_at`. |
| TS-DELETE-003 | FR-DELETE-006..009, 014, 015 | `delete_device` in one `BEGIN IMMEDIATE` transaction; `204`/`409`/`404`/`503`. |
| TS-DELETE-004 | FR-DELETE-010, 011 | Route only in `panel_routes`, no fingerprint check; absent from `device_routes`. |
| TS-DELETE-005 | FR-DELETE-012, 013, 017..019 | Child tables then `devices` by id; identity and enrolment unchanged. |
| TS-DELETE-006 | FR-DELETE-016 | `Connections::close_device` after commit. |
| TS-DELETE-007 | FR-DELETE-020..025 | `deletable` field; button, confirmation, disabled while waiting, reload, error message. |
| TS-DELETE-008 | FR-DELETE-026, 027 | `server/README.md` and `docs/OPERATIONS.md`. |
| TS-DELETE-009 | (seam) | `panel_router_with_clock` and `PanelState.clock` for the controlled clock. |

## Refactoring

None beyond giving `PanelState` a clock and `device_list::list` the panel state instead of the bare pool. Reason: the
rule needs the server's "now", which is a boundary that tests control. Scope: those two items. Risk: low; the list
tests keep using `panel_router`.

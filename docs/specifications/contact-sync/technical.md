# Technical specification: contact photo and call policy (server)

Functional specifications: `docs/specifications/contact-sync/functional.md` and
`docs/specifications/call-policy/functional.md`. Origin: issue #131 (parent #118). Test cases: `testcases.md` of the
change folder `docs/changes/*-issue-131-*`. Decisions: ADR 0003 (identity by fingerprint, device listener only). No new
ADR. This one document covers both subjects (`CONTACTS` and `CALLPOLICY`); `call-policy/technical.md` points here.
Single component: `server`. The `SCOPE.md` amendment is already on `main` (PR #177) and is out of this change.

## Prerequisite

Device deletion (#138, PR #179: `POST /devices/{device}/delete`, `server/src/device_deletion.rs`, its `CHILD_DELETES`
list and migration `20261212100000_device_created_at.sql`) is on `main`. The working tree this stage read predates it, so
the names below are taken from `docs/specifications/device-deletion/technical.md`. The code stages work on `main` and
must check the real shape of `CHILD_DELETES` (a list of child tables deleted before `devices`); the intent is: add the
two new tables to it, children first.

## Tiers

| Tier | Change |
| --- | --- |
| Database | Two new tables, `contacts` and `call_policies`, by one migration. No call or attempt table (FR-CONTACTS-014). |
| Server (Rust) | New modules `contact_sync` and `call_policy`; `CommandType::UpdateCallPolicy`; routes in `device_routes` and `panel_routes`; `CHILD_DELETES` gains the two tables. |
| Device API | `POST /contacts/{device}/sync`, `GET /policies/{device}/call`. |
| Panel | `PUT /policies/{device}/call`. No page. |
| Android app, agent | Not affected: the locator's use of the routes is another change. |
| API contract | None in the repo (no contract file); the routes are documented in `server/README.md` (FR-CONTACTS-015, FR-CALLPOLICY-018). Single component, so no `contract.md`. |

## Persistence and migration

New `server/migrations/20261222120000_contacts_and_call_policies.sql` (later than the newest on `main`,
`20261212100000`):

```sql
-- Contact photo and call policy of a device (issue #131). No call log.
CREATE TABLE contacts (
    device_id TEXT NOT NULL REFERENCES devices (id),
    position  INTEGER NOT NULL,          -- order as sent, from 0
    name      TEXT NOT NULL,
    number    TEXT NOT NULL,             -- E.164
    PRIMARY KEY (device_id, position)
) STRICT;

CREATE TABLE call_policies (
    device_id      TEXT PRIMARY KEY REFERENCES devices (id),
    mode           TEXT NOT NULL CHECK (mode IN ('OFF', 'ALL_CONTACTS', 'EXPLICIT_LIST')),
    allowed_numbers TEXT NOT NULL,       -- JSON array of E.164 strings, order kept
    default_region TEXT NOT NULL
) STRICT;
```

- `contacts` has no unique constraint on name or number (duplicates are stored as sent, FR-CONTACTS-004); `position`
  keeps the order and makes the primary key unique per row.
- `allowed_numbers` is one JSON text: the list is only ever read and replaced whole, so a child table adds nothing.
- Migration: additive, creates two tables. Rollback: the previous binary ignores them; dropping them is not needed. Data
  at risk: none. No data deletion beyond the replacement the feature itself specifies (the old photo is replaced; no
  history by design).
- Deletion (FR-CONTACTS-011, FR-CALLPOLICY-015, FR-CALLPOLICY-015 for commands): add `contacts` and `call_policies` to
  `CHILD_DELETES`, before `devices`. `commands` is already there, so `UPDATE_CALL_POLICY` commands go with it. The
  schema-wide deletion test of #138 reads `sqlite_master`, so it fails if one is forgotten.

## Server

### Shared validation

`server/src/contact_sync.rs` exposes `pub(crate) fn is_e164(text: &str) -> bool`: `+`, then 2 to 15 ASCII digits, the
first not `0`. `call_policy` reuses it. A body is parsed with `serde_json::from_slice::<serde_json::Value>` and checked
by hand, so each wrong type gives `400` and `serde` defaults never accept a wrong shape. Bodies are read with
`axum::body::Bytes` after the identity check (device route) with a limit of 1 MiB (`to_bytes`, as `commands::ack`);
5000 contacts of 100 characters and a 15-digit number stay below it. A body over the limit is `400`.

### `POST /contacts/{device}/sync` (device) — `contact_sync::sync`

Signature `(State<DeviceState>, Result<Path<String>, PathRejection>, HeaderMap, Body) -> Response`.

1. `identity::authenticate` first; its rejection is returned unchanged, so every identity failure equals telemetry's
   `401` (FR-CONTACTS-001, 002) and a bad body never reaches `400` before it.
2. Read and validate: JSON object with `contacts` as an array of at most 5000 elements; each an object with `name`
   (string, not only whitespace, `chars().count()` in 1..=100) and `number` (string, `is_e164`). Other fields are
   ignored. Anything else → `400 invalid contacts\n`, nothing written (FR-CONTACTS-009, 010). Validation of the whole
   body completes before the first write.
3. One write transaction, `pool.begin_with("BEGIN IMMEDIATE")`: `still_enrolled` (no → `401`, as the other routes),
   `DELETE FROM contacts WHERE device_id = ?`, one `INSERT` per contact with its `position`, `commit`. The write lock
   serialises concurrent syncs, so the final photo is exactly one body (FR-CONTACTS-008); a failure drops the
   transaction and keeps the old photo (FR-CONTACTS-006). Inserts run in a loop inside the transaction (5000 rows, no
   batching needed).
4. `200` with `{"contacts": N}` (`N` = number of contacts stored). Database error → `503 database unavailable` via
   `identity::database_unavailable` (FR-CONTACTS-013). `last_contact` is not touched.

Registered in `device_routes` only, so the panel answers `404` (FR-CONTACTS-012). No route reads the photo.

### Policy value — `call_policy`

```rust
pub(crate) struct CallPolicy { mode: Mode, allowed_numbers: Vec<String>, default_region: String }
```

`Mode` is an enum with `serde` names `OFF`, `ALL_CONTACTS`, `EXPLICIT_LIST`; `CallPolicy` derives `Serialize` with the
fields in that order and `PartialEq`. `CallPolicy::default()` is `OFF`, `[]`, `ES`. `CallPolicy::parse(bytes)` validates
by hand from a `Value`: object with the three fields, `mode` one of the three strings, `allowed_numbers` an array of at
most 1000 strings that pass `is_e164`, `default_region` a string of exactly two ASCII uppercase letters; extra fields are
ignored. Equality is on the three fields with the list compared in order, so a change of order or of region only is a
difference (FR-CALLPOLICY-010).

### `GET /policies/{device}/call` (device) — `call_policy::query`

`authenticate`, then `SELECT mode, allowed_numbers, default_region FROM call_policies WHERE device_id = ?` on the pool;
no row → `CallPolicy::default()`. `200` with the JSON object. A stored row that does not decode (unknown mode, bad JSON)
is a database fault → `503`. Writes nothing and does not touch `last_contact` (FR-CALLPOLICY-001..003). `Cache-Control`
is not set (device client; same as `commands::query`).

### `PUT /policies/{device}/call` (panel) — `call_policy::change`

Signature `(State<PanelState>, Result<Path<String>, PathRejection>, Body) -> Response`. Headers are never read
(FR-CALLPOLICY-008).

1. An undecodable path segment → `404 device not found\n` (`commands::device_not_found`, made `pub(crate)`).
2. Read the body (limit 1 MiB) and `CallPolicy::parse`; failure → `400 invalid policy\n`. Order: the device existence is
   checked inside the transaction, so an unknown device with an invalid body gives `400` and an unknown device with a
   valid body `404` (FR-CALLPOLICY-006, 007; nothing is written in either case).
3. One transaction `BEGIN IMMEDIATE`: device row missing → `404`. Read the current policy (stored or default).
   `INSERT ... ON CONFLICT (device_id) DO UPDATE` the new one (replacement). If the new policy differs from the current
   one and the device has no `UPDATE_CALL_POLICY` command with status `pending`, insert one
   (`type = 'UPDATE_CALL_POLICY'`, `status = 'pending'`, `created_at = now_ms()`), same insert as `request_location`.
   `commit`. Policy and command are in the same transaction: both or neither (FR-CALLPOLICY-017). A policy equal to the
   current one still rewrites the row (idempotent) and creates no command (FR-CALLPOLICY-011); when none was stored and
   the policy equals the default, the row is still stored.
4. After commit, when a command was created: `state.connections.deliver(&device, id)` (the same call as `refresh`), so an
   open connection receives it in under 1 second and the command becomes `sent`; no connection leaves it `pending`
   (FR-CALLPOLICY-012). The response does not carry the command.
5. `200` with the stored policy. Database error → `503`.

`BEGIN IMMEDIATE` serialises concurrent puts: at most one `pending` command remains and the final row is one of the
bodies (FR-CALLPOLICY-013). The check for a pending command filters by type, so `REQUEST_LOCATION` pending neither blocks
it nor is blocked by it, and `request_location` already filters by `REQUEST_LOCATION` (FR-CALLPOLICY-014; test only, no
change there). A revoked device (`fingerprint IS NULL` row) still exists, so it accepts the put (FR-CALLPOLICY-004).

The route is registered only in `panel_routes` (and `GET` only in `device_routes`): the other method on each listener
finds no route and answers `404` or `405` with no policy (FR-CALLPOLICY-016). Axum answers `405` for a known path with
another method on the same router; the two paths are registered on both routers only if needed, which they are not:
the device router has the `GET` route for the path, so a `PUT` there gives `405`; the panel router has the `PUT` route,
so a `GET` there gives `405`. Both are allowed by the specification.

### Command type

`commands::CommandType` gains `UpdateCallPolicy` (`#[serde(rename = "UPDATE_CALL_POLICY")]`); `parse` accepts both
strings; an `as_str` for the type is added where the insert needs it. The command body is unchanged: the same four
fields, no policy (FR-CALLPOLICY-012). `command_connection` sends commands through `Command`, so it needs no other
change; verify with `TC-031` that a message of the new type is accepted and acked by the device like any other.

### Errors

| Route | Case | Response |
| --- | --- | --- |
| `POST /contacts/{device}/sync` | identity failure | `401 unauthorized` (as telemetry) |
| | invalid body | `400 invalid contacts` |
| | stored | `200 {"contacts": N}` |
| | database | `503 database unavailable` |
| `GET /policies/{device}/call` | identity failure | `401` |
| | ok | `200` policy |
| | database | `503` |
| `PUT /policies/{device}/call` | no such device / undecodable id | `404 device not found` |
| | invalid body | `400 invalid policy` |
| | ok | `200` policy |
| | database, or failure inserting the command | `503`, nothing changed |

Compatibility: no existing response changes. An old client never sees the new command type. A binary that predates the
migration never reads the new tables.

## Documentation

`server/README.md`: a section for `POST /contacts/{device}/sync` and one for the two policy routes, with listener,
identity, body, rules, the three modes, the default policy, the 1000 and 5000 limits, `UPDATE_CALL_POLICY` and when it is
created, every status code with its cause, the statement that the server keeps no call log, and fake values only
(`+15555550101`, ids like `dev-a`). `TC-016` checks literal strings: `POST /contacts/{device}/sync`,
`GET /policies/{device}/call`, `PUT /policies/{device}/call`, `UPDATE_CALL_POLICY`, `OFF`, `ALL_CONTACTS`,
`EXPLICIT_LIST`, `ES`, `1000`, and the codes. The glossary terms (foto de la agenda, política de llamadas, números
permitidos, región por defecto) are added to `docs/GLOSSARY.md` if the amendment did not already.

## Files to change

| File | Change |
| --- | --- |
| `server/migrations/20261222120000_contacts_and_call_policies.sql` | new, as above |
| `server/src/contact_sync.rs` | new: `is_e164`, validation, `sync` |
| `server/src/call_policy.rs` | new: `CallPolicy`, `query`, `change` |
| `server/src/commands.rs` | `CommandType::UpdateCallPolicy`; `device_not_found` `pub(crate)` |
| `server/src/lib.rs` | `mod contact_sync; mod call_policy;` routes in `device_routes` and `panel_routes` |
| `server/src/device_deletion.rs` | add `contacts`, `call_policies` to `CHILD_DELETES` |
| `server/README.md` | documentation |
| `docs/GLOSSARY.md` | terms, if missing |

### Manual follow-up

The code stages may edit only `src/**` and `tests/**` of the component. The migration, `server/README.md` and
`docs/GLOSSARY.md` are outside those paths, so a human (or a stage with wider rights) applies them as specified here.
Until the migration lands, the tests that touch `contacts` and `call_policies` cannot pass; `TC-016` also needs the
README. No dependency is added; `Cargo.toml` is unchanged.

## Tests (test case → file)

Extend `server/tests/common/mod.rs` with builders for the three requests and a reader of the `contacts` and
`call_policies` tables by SQL.

| Test file | TCs |
| --- | --- |
| `server/tests/contact_sync.rs` (in process, `device_router`, `panel_router`) | TC-001..TC-015 |
| `server/tests/call_policy.rs` (in process) | TC-017..TC-030, TC-032, TC-033, TC-036 |
| `server/tests/call_policy_ws.rs` (real WebSocket, `routers`) | TC-031 |
| `server/tests/call_policy_deletion.rs` | TC-034 (and the deletion part of TC-012) |
| `server/tests/contact_sync_readme.rs` | TC-016 |
| `server/tests/contact_sync_feature_path.rs` | TC-035 |

Faults for TC-014 and TC-027: closed pool; a `BEFORE INSERT` trigger on `contacts` that raises `ABORT` for one name
(halfway failure); a `BEFORE INSERT` trigger on `commands` for type `UPDATE_CALL_POLICY` (policy write rolled back).
TC-011 and TC-032 use 20 concurrent `oneshot` calls on cloned routers over one pool. TC-015 lists the expected table
names literally from `sqlite_master`.

## Requirement map

| TS | Covers | Statement |
| --- | --- | --- |
| TS-CONTACTS-001 | FR-CONTACTS-001, 002 | `sync` authenticates before reading the body; same `401` as telemetry. |
| TS-CONTACTS-002 | FR-CONTACTS-003..006, 008, 009, 010 | Whole-body validation, then delete and insert in one `BEGIN IMMEDIATE` transaction. |
| TS-CONTACTS-003 | FR-CONTACTS-007, 011 | Rows keyed by `device_id`; `contacts` in `CHILD_DELETES`. |
| TS-CONTACTS-004 | FR-CONTACTS-012, 013 | Route in `device_routes` only; `503` on database error. |
| TS-CONTACTS-005 | FR-CONTACTS-014 | No call or attempt table or route; migration creates only `contacts` and `call_policies`. |
| TS-CONTACTS-006 | FR-CONTACTS-015, FR-CALLPOLICY-018 | `server/README.md`. |
| TS-CALLPOLICY-001 | FR-CALLPOLICY-001..003 | `query`: stored or default policy; shared identity check. |
| TS-CALLPOLICY-002 | FR-CALLPOLICY-004..009 | `change`: parse, replace in one transaction, `404`/`400`, no header use. |
| TS-CALLPOLICY-003 | FR-CALLPOLICY-010..014 | Command created in the same transaction when the policy differs and none is pending; delivered after commit. |
| TS-CALLPOLICY-004 | FR-CALLPOLICY-015 | `call_policies` in `CHILD_DELETES`; commands deleted with the rest. |
| TS-CALLPOLICY-005 | FR-CALLPOLICY-016, 017 | One method per listener; `503` and all-or-nothing. |

## Refactoring

None, beyond making `commands::device_not_found` `pub(crate)` and moving no code. The validation helper `is_e164` lives in
`contact_sync` and is reused; no unrelated change.

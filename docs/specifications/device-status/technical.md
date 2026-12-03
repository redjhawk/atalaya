# Technical specification: device status in the panel (battery, network, last seen)

Functional specification: `functional.md` (this folder). Origin: issue #15 (parent #2). Use cases:
`docs/use-cases/device-status/`. Test cases:
`docs/changes/2026-11-28-1746-issue-15-server-estado-del-device-en-el-panel-bat/testcases.md`.
Decisions: ADR 0003 (the fingerprint header is trusted on the device listener only; the panel never
reads it).

Issue #86 adds `sample.tracking` to the response and the `#tracking` line to the status block:
`../tracking-status/technical.md` (TS-TRKSTATUS-005 – -009).

## Prerequisite: #12, #13 and #14 merged first

This change reads what three unmerged changes deliver, and the code stages build on top of them. They
never re-create those tables, routes, pages or helpers:

| Change | What this change uses |
| --- | --- |
| #12 (`ai-dev/issue-12`, PR #36) | `devices (id, name, fingerprint, last_contact)`; `fixes`; `POST /telemetry/{device}` and its `BEGIN IMMEDIATE` store; the enrolment CLI; `device_router(pool, fingerprint_header)`, `panel_router(pool)`; test helpers in `server/tests/common/mod.rs` (`Db`, `Cli`, `ServerProcess`, `free_port`, `request`, `send`, `now_ms`, `HEADER`). |
| #13 (`ai-dev/issue-13`, only its functional specification exists today) | The batch body of `POST /telemetry/{device}` (`fixes`, `samples`, `200` with the ids) and the table where it stores samples. |
| #14 (`ai-dev/issue-14`) | `GET /map/{device}`, `server/static/map.html`, `map.js`, `map.css`, `server/src/panel_assets.rs`, its CSP, `GET /locations/{device}`, and the browser driver `server/tests/browser/mod.rs`. |

If, when the tests stage starts, the branch lacks any of `server/src/telemetry.rs` with batch intake,
the samples table migration, `server/static/map.js` or `server/tests/browser/mod.rs`, the stage writes
`blocked.md` naming the missing prerequisite (manual follow-up 1).

### Names assumed from #13

#13 has no technical specification yet. This document assumes its samples table is:

```sql
CREATE TABLE samples (
    id               INTEGER PRIMARY KEY,  -- rowid, insertion order
    device_id        TEXT NOT NULL REFERENCES devices (id),
    client_id        TEXT NOT NULL,        -- the sample's `id` in the batch
    ts               INTEGER NOT NULL,     -- Unix ms, device clock
    battery_level    INTEGER NOT NULL,
    battery_charging INTEGER NOT NULL,     -- 0 / 1
    network_type     TEXT NOT NULL,        -- 'wifi' | 'mobile' | 'none'
    network_signal   INTEGER,              -- dBm; NULL when the sample had none
    received_at      INTEGER NOT NULL,     -- Unix ms, server clock
    UNIQUE (device_id, client_id)
) STRICT;
```

When #13's names differ, the code stage uses #13's names and keeps the semantics this document
needs: one row per stored sample, an integer rowid that grows with insertion, a resent client id never
inserted or updated (FR-TELEMETRY-BATCH-003, 005), and a signal that is absent, not `0`, when the
sample had none. If #13 stores samples in a way that cannot give "highest `ts`, then last stored" (for
example, no rowid or an upsert that rewrites rows), the code stage writes `blocked.md`.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, panel | New `GET /status/{device}`. |
| Server HTTP, device API | `POST /telemetry/{device}` sets the last contact on every accepted batch (verified, changed only if #13 does not already do it). No route added, so `/status/{device}` is `404` there by construction (FR-STATUS-022). |
| Server persistence (SQLite) | Read only for the status. One new migration adds an index on `samples (device_id, ts)` unless #13 already has one. No new table: the last contact is #12's `devices.last_contact`. |
| Server static files (`server/static/`) | #14's map page gains the status block (HTML, JS, CSS). |
| Locator app (`apps/locator/`) | Not affected: the batch format is #13's. |
| Agent (`agent/`) | Not affected. |

No new dependency: `serde`, `serde_json` through `axum::Json`, `sqlx`.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-STATUS-001 | FR-STATUS-001, 002, 003 | `GET /status/{device}` on `panel_router` runs the single query of "Status query" and answers `200`, `application/json`, with `Status { last_contact, sample }`. |
| TS-STATUS-002 | FR-STATUS-001, 002 | `last_contact` is `devices.last_contact` as stored, `null` when the column is `NULL`. A revoked device (`fingerprint IS NULL`) keeps its row and is served. |
| TS-STATUS-003 | FR-STATUS-003 | The sample is the device's row with the highest `ts`, ties broken by the highest rowid (`ORDER BY ts DESC, id DESC LIMIT 1`). No row → `"sample": null`. |
| TS-STATUS-004 | FR-STATUS-003 | Serialisation has exactly the keys of "Response types": `signal` is omitted (`skip_serializing_if`) when the column is `NULL`; `charging` is a JSON boolean; no client id, `received_at` or device id is serialised. |
| TS-STATUS-005 | FR-STATUS-004 | Both the device row and the sample subquery are filtered by the route's `{device}`; no other device's row can be read. |
| TS-STATUS-006 | FR-STATUS-005 | No device row → `404`, body `unknown device\n`. A `{device}` segment that does not decode (`PathRejection`) is also `404`: it names a device that cannot exist. |
| TS-STATUS-007 | FR-STATUS-006 | Any `sqlx` error (including a closed pool) → `503`, body `database unavailable\n`. |
| TS-STATUS-008 | FR-STATUS-007 | The handler takes no `HeaderMap` and the panel router has no access to the fingerprint header. |
| TS-STATUS-009 | FR-STATUS-008 | The handler runs one `SELECT` and nothing else. |
| TS-STATUS-010 | FR-STATUS-009 | Every accepted `POST /telemetry/{device}` runs, inside its store transaction and after its fingerprint re-check, `UPDATE devices SET last_contact = MAX(COALESCE(last_contact, 0), ?) WHERE id = ?` with the reception time taken at the start of the handler. It runs whether the batch inserted rows or every id was already known, and whether it carried fixes, samples or both. A rejected request (identity, body, panel) returns before the transaction, so it changes nothing. |
| TS-STATUS-011 | FR-STATUS-010 | The status never reads `fixes`. Nothing in this change derives the last contact from fixes or deletes it. |
| TS-STATUS-012 | FR-STATUS-011 – 021 | `map.js` fetches `/status/{device}` once, at page start, independently of the fixes loads, and renders the status block of "Page contract". |
| TS-STATUS-013 | FR-STATUS-012, 013 | Texts: `level + " %"` (ASCII space); `"cargando"` / `"sin cargar"`; `wifi` → `"WiFi"`, `mobile` → `"Datos móviles"`, `none` → `"Sin red"`; signal `signal + " dBm"`, `"señal desconocida"` when absent and the type is not `none`, hidden for `none`. |
| TS-STATUS-014 | FR-STATUS-014 | `formatLastSeen(lastContact, now)` with `d = now - lastContact`: `d < 60000` (negative included) → `"hace menos de 1 min"`; `d < 3600000` → `"hace " + floor(d / 60000) + " min"`; `d < 86400000` → `"hace " + floor(d / 3600000) + " h"`; else `"hace " + floor(d / 86400000) + " d"`. |
| TS-STATUS-015 | FR-STATUS-015 | `now` is `Date.now()`, read on every render. A `setInterval` of 1000 ms re-renders the last-seen text; it never fetches. |
| TS-STATUS-016 | FR-STATUS-018 | The day controls of #14 (`load()`) never touch the status block, and the status fetch is never repeated. |
| TS-STATUS-017 | FR-STATUS-016, 017, 019, 020, 021 | The block shows exactly one state: `loading`, `ok`, `no-samples`, `never`, `error` or `unknown-device`, with the texts and visibility of "Page contract". |
| TS-STATUS-018 | FR-STATUS-022 | The route is added to `panel_router` only; `device_router` gains no route. |
| TS-STATUS-019 | FR-STATUS-003 | Migration `samples_by_device_ts` adds `CREATE INDEX samples_by_device_ts ON samples (device_id, ts);` so the latest-sample subquery reads one index entry (the rowid is in every index entry, so `ORDER BY ts DESC, id DESC` is served by the index). |
| TS-STATUS-020 | FR-STATUS-023 | `server/README.md` documents the route, the status block and the index. |

## Components

### `server/src/status.rs` (new)

- `pub async fn show(State<SqlitePool>, Result<Path<String>, PathRejection>) -> Response`.
- Response types:

  ```rust
  #[derive(Serialize)]
  struct Status { last_contact: Option<i64>, sample: Option<Sample> }

  #[derive(Serialize)]
  struct Sample { ts: i64, battery: Battery, network: Network }

  #[derive(Serialize)]
  struct Battery { level: i64, charging: bool }

  #[derive(Serialize)]
  struct Network {
      #[serde(rename = "type")]
      kind: String,
      #[serde(skip_serializing_if = "Option::is_none")]
      signal: Option<i64>,
  }
  ```

  `Option` fields without `skip_serializing_if` serialise as `null`, so `last_contact` and `sample`
  are always present.
- The `{device}` value is not validated against #12's id rules: an id that cannot exist finds no row
  and gets `404`.
- Successful responses carry `cache-control: no-store`, as #14's `/locations/` does: the edge and
  the browser never keep telemetry.

### Status query

One statement, so the device row and its sample come from the same snapshot:

```sql
SELECT d.last_contact,
       s.ts, s.battery_level, s.battery_charging, s.network_type, s.network_signal
FROM devices d
LEFT JOIN samples s
  ON s.id = (SELECT id FROM samples
             WHERE device_id = d.id
             ORDER BY ts DESC, id DESC
             LIMIT 1)
WHERE d.id = ?
```

No row → `404`. A row with `s.ts` `NULL` → `"sample": null`. The row is read with `sqlx::query_as`
into a tuple of `Option`s (`Option<i64>`, `Option<i64>`, `Option<i64>`, `Option<bool>`,
`Option<String>`, `Option<i64>`); `battery_charging` stored as `0`/`1` decodes as `bool`.

### `server/src/lib.rs`

- `pub mod status;`
- `panel_router(pool)` keeps its signature and gains `.route("/status/{device}", get(status::show))`.
- `device_router` is not touched.

### `server/src/telemetry.rs` (#13's batch intake)

Implementation note: #13's merged `store` already runs the `MAX(COALESCE(last_contact, 0), ?)`
update once per accepted batch, after the fingerprint re-check and before `commit`, so this change
leaves `telemetry.rs` untouched.

The code stage reads #13's store function and checks TS-STATUS-010. #12's version only updates the
last contact after a fix insert affected a row; with batches that would miss sample-only batches and
fully resent batches. If #13 keeps that shape, the code stage moves the `UPDATE devices SET
last_contact …` out of the "rows inserted" branch so it runs once per accepted batch, after the
fingerprint re-check and before `commit`. The re-check stays: when the fingerprint no longer matches,
the transaction is dropped and nothing (rows or last contact) changes. No other change to the
telemetry route.

### `server/migrations/<version>_samples_by_device_ts.sql` (new, conditional)

```sql
-- Latest sample of one device for the panel status (issue #15).
CREATE INDEX samples_by_device_ts ON samples (device_id, ts);
```

`<version>` is greater than every migration version in the base branch (the latest there is
`20261129190000_commands.sql`): the file is `20261129200000_samples_by_device_ts.sql`. #13's
migration (`20261129000000_client_ids_and_samples.sql`) has no index on `samples (device_id, ts)`,
so this one is added.

### `server/static/map.html`, `map.js`, `map.css` (#14's page, changed)

See "Page contract". The CSP of #14 (`connect-src 'self'`) already allows the status fetch; the page
response and `panel_assets.rs` are unchanged apart from the embedded bytes.

## Data flow

### `GET /status/{device}` (panel listener)

1. Path extraction; a rejection → `404`.
2. The status query; error → `503`; no row → `404`.
3. `200`, `axum::Json(Status { .. })`, `cache-control: no-store`.

### `POST /telemetry/{device}` (device listener)

Unchanged from #12/#13 except TS-STATUS-010: reception time → identity check → body validation →
`BEGIN IMMEDIATE` → re-check fingerprint and insert new fixes and samples → update last contact →
commit → `200`.

### Browser

1. On start, after #14's own start-up (map, day, first `load()`), `map.js` calls `loadStatus()`
   once:
   1. Block state `loading`.
   2. `fetch("/status/" + encodeURIComponent(deviceId), { cache: "no-store" })`.
   3. `200` and a body that passes `isStatus(body)` → store it and render; `last_contact === null` →
      `never`; `sample === null` → `no-samples`; otherwise `ok`.
   4. `404` → `unknown-device` (the block is hidden; #14's `#status` shows "El device no existe.").
   5. Any other status, a rejected `fetch`, a body that is not JSON or fails `isStatus` → `error`.
2. `isStatus(body)`: `last_contact` is `null` or a finite number; `sample` is `null` or an object with
   a finite number `ts`, `battery.level` a finite number, `battery.charging` a boolean,
   `network.type` one of `wifi`, `mobile`, `none`, and `network.signal` either absent or a finite
   number.
3. `setInterval(renderLastSeen, 1000)` starts once; it updates `#last-seen-text` only in states `ok`
   and `no-samples`.
4. #14's `load()` (day changes) never calls `loadStatus()` nor touches the block. A fixes failure does
   not affect the block, and a status failure does not affect the map.

All text is set with `textContent`; no response value goes through `innerHTML`.

## Page contract

New elements, in DOM order after #14's `#last` and before `#map`, so the block sits between the
controls and the map and is visible without scrolling on a 360 × 640 screen. Element ids and
`data-state` values are what the browser tests read; the code stage keeps them.

| Element | Purpose |
| --- | --- |
| `#device-status` | Container, `data-state` = the block state, `aria-live="polite"`. `hidden` only in `unknown-device`. |
| `#device-status-message` | The state message, below. `hidden` in `ok`. |
| `#battery` | Static label "Batería:" plus `#battery-level` ("72 %") and `#battery-charging` ("cargando" / "sin cargar"). Visible only in `ok`. |
| `#network` | Static label "Red:" plus `#network-type` and `#network-signal`. Visible only in `ok`; `#network-signal` is `hidden` when the type is `none`. |
| `#last-seen` | Static label "Última vez visto:" plus `#last-seen-text` ("hace …"). Visible only in `ok` and `no-samples`. |

| `data-state` | `#device-status-message` | `#battery`, `#network` | `#last-seen` |
| --- | --- | --- | --- |
| `loading` | `Cargando estado…` | hidden | hidden |
| `ok` | hidden | visible | visible |
| `no-samples` | `No hay datos de batería ni de red.` | hidden | visible |
| `never` | `El device no ha reportado nunca.` | hidden | hidden |
| `error` | `No se ha podido cargar el estado.` | hidden | hidden |
| `unknown-device` | whole `#device-status` hidden | | |

Hidden means the `hidden` attribute; the CSS gives `[hidden] { display: none !important; }` so no
layout rule shows it. `map.css`: `#device-status` is a flex row with `flex-wrap: wrap` and a small gap,
never wider than the viewport; the map keeps filling the remaining height. Labels contain no "%", no
network type, no "dBm" and no "hace", so the "not visible" checks of the test cases only match the
values.

## Errors

| Route | Condition | Status | Body |
| --- | --- | --- | --- |
| `GET /status/{device}` | Device row exists | `200` | `{"last_contact": …, "sample": …}` |
| | No device row, or an undecodable segment | `404` | `unknown device\n` |
| | Database error | `503` | `database unavailable\n` |
| `GET /status/{device}` on the device API | | `404` | axum default |
| Other method on `/status/{device}` (panel) | | `405` | axum default |

Error bodies are `text/plain; charset=utf-8`.

## Concurrency and compatibility

- The status is one `SELECT` on the shared pool; WAL lets it run while a telemetry writer holds its
  lock, and its snapshot is consistent between the device row and the sample.
- Concurrent telemetry requests are serialised by `BEGIN IMMEDIATE`; the `MAX` keeps the latest
  reception time even if an earlier-received request commits later, which TC-015 accepts. If the
  server clock steps backwards, the last contact keeps the earlier, larger value until reception
  times pass it again; accepted, as in #12.
- `panel_router(pool)` and `device_router(pool, fingerprint_header)` keep their signatures; existing
  tests compile unchanged.
- #14's page keeps its ids, states and behaviour; its browser tests keep passing because the new
  block uses new ids and its own fetch. #14's tests that count requests to `/locations/` are not
  affected by the extra request to `/status/`.
- The route exposes telemetry with no server-side login, as the functional specification states: the
  panel listener must stay reachable only through the hostname behind the edge login (SCOPE security
  requirements). Human review checks that this holds.

## Migration

- Forward: `CREATE INDEX samples_by_device_ts ON samples (device_id, ts);`, applied by `open_database`
  on startup and by every CLI subcommand. It locks `samples` for writes while it builds; with one
  device's volume, well under a second.
- Rollback: stop the server, run `DROP INDEX samples_by_device_ts;` and
  `DELETE FROM _sqlx_migrations WHERE version = <version>;`, then start the older binary (without the
  second statement `sqlx` refuses to start on an unknown applied migration).
- Data at risk: none. The migration changes no row; the status route only reads.
- Being a schema migration, the factory leaves the merge to a human.

## Files to change

| File | Change |
| --- | --- |
| `server/src/status.rs` | New: query, response types, handler. |
| `server/src/lib.rs` | `pub mod status;` and the panel route. |
| `server/src/telemetry.rs` | Only if needed for TS-STATUS-010: last contact on every accepted batch. |
| `server/migrations/<version>_samples_by_device_ts.sql` | New unless #13 already has the index. |
| `server/static/map.html` | The status block elements. |
| `server/static/map.js` | `loadStatus`, `isStatus`, `formatLastSeen`, rendering, the 1 s tick. |
| `server/static/map.css` | Layout of the block, `[hidden]` rule. |
| `server/README.md` | Panel section: `GET /status/{device}` on the panel listener only; response with `last_contact` and `sample` (`ts`, `battery.level`, `battery.charging`, `network.type`, optional `network.signal`), times in Unix ms; `last_contact` `null` when the device never reported, `sample` `null` without samples; `200`/`404`/`503` with causes; `cache-control: no-store`. The map page's status block. Telemetry section: every accepted request sets the last contact. Schema: the new index. Examples with ids like `dev-ejemplo-1` and fake values. |

## Test files

| File | Test cases | Level |
| --- | --- | --- |
| `server/tests/status.rs` | TC-002 – TC-017 | integration: `Db`, both routers via `oneshot` on one pool, devices enrolled and revoked with `Cli`, telemetry sent with a `post_batch` helper |
| `server/tests/status_browser.rs` | TC-001, TC-018 – TC-027 | e2e (browser): `ServerProcess`, `Cli`, `tests/browser/mod.rs` |
| `server/tests/browser/mod.rs` | — | #14's driver, extended (below) |
| `server/tests/common/mod.rs` | — | #12's helpers; gains `post_batch(router, device, fingerprint, json) -> (StatusCode, Vec<u8>)` and a TCP variant if #13 did not add them |
| — | TC-028 | inspection by the reviewer |

Notes for the tests stage:

- Reception bracket: `common::now_ms()` right before `send` and right after it returns. There is no
  server clock seam; the bracket stays.
- JSON: compare `ts`, `level`, `signal`, `last_contact` with `as_i64()`, and key sets for "exact
  keys". TC-005 checks that `network` has no `signal` key, not that it is `null`.
- TC-010: close `db.pool` after enrolling and sending, then call the panel router.
- TC-016: `DELETE FROM fixes WHERE device_id = ?` through `db.pool` is the one side channel.
- TC-011: compare full body bytes across the four header variants.
- TC-013's panel case sends the valid batch to `panel_router` and expects `404`.

### Browser driver extensions

`server/tests/browser/mod.rs` (from #14) gains, without changing its existing behaviour:

- Request control for any path prefix, not only `/locations/`: hold and release, fulfil with a status
  code (`503`, `500`), fail at network level, and a count of paused requests per path. TC-001 and
  TC-024 hold `/status/`; TC-025 fulfils or fails it; TC-020 and TC-023 count it.
- A controllable clock: an init script (`Page.addScriptToEvaluateOnNewDocument`) that makes
  `Date.now()` and the no-argument `new Date()` return a test-set value `T`, frozen until the test
  changes it through `Runtime.evaluate` (to set `L + Δ` or move it forward). `Date` with arguments is
  unchanged. Frozen-clock cases (TC-001, TC-018 – TC-023, TC-027) do not assert Leaflet's viewport:
  Leaflet times its pan animation with `new Date()`. TC-025 keeps #14's advancing clock at
  2026-11-18 12:00:00 Europe/Madrid.
- L-clock: read `L` from `GET /status/{device}` on the panel over TCP before opening the page, set
  `T = L + Δ`, then navigate.
- After moving `T`, poll `#last-seen-text` every 50 ms for up to 3 s (the page re-renders every
  second).
- Waiting for the block: poll `#device-status` `data-state` until it is not `loading`, failing after
  10 s.
- Visibility reads: an element counts as visible when neither it nor an ancestor has `hidden`, its
  computed `display` is not `none`, and its bounding box intersects the viewport. TC-027 also checks
  `document.documentElement.scrollWidth <= innerWidth`.

## Refactoring

None.

## Manual follow-ups

1. Merge #12 (PR #36), then #13 (its factory run is stopped at the specification with open
   questions), then #14 into `main`, and update this branch from `main` before the tests stage.
   Without them the tables, batch intake, map page and browser driver this change builds on do not
   exist.
2. CI (`.github/workflows`, not editable here): as for #14, the runner needs Chromium or Chrome on
   `PATH`, or `ATALAYA_TEST_BROWSER` set.
3. Edge (operator's Cloudflare configuration): `/status/*` is reachable only on the panel hostname
   behind the login, and the edge does not cache it.
4. Human review: the change may touch the authenticated telemetry route (TS-STATUS-010) and adds a
   schema migration.

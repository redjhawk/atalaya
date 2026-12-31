# Technical specification: burst panel (issue #156)

Functional specification: `functional.md` (same folder). Test cases: `docs/changes/2026-12-31-0900-issue-156-141-mostrar-las-capturas-registradas-en/testcases.md`.
Builds on `burst-intake` (#155, already on `main`: tables `bursts` and `burst_files`, `bursts::FILES`, deletion in
`CHILD_DELETES`). Decisions respected: ADR 0003 (the panel listener has no device identity; the header is ignored).
Sensitive change (captures of the anti-theft mode): human review required.

## Components

| Tier | Status |
|---|---|
| `server` | Changed (the only component). |
| `locator` | Not affected: capture and resend are other parts of #141. |
| `agent` | Not affected: the module never talks to the network. |
| API contract file | `contract.md` (same folder) fixes the new panel routes. No other component consumes them: only the panel page, served by the same binary. |

No migration: the tables of #155 are read as they are. No new dependency.

## Design

A new module `server/src/burst_panel.rs` with two handlers on the panel router, plus a page and its static files. State is
`PanelState` (pool only). Both handlers are read-only.

### Routes (`server/src/lib.rs`, `panel_routes` only)

- `.route("/anti-theft/{device}/bursts", get(burst_panel::list))`
- `.route("/anti-theft/{device}/bursts/{burst}/{file}", get(burst_panel::file))`
- `.route("/anti-theft-captures/{device}", get(panel_assets::captures_page))`

Plus `pub mod burst_panel;`. Nothing is added to `device_routes`, so the device listener answers `404` (FR-BURSTPANEL-016).
The `/static/*` files are panel-only already. No route conflicts: `bursts` is a new literal segment under
`/anti-theft/{device}/`.

### List: `burst_panel::list`

1. Path `Result<Path<String>, PathRejection>`; a rejection → `404` (as `anti_theft::show`).
2. In one read transaction (`pool.begin()`, so the bursts and the files come from the same snapshot):
   - device exists (`SELECT 1 FROM devices WHERE id = ?`; revoked devices keep their row, FR-BURSTPANEL-009) else `404`
     with `commands::device_not_found()`;
   - `SELECT id, ts, received_at, lat, lon, acc, fix_ts, prov FROM bursts WHERE device_id = ? ORDER BY ts DESC,
     received_at DESC, id DESC` (FR-BURSTPANEL-002, `BINARY` collation on `id`);
   - `SELECT burst_id, name FROM burst_files WHERE device_id = ?` (names only, never the BLOB), grouped in Rust by
     burst; each burst's `files` is `bursts::FILES` filtered by presence, so the order is fixed and has no repeats
     (FR-BURSTPANEL-001). `bursts::FILES` becomes `pub(crate)`.
   Every query filters by `device_id`, so another device's bursts never appear (FR-BURSTPANEL-004).
3. `200` with `Cache-Control: no-store` and `{"bursts": [...]}`; serde structs `Burst { id, ts, received_at, fix, files }`
   and `FixOut { lat, lon, acc, ts, prov }` (exactly those keys). `ts` of the fix is `bursts.fix_ts`. Empty →
   `{"bursts":[]}` (FR-BURSTPANEL-002, -003). No filter on the activation state of the anti-theft mode.
4. Any `sqlx` error → `identity::database_unavailable()` (`503`, FR-BURSTPANEL-010).
5. The `X-Client-Cert-Fingerprint` header is never read (FR-BURSTPANEL-009).

### File: `burst_panel::file`

1. Path `Result<Path<(String, String, String)>, PathRejection>`; a rejection → `404`.
2. `{file}` must equal one of `bursts::FILES` (exact, case-sensitive; `..`, `front_photo.jpg`, `FRONT_PHOTO` fail) else `404`.
3. `SELECT content FROM burst_files WHERE device_id = ? AND burst_id = ? AND name = ?`, `fetch_optional`. `None` covers
   unknown device, unregistered burst, burst of another device and file not yet received: one `bursts::not_found()`
   response for all (identical status, headers and body, FR-BURSTPANEL-008); `bursts::not_found` becomes `pub(crate)`.
   An unknown device on the file route is therefore the same `404` (FR-BURSTPANEL-009).
4. `200` with `Content-Type` from `FILES` (`image/jpeg`, `audio/mp4`), `Cache-Control: no-store`,
   `X-Content-Type-Options: nosniff`, and the stored bytes unchanged (`Vec<u8>` body; FR-BURSTPANEL-006, -007). The row
   holds the first upload (FR-BURST-010).
5. `sqlx` error → `503`. No partial body: the BLOB is fully read before the response is built. A file is up to 10 MiB held
   in memory for the response; accepted for a single-person panel.

### Page: `panel_assets.rs`

- `const CAPTURES_PAGE = include_bytes!("../static/captures.html")`; `pub async fn captures_page(Path(_device))` →
  `page(CAPTURES_PAGE)` (same headers and CSP as the other pages, FR-BURSTPANEL-012).
- `ASSETS` gets `captures.js` and `captures.css`.
- CSP: the shared `CONTENT_SECURITY_POLICY` gains `media-src 'self'` (`default-src 'none'` would block the `audio`
  element). `img-src 'self'` already allows the photos. The constant stays shared, so the captures page and the map page
  keep identical policies (TC-024); the extra directive only allows same-origin media on the other pages, which have none.
- `static/captures.html`: header with `<a href="/anti-theft-mode/…" id="back">← Modo antirrobo</a>` (set by the script from
  the URL, as `anti_theft.js` does for the map link), `<h1>Capturas · <span id="device">`, `<p id="loading">Cargando
  capturas…</p>`, `<p id="status">` for empty/error/not-found, `<ol id="bursts">`. No inline script or `<style>`.
- `static/captures.js`: reads the device id from `location.pathname`, one `fetch('/anti-theft/' + id + '/bursts',
  {cache: 'no-store'})` at opening, no polling (FR-BURSTPANEL-015). `404` → «El device no existe»; other non-200 or a
  thrown error → «No se pudieron cargar las capturas»; empty → «Sin capturas registradas». Builds the DOM with
  `textContent` only (never `innerHTML`), so an `id` such as `<b>x</b>` shows as text (TC-034). Each entry shows:
  date `dd/mm/aaaa hh:mm:ss` of `ts` in the browser zone (manual padding from `Date` getters, not locale formatting),
  «Ubicación: <lat.toFixed(5)>, <lon.toFixed(5)> (± <Math.round(acc)> m)», and for each of `front_photo`, `back_photo`
  (label «Foto frontal», «Foto trasera») an `<a href=file-url target="_blank" rel="noopener"><img src=file-url></a>` when
  in `files`, else «Foto frontal: no recibida»; for `audio` an `<audio controls preload="none" src=file-url>` or «Audio: no
  recibido». The file URL is `/anti-theft/<enc device>/bursts/<enc burst>/<file>`.
- `static/captures.css`: responsive (`max-width: 100%` on images, no horizontal scroll at 360 px).
- `static/anti_theft.html`: add `<a href="#" id="captures-link">Capturas</a>` in the header; `static/anti_theft.js` sets its
  `href` to `/anti-theft-captures/<enc device>` next to the `map-link` line (FR-BURSTPANEL-012). The existing page tests
  that count elements keep passing: the link is an addition.

### Errors

| Status | Route | Cause |
|---|---|---|
| 200 | list | the device exists (also with no bursts or revoked) |
| 200 | file | the file was received for a burst registered for the device |
| 404 | list | unknown device |
| 404 | file | unknown device, burst not registered for the device, name not one of the three, file not yet received |
| 503 | both | database error |

Text bodies end in `\n` as in the other routes.

### Concurrency and compatibility

Read-only; SQLite WAL readers do not block the device's writers. A burst or file stored after the read appears on the next
request (FR-BURSTPANEL-005; no caching, `no-store`). Existing routes and responses are unchanged apart from the extra CSP
directive and the added link.

### Deletion (FR-BURSTPANEL-011)

Already done by `device_deletion::CHILD_DELETES` (#155: `burst_files`, `bursts`). No code change; TC-021 and TC-036
guard it through the panel routes.

### Documentation (FR-BURSTPANEL-017)

`server/README.md`: new section `## Burst captures in the panel: GET /anti-theft/{device}/bursts, …/{burst}/{file} and
GET /anti-theft-captures/{device}` after the burst intake section: panel listener (8081) only and `404` on the device
listener, fields `id, ts, received_at, fix, files`, order (`ts`, `received_at`, `id` descending), `image/jpeg` and
`audio/mp4`, `no-store` and `nosniff`, codes `200`, `404`, `503` with causes, the header ignored, login and the
redirect to login are the edge's, and the deployment check that an unauthenticated request to the captures page or a file
does not reach the server. Fake values only (FR-BURSTPANEL-018).

## Files to change

- `server/src/burst_panel.rs` (new)
- `server/src/lib.rs` (module, three panel routes)
- `server/src/bursts.rs` (`FILES` and `not_found` to `pub(crate)`)
- `server/src/panel_assets.rs` (page, assets, CSP `media-src`)
- `server/static/captures.html`, `captures.js`, `captures.css` (new)
- `server/static/anti_theft.html`, `anti_theft.js` (link «Capturas»)
- `server/README.md`
- Tests (new, under `server/tests/`, using `common/mod.rs` and `common/bursts.rs` helpers; real device API for fixtures):
  - `burst_panel_list.rs`: TC-001 to TC-010
  - `burst_panel_files.rs`: TC-011 to TC-017
  - `burst_panel_errors.rs`: TC-018 to TC-021
  - `burst_panel_listeners.rs`: TC-022, TC-023
  - `burst_panel_page.rs`: TC-024 and the HTML part of TC-025, the INT part of TC-036
  - `burst_panel_browser.rs`: BR part of TC-025, TC-026 to TC-036 (headless Chrome, as `anti_theft_alert_browser.rs`)
  - `burst_panel_readme.rs`: TC-037, TC-038

Files are named `.rs`, so the factory's test-file regex does not lock them; the tests stage owns them.

## Technical IDs

| TS | Content | Requirements |
|---|---|---|
| TS-BURSTPANEL-001 | `burst_panel::list`: one read transaction, queries filtered by `device_id`, `files` from `bursts::FILES` order, serde structs with exactly the keys | FR-BURSTPANEL-001, -003, -004 |
| TS-BURSTPANEL-002 | `ORDER BY ts DESC, received_at DESC, id DESC`; empty list; no caching | FR-BURSTPANEL-002, -005 |
| TS-BURSTPANEL-003 | `burst_panel::file`: exact name match, `fetch_optional` of the BLOB, single `404`, stored bytes and type | FR-BURSTPANEL-006, -008 |
| TS-BURSTPANEL-004 | `Cache-Control: no-store` on list and file, `nosniff` on file | FR-BURSTPANEL-007 |
| TS-BURSTPANEL-005 | Unknown device `404`, revoked read as enrolled, header never read, database error `503` | FR-BURSTPANEL-009, -010 |
| TS-BURSTPANEL-006 | Deletion by the existing `CHILD_DELETES`, no change | FR-BURSTPANEL-011 |
| TS-BURSTPANEL-007 | `captures_page`, static files, CSP `media-src 'self'`, links both ways | FR-BURSTPANEL-012 |
| TS-BURSTPANEL-008 | `captures.js` rendering of entries, dates, location, images, audio, texts with `textContent` | FR-BURSTPANEL-013, -014 |
| TS-BURSTPANEL-009 | `captures.js` states and single load at opening | FR-BURSTPANEL-015 |
| TS-BURSTPANEL-010 | Routes only in `panel_routes` | FR-BURSTPANEL-016 |
| TS-BURSTPANEL-011 | README section | FR-BURSTPANEL-017 |
| TS-BURSTPANEL-012 | Fake fixtures in tests and docs | FR-BURSTPANEL-018 |

## Test-case mapping

| TC | Test file |
|---|---|
| TC-001 to TC-010 | `server/tests/burst_panel_list.rs` |
| TC-011 to TC-017 | `server/tests/burst_panel_files.rs` |
| TC-018 to TC-021 | `server/tests/burst_panel_errors.rs` |
| TC-022, TC-023 | `server/tests/burst_panel_listeners.rs` |
| TC-024, TC-025 (HTML), TC-036 (INT) | `server/tests/burst_panel_page.rs` |
| TC-025 (BR), TC-026 to TC-036 (BR) | `server/tests/burst_panel_browser.rs` |
| TC-037, TC-038 | `server/tests/burst_panel_readme.rs` |

## Refactoring

Only visibility changes in `bursts.rs` (`FILES`, `not_found` to `pub(crate)`), to share the file names, their types and the
`404` with the device side. Risk: none.

## Manual follow-ups

- Deployment: configure the edge (Cloudflare Access) so that the panel hostname, including `/anti-theft-captures/*` and
  `/anti-theft/*/bursts*`, requires login; verify with an unauthenticated request as the README describes. Outside the
  repository.

# Technical specification: device list in the panel

Functional specification: `functional.md` (this folder). Origin: issue #65. Use cases: `docs/use-cases/device-list/`.
Test cases: the `testcases.md` of the change folder `docs/changes/*-issue-65-*`. Decisions: ADR 0003 (the panel is
behind the edge's interactive login; the server does no login of its own). No new ADR: this change takes no
architectural decision.

## Route

`GET /devices`, panel listener only (`server/src/device_list.rs`):

```sql
SELECT id, name, fingerprint IS NULL AS revoked, last_contact FROM devices
ORDER BY name COLLATE NOCASE, id
```

The handler maps each row to `{id, name, revoked, last_contact}` and answers `200` with `Cache-Control: no-store`. A
pool or decode error gives `503 database unavailable`, as on the other panel routes. The `fingerprint` column is read
only as `IS NULL`; its value never leaves the query.

## Page

- `GET /` serves `server/static/devices.html` through `panel_assets::page`, the same function and headers as the map
  page (CSP `script-src 'self'`, no inline script, `nosniff`, `no-cache`).
- `server/static/devices.js` fetches `/devices` and builds the list with DOM nodes and `textContent` only. Each entry:
  `<li class="device" data-id data-revoked?>` with an `<a class="name" href="/map/{encodeURIComponent(id)}">`, the id,
  a «Revocado» label and the last contact. The `#list-status` element carries `data-state` = `loading`, `list`,
  `empty` or `error`.
- `server/static/devices.css`: its own styles. Both files are embedded in the binary (`include_bytes!`) and served under
  `/static/`.
- `server/static/map.html`: `<a href="/" id="back">← Devices</a>` first in the header.

## Tests

- `server/tests/device_list.rs`: in process, `panel_router` and `device_router` on a temporary database.
- `server/tests/device_list_browser.rs`: the real server and headless Chromium (`tests/browser`), as the map tests.
- `tests/common` keeps the response headers in `Reply` (`header()`), used for `Cache-Control` and the CSP.

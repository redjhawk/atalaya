# Test cases — #267 server part of #156 (captures of anti-theft mode in the panel)

All of #156 lives in the `server` component, so this catalogue keeps the cases TC-001…TC-038 of
`docs/changes/2026-12-31-0900-issue-156-141-mostrar-las-capturas-registradas-en/testcases.md` with their IDs, FR- and UC- IDs
and Given / When / Then, with the clarification and additions below, and adds contract tests TC-039…TC-046.
Test files: `server/tests/burst_panel*.rs`.

Levels: **INT** = integration (routers in process, real temporary SQLite, real handlers); **BR** = end-to-end in
headless Chrome against the panel page; **DOC** = reads `server/README.md` and the repo. No unit level: every behaviour is
observable through HTTP or the page. `P` = panel listener, `D` = device listener. Bursts are registered and files uploaded
through the real device API of #155, so fixtures use the real storage.

Fake values only: devices `dev-example`, `dev-other`; burst ids `burst-0001`…`burst-0006`; fix `40.0, -3.0, acc 12.5, prov
gps`; file bytes `FRONT-FILLER`, `BACK-FILLER`, `AUDIO-FILLER` (filler, not real media). Expected values are literals.

Fixture for `dev-example`: B1 `burst-0001` ts 1700000000000 received 1700000001000, all 3 files; B2 `burst-0002` ts
1700000100000, only `back_photo`; B3 `burst-0003` ts 1700000200000, no files; B4 `burst-0004` ts 1700000100000, received
1700000105000, no files.

## A. Listing (GET /anti-theft/{device}/bursts, P)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-001 | FR-BURSTPANEL-001, UC-BURSTPANEL-001 | INT | Given B1 with fix `{lat:40.0,lon:-3.0,acc:12.5,ts:1700000000000,prov:"gps"}`. When listing. Then `200`, `bursts[0]` has exactly the keys `id,ts,received_at,fix,files`: `"burst-0001"`, `1700000000000`, `1700000001000`, fix with exactly `lat,lon,acc,ts,prov` = `40.0,-3.0,12.5,1700000000000,"gps"`, `files` = `["front_photo","back_photo","audio"]`. | Exact key sets (no extra field, no bytes/paths). |
| TC-002 | FR-BURSTPANEL-001 | INT | Given a burst with files uploaded in order `audio`, then `front_photo`. When listed. Then `files` = `["front_photo","audio"]`. | Fixed order; no repeats after re-upload. |
| TC-003 | FR-BURSTPANEL-002, UC-BURSTPANEL-001 | INT | Given B1..B4 registered in shuffled order. When listed. Then ids in order `burst-0003, burst-0004, burst-0002, burst-0001`. | Tie on `ts` (B2/B4) broken by `received_at` desc. |
| TC-004 | FR-BURSTPANEL-002 | INT | Given two bursts with equal `ts` and `received_at`, ids `burst-0005`, `burst-0006`. When listed. Then `burst-0006` before `burst-0005`. | Final tie-break by `id` desc (binary). |
| TC-005 | FR-BURSTPANEL-002, UC-BURSTPANEL-001 | INT | Given `dev-example` with no bursts. When listed. Then `200`, body exactly `{"bursts":[]}`. | Empty. |
| TC-006 | FR-BURSTPANEL-003 | INT | Given B1, B2, B3, mode inactive, then active. When listed in each state. Then all three appear both times, `files` = 3 entries, `["back_photo"]`, `[]`. | Complete, partial, empty; mode active vs inactive. |
| TC-007 | FR-BURSTPANEL-004, UC-BURSTPANEL-001 | INT | Given `dev-example` has `burst-0001`; `dev-other` has `burst-0001` (different ts) and `burst-0009`. When listing each. Then `dev-example` shows only its own; `dev-other` its two. | Same id on two devices; no leakage. |
| TC-008 | FR-BURSTPANEL-005, UC-BURSTPANEL-001 | INT | Given an empty list. When the device registers `burst-0001`, list again, upload `front_photo`, list again. Then second list has the burst with `files:[]`, third `["front_photo"]`. | No caching. |
| TC-009 | FR-BURSTPANEL-007, FR-BURSTPANEL-002 | INT | When listing (with bursts, empty). Then the `200` responses carry `Cache-Control: no-store` and `Content-Type: application/json`. | Empty and non-empty. |
| TC-010 | FR-BURSTPANEL-002, FR-BURSTPANEL-009 | INT | When listing with a fake fingerprint header, a different one, and none. Then the same `200` body; a repeat returns the same body and the DB rows are unchanged. | Header ignored; read-only. |

## B. File route (GET /anti-theft/{device}/bursts/{burst}/{file}, P)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-011 | FR-BURSTPANEL-006, UC-BURSTPANEL-002 | INT | Given B1 with files. When fetching `front_photo`, `back_photo`, `audio`. Then `200`, bodies exactly `FRONT-FILLER`, `BACK-FILLER`, `AUDIO-FILLER`; `Content-Type` `image/jpeg`, `image/jpeg`, `audio/mp4`. | Non-UTF-8 payload `\x00\xff\xfe` returned byte for byte. |
| TC-012 | FR-BURSTPANEL-006 | INT | Given `front_photo` uploaded `FIRST`, then `SECOND` (answered already received). When fetched. Then body `FIRST`. | First upload wins. |
| TC-013 | FR-BURSTPANEL-007, UC-BURSTPANEL-002 | INT | When fetching a received file. Then `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`. | All three kinds. |
| TC-014 | FR-BURSTPANEL-008, UC-BURSTPANEL-002 | INT | Given B2 (only `back_photo`). When fetching `front_photo` and `audio`. Then `404`; after uploading `front_photo`, the same URL gives `200`. | Not yet received. |
| TC-015 | FR-BURSTPANEL-008 | INT | When fetching `burst-9999`; `burst-0001` of `dev-other` via `dev-example` (not registered there); file names `video`, `FRONT_PHOTO`, `front_photo.jpg`, `..`, `%2e%2e`. Then all `404` with identical status, headers and body. | Indistinguishable 404s; traversal-like names; case. |
| TC-016 | FR-BURSTPANEL-006, FR-BURSTPANEL-004, UC-BURSTPANEL-002 | INT | Given both devices have `burst-0001` with different `front_photo` bytes. When fetching through each. Then each its own bytes. | Same burst id. |
| TC-017 | FR-BURSTPANEL-006, FR-BURSTPANEL-009 | INT | Fetch with valid, wrong, no fingerprint header. Then `200` with the same bytes; no state change. | Header ignored. |

## C. Devices, errors, deletion

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-018 | FR-BURSTPANEL-009, UC-BURSTPANEL-001, UC-BURSTPANEL-002 | INT | When listing and fetching a file for `dev-unknown`. Then `404` on both. | Unknown device. |
| TC-019 | FR-BURSTPANEL-009 | INT | Given `dev-example` revoked with B1 and files. When listing and fetching. Then `200` with the same list and bytes as before revoking. | Revoked ≡ enrolled. |
| TC-020 | FR-BURSTPANEL-010, UC-BURSTPANEL-001, UC-BURSTPANEL-002 | INT | Given the DB made to fail (pool closed). When listing and fetching a file. Then `503` on both. | No partial body. |
| TC-021 | FR-BURSTPANEL-011, UC-BURSTPANEL-005 | INT | Given B1 with files; device deleted (real path), then added again. When listing and fetching `front_photo`. Then `{"bursts":[]}` and `404`. | Other devices untouched. |

## D. Listeners

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-022 | FR-BURSTPANEL-016, UC-BURSTPANEL-003 | INT | Given B1 with files. When on D: `GET /anti-theft/dev-example/bursts`, `.../bursts/burst-0001/front_photo`, `GET /anti-theft-captures/dev-example`, `/static/captures.js`, `/static/captures.css`, each with and without the device fingerprint. Then `404` every time; body contains neither `burst-0001` nor `FRONT-FILLER`. | With/without header. |
| TC-023 | FR-BURSTPANEL-016, UC-BURSTPANEL-003 | INT | When on P the same routes. Then `200` (list JSON, file bytes, HTML, JS, CSS). The device routes of #155 (`POST` bursts) stay `404` on P. | Neither listener gains the other's routes. |

## E. Page

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-024 | FR-BURSTPANEL-012, UC-BURSTPANEL-004 | INT | When `GET /anti-theft-captures/dev-example` on P. Then `200` HTML containing «Capturas», `dev-example`, a link «← Modo antirrobo» to `/anti-theft-mode/dev-example`; `X-Content-Type-Options` and `Referrer-Policy` equal the map page's; the `Content-Security-Policy` equals the map page's plus `media-src 'self'` (per the contract) and still has `img-src 'self'`; no inline `<style>`; it references `/static/captures.js` and `/static/captures.css`. | Same origin limits as the map page. |
| TC-025 | FR-BURSTPANEL-012, UC-BURSTPANEL-004 | INT+BR | `GET /anti-theft-mode/dev-example` HTML has a link «Capturas» with href `/anti-theft-captures/dev-example`. In BR: from the mode page click «Capturas» → captures page; click «← Modo antirrobo» → back. | Both directions. |
| TC-026 | FR-BURSTPANEL-013, UC-BURSTPANEL-004 | BR | Given B1..B4, browser timezone `Europe/Madrid`. When opened. Then 4 entries in order `burst-0003, burst-0004, burst-0002, burst-0001` by visible dates; B1 shows `14/11/2023 23:13:20`; «Ubicación: 40.00000, -3.00000 (± 13 m)». | Re-run with `UTC` → `14/11/2023 22:13:20`; 5 decimals; acc rounding. |
| TC-027 | FR-BURSTPANEL-013, FR-BURSTPANEL-014, UC-BURSTPANEL-004 | BR | Given B1 (all files) and B2 (only back). When opened. Then B1 shows «Foto frontal», «Foto trasera» as loaded images (natural width > 0, tiny valid 1×1 JPEG fixture) and «Audio» with an `audio` control; B2 shows «Foto frontal: no recibida», the back image, «Audio: no recibido»; B3 «no recibida», «no recibida», «no recibido». | Partial/empty bursts; wording gender. |
| TC-028 | FR-BURSTPANEL-014, UC-BURSTPANEL-004 | BR | Given B1. When the front photo is clicked. Then a new tab opens at `/anti-theft/dev-example/bursts/burst-0001/front_photo` with the image (200); the page stays open. `audio` has `controls`, `src` `.../burst-0001/audio`; `play()` then `pause()` toggle `paused`; fixture a tiny valid `audio/mp4`. | `ended` fires at the end. Keyboard: link and controls focusable, Enter activates. |
| TC-029 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | When the list request is held back. Then «Cargando capturas…»; gone once answered. | Loading. |
| TC-030 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | Given no bursts. Then «Sin capturas registradas», no entries. | Empty. |
| TC-031 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | Given the list fails (`503`, then network drop). Then «No se pudieron cargar las capturas», no entries, no «Sin capturas registradas». | 503 and transport failure. |
| TC-032 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | Open `/anti-theft-captures/dev-unknown`. Then «El device no existe», no entries. | Unknown device. |
| TC-033 | FR-BURSTPANEL-015, FR-BURSTPANEL-005, UC-BURSTPANEL-004 | BR | Given B2 with «Foto frontal: no recibida». When the device uploads the front photo: page unchanged; after reload the image shows. | No polling. |
| TC-034 | FR-BURSTPANEL-013, FR-BURSTPANEL-012 | BR | A `burst.id` with text such as `<b>x</b>` (stored via the real route) shows as literal text, not HTML. At 360 px width: no horizontal scroll, images within the viewport. | Escaping; narrow screen. |

## F. Flows

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-035 | FR-BURSTPANEL-002, FR-BURSTPANEL-006, FR-BURSTPANEL-013, FR-BURSTPANEL-014, UC-BURSTPANEL-001, UC-BURSTPANEL-002, UC-BURSTPANEL-004 | BR | The device registers `burst-0001` and uploads only `back_photo` via the D API; the person opens «Modo antirrobo» → «Capturas»; sees the back photo and «no recibida»/«no recibido» for the rest; the device uploads the rest; reload shows all three. | Incomplete burst completed later. |
| TC-036 | FR-BURSTPANEL-011, UC-BURSTPANEL-005 | INT+BR | Bursts exist, device deleted and re-added; the page shows «Sin capturas registradas» and the file URL gives `404`. | Page after re-enrolment. |

## G. Documentation

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-037 | FR-BURSTPANEL-017 | DOC | `server/README.md` has a section naming the three routes with the panel listener (8081), fields `id,ts,received_at,fix,files`, the order, `image/jpeg`, `audio/mp4`, `no-store`, `nosniff`, codes `200`/`404`/`503` with causes, that login/redirect belong to the edge, and a deployment check that an unauthenticated request to the captures page or a file does not reach the server. | Each item asserted separately. |
| TC-038 | FR-BURSTPANEL-018 | DOC | New tests, fixtures and the README section contain only fake data: ids `dev-*`/`burst-*`, example coordinates, filler bytes; no hostnames or long hex fingerprints. | Scan covers `server/tests/burst_panel*` and the README section. |

## H. Contract tests (docs/specifications/burst-panel/contract.md, server as provider)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-039 | FR-BURSTPANEL-001, FR-BURSTPANEL-007 | INT (contract) | Given device `dev-example` with `burst-0002`, ts 1767225600000, received_at 1767225601000, fix `{lat:40.41680,lon:-3.70380,acc:12.5,ts:1767225599000,prov:"gps"}`, files `front_photo` and `audio` uploaded. When listing. Then `200`, `Content-Type` `application/json`, `Cache-Control: no-store`, and the parsed body equals the contract example `{"bursts":[{"id":"burst-0002","ts":1767225600000,"received_at":1767225601000,"fix":{"lat":40.4168,"lon":-3.7038,"acc":12.5,"ts":1767225599000,"prov":"gps"},"files":["front_photo","audio"]}]}`. | Integer fields serialised as integers, not floats. |
| TC-040 | FR-BURSTPANEL-002 | INT (contract) | Given a device with no bursts. When listing. Then the raw body is exactly `{"bursts":[]}` (contract «Empty»). | Revoked device also `200`. |
| TC-041 | FR-BURSTPANEL-008, FR-BURSTPANEL-009 | INT (contract) | When listing for an unknown device and for a malformed path device id. Then `404`, text body equal to the standard device-not-found message used by the other panel routes, ending in `\n`. | Malformed path. |
| TC-042 | FR-BURSTPANEL-010 | INT (contract) | Given the DB failing. When listing and fetching a file. Then `503`, text body equal to the standard database-unavailable message ending in `\n`. | Both routes. |
| TC-043 | FR-BURSTPANEL-006, FR-BURSTPANEL-007 | INT (contract) | For each file `front_photo`, `back_photo`, `audio`: `200`, body unchanged, `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`, `Content-Type` `image/jpeg`, `image/jpeg`, `audio/mp4` (table of the contract). | Exact header values. |
| TC-044 | FR-BURSTPANEL-008 | INT (contract) | The five causes of file `404` (unknown device, burst not registered, burst of another device, file name not one of three, file not yet received). Then all responses have the same status, headers and body, the body is text ending in `\n`. | Case-sensitive names. |
| TC-045 | FR-BURSTPANEL-012, FR-BURSTPANEL-016 | INT (contract) | `GET /anti-theft-captures/{device}` on P for an existing and an unknown device. Then both `200` HTML referencing `/static/captures.js` and `/static/captures.css`; CSP contains `media-src 'self'` and otherwise equals the other panel pages'; `/static/captures.js` and `.css` answer `200` on P. | Page never `404` for unknown device. |
| TC-046 | FR-BURSTPANEL-001, FR-BURSTPANEL-002 | INT (contract) | Contract ordering: bursts with ts equal and received_at equal, ids `burst-0010` and `burst-0009`, plus a lower-case/upper-case pair `burst-b`, `burst-B` same ts and received_at. Then order is by binary id desc: `burst-b` before `burst-B`, `burst-0010` before `burst-0009`. | Binary, not locale, comparison. |

The page (consumer) parses the list and builds file URLs as in the contract; TC-026…TC-028 and TC-031/TC-032 prove that
consumer side against the real provider (`404` → «El device no existe», `503` → error state).

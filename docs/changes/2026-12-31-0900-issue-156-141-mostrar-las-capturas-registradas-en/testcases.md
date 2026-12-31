# Test cases — #156 capturas del modo antirrobo en el panel

Levels: **INT** = integration (routers in process, real temporary SQLite, real handlers); **BR** = end-to-end in
headless Chrome against the panel page; **DOC** = test that reads `server/README.md` and the repo. Unit level is not
needed: every behaviour is observable through HTTP or the page.
`P` = panel listener, `D` = device listener. Bursts are registered and files uploaded through the real device API of
#155 (FR-BURST), so the fixtures exercise the real storage.
All values are obviously fake: devices `dev-example` and `dev-other`, burst ids `burst-0001`…`burst-0004`, fingerprint
`aa:bb:cc:dd:ee:ff` style examples, fix `40.0, -3.0, acc 12.5, prov gps`, file bytes `b"FRONT-FILLER"`,
`b"BACK-FILLER"`, `b"AUDIO-FILLER"` (filler, not real photos or audio). Expected values are literals.

Fixture B1..B4 for `dev-example`: B1 `burst-0001` ts 1700000000000 received 1700000001000, all 3 files; B2 `burst-0002`
ts 1700000100000, only `back_photo`; B3 `burst-0003` ts 1700000200000, no files; B4 `burst-0004` ts 1700000100000
(same ts as B2), received 1700000105000, no files.

## A. Listing (GET /anti-theft/{device}/bursts, P)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-001 | FR-BURSTPANEL-001, UC-BURSTPANEL-001 | INT | Given B1 with fix `{lat:40.0,lon:-3.0,acc:12.5,ts:1700000000000,prov:"gps"}`. When `GET` the list. Then `200`, `bursts[0]` has exactly the keys `id,ts,received_at,fix,files`, values `"burst-0001"`, `1700000000000`, `1700000001000`, fix with exactly `lat,lon,acc,ts,prov` = `40.0,-3.0,12.5,1700000000000,"gps"`, `files` = `["front_photo","back_photo","audio"]`. | Key sets compared exactly (no extra field, no file bytes/paths). |
| TC-002 | FR-BURSTPANEL-001 | INT | Given a burst whose files were uploaded in order `audio`, then `front_photo`. When listed. Then `files` = `["front_photo","audio"]`. | Fixed order independent of upload order; no repeats after re-uploading a file. |
| TC-003 | FR-BURSTPANEL-002, UC-BURSTPANEL-001 | INT | Given B1..B4 registered in shuffled order. When listed. Then `200`, ids in order `burst-0003, burst-0004, burst-0002, burst-0001`. | Tie on `ts` (B2/B4) broken by `received_at` descending. |
| TC-004 | FR-BURSTPANEL-002 | INT | Given two bursts with equal `ts` and equal `received_at`, ids `burst-0005` and `burst-0006`. When listed. Then `burst-0006` comes before `burst-0005`. | Final tie-break by `id` descending. |
| TC-005 | FR-BURSTPANEL-002, UC-BURSTPANEL-001 | INT | Given `dev-example` exists with no bursts. When listed. Then `200` and body exactly `{"bursts":[]}`. | Empty result. |
| TC-006 | FR-BURSTPANEL-003 | INT | Given B1 (3 files), B2 (1 file), B3 (none) and the mode inactive; then the mode activated. When listed in each state. Then all three appear both times, `files` = 3 entries, `["back_photo"]`, `[]`. | Complete, partial and empty bursts; mode active vs inactive. |
| TC-007 | FR-BURSTPANEL-004, UC-BURSTPANEL-001 | INT | Given `dev-example` has `burst-0001` and `dev-other` has `burst-0001` (different ts) and `burst-0009`. When listing each device. Then `dev-example` shows only its `burst-0001` with its own `ts`; `dev-other` shows its two. | Same id on two devices; no leakage. |
| TC-008 | FR-BURSTPANEL-005, UC-BURSTPANEL-001 | INT | Given an empty list. When the device registers `burst-0001` and the list is queried again, then uploads `front_photo` and queries again. Then the second query has the burst with `files:[]` and the third `["front_photo"]`. | Repeated queries see new state; no caching. |
| TC-009 | FR-BURSTPANEL-007, FR-BURSTPANEL-002 | INT | When listing (with bursts, empty, and a `404` for an unknown device). Then the `200` responses carry `Cache-Control: no-store`. | Header on empty and non-empty. |
| TC-010 | FR-BURSTPANEL-002, FR-BURSTPANEL-009 | INT | When listing with an arbitrary `X-Client-Cert-Fingerprint`-style header, with a wrong one, and without. Then the same `200` body each time. Listing changes nothing: a second identical query returns the same body and the DB rows are unchanged. | Header ignored; read-only. |

## B. File route (GET /anti-theft/{device}/bursts/{burst}/{file}, P)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-011 | FR-BURSTPANEL-006, UC-BURSTPANEL-002 | INT | Given B1 with files uploaded. When `GET` `front_photo`, `back_photo`, `audio`. Then `200`, bodies exactly `FRONT-FILLER`, `BACK-FILLER`, `AUDIO-FILLER`; `Content-Type` `image/jpeg`, `image/jpeg`, `audio/mp4`. | Bytes compared exactly, including a non-UTF-8 byte payload (`\x00\xff\xfe`). |
| TC-012 | FR-BURSTPANEL-006 | INT | Given `front_photo` uploaded with `b"FIRST"` and a second upload with `b"SECOND"` was answered as already received (FR-BURST-010). When fetched. Then body `FIRST`. | First upload wins; repeated action. |
| TC-013 | FR-BURSTPANEL-007, UC-BURSTPANEL-002 | INT | When fetching a received file. Then headers `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`. | All three file kinds. |
| TC-014 | FR-BURSTPANEL-008, UC-BURSTPANEL-002 | INT | Given B2 (only `back_photo`). When fetching `front_photo` and `audio` of B2. Then `404`. | File not yet received; after uploading it, the same URL gives `200` (FR-BURSTPANEL-005). |
| TC-015 | FR-BURSTPANEL-008 | INT | When fetching `burst-9999` (unregistered), `burst-0001` of `dev-other` through `dev-example` (registered only for the other device), and a file name `video`, `FRONT_PHOTO`, `front_photo.jpg`, `..`, `%2e%2e`. Then every response is `404` with identical status, headers and body. | Indistinguishable 404s; path traversal-looking names; case sensitivity. |
| TC-016 | FR-BURSTPANEL-006, FR-BURSTPANEL-004, UC-BURSTPANEL-002 | INT | Given `dev-example` and `dev-other` both have `burst-0001` with different `front_photo` bytes. When fetching through each device. Then each returns its own bytes. | Same burst id, different devices. |
| TC-017 | FR-BURSTPANEL-006, FR-BURSTPANEL-009 | INT | Fetch with a valid, a wrong and no fingerprint header. Then `200` with the same bytes each time; no state change. | Header ignored. |

## C. Devices, errors, deletion

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-018 | FR-BURSTPANEL-009, UC-BURSTPANEL-001, UC-BURSTPANEL-002 | INT | When listing and fetching a file for `dev-unknown`. Then `404` on both routes. | Unknown device vs unknown burst both `404`. |
| TC-019 | FR-BURSTPANEL-009 | INT | Given `dev-example` revoked (no fingerprint) with B1 and its files. When listing and fetching. Then `200` with the same list and bytes as before revoking. | Revoked ≡ enrolled. |
| TC-020 | FR-BURSTPANEL-010, UC-BURSTPANEL-001, UC-BURSTPANEL-002 | INT | Given the DB made to fail (pool closed / table unavailable). When listing and fetching a file. Then `503` on both. | Failure on list and file; no partial body. |
| TC-021 | FR-BURSTPANEL-011, UC-BURSTPANEL-005 | INT | Given B1 with files, the device is deleted (real deletion path), then `device add dev-example` again. When listing and fetching `front_photo` of `burst-0001`. Then `{"bursts":[]}` and `404`. | Re-enrolment with same id sees nothing; other device's bursts untouched. |

## D. Listeners

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-022 | FR-BURSTPANEL-016, UC-BURSTPANEL-003 | INT | Given B1 with files. When on D: `GET /anti-theft/dev-example/bursts`, `.../bursts/burst-0001/front_photo`, `GET /anti-theft-captures/dev-example`, and the page's script/style files, each with the device fingerprint and without. Then `404` every time and the body contains none of `burst-0001`, `FRONT-FILLER`. | With/without header; page assets also absent. |
| TC-023 | FR-BURSTPANEL-016, UC-BURSTPANEL-003 | INT | When on P the same three requests. Then `200` (list JSON, file bytes, HTML page). Also the device-side routes of #155 (`POST` bursts) stay `404` on P. | Neither listener gains the other's routes. |

## E. Page (BR unless noted)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-024 | FR-BURSTPANEL-012, UC-BURSTPANEL-004 | INT | When `GET /anti-theft-captures/dev-example` on P. Then `200` HTML containing «Capturas», `dev-example`, a link «← Modo antirrobo» to `/anti-theft-mode/dev-example`; its `Content-Security-Policy`, `X-Content-Type-Options` and `Referrer-Policy` equal those of the map page and it has no inline `<style>`; the CSP still lets same-origin images and audio load. | Same origin limits as the map page. |
| TC-025 | FR-BURSTPANEL-012, UC-BURSTPANEL-004 | INT | When `GET /anti-theft-mode/dev-example`. Then the HTML has a link with text «Capturas» whose href is `/anti-theft-captures/dev-example`. In BR: opening the mode page, clicking «Capturas» lands on the captures page, clicking «← Modo antirrobo» returns. | Navigation both ways. |
| TC-026 | FR-BURSTPANEL-013, UC-BURSTPANEL-004 | BR | Given B1..B4 and browser timezone `Europe/Madrid`. When the page opens. Then there are 4 entries in the order `burst-0003, burst-0004, burst-0002, burst-0001` by visible dates; B1 shows `14/11/2023 23:13:20` (ts 1700000000000); the entry shows «Ubicación: 40.00000, -3.00000 (± 13 m)» (acc 12.5 rounded to a whole metre). | Timezone of the browser (re-run with `UTC` → `14/11/2023 22:13:20`); 5 decimals padded; acc rounding. |
| TC-027 | FR-BURSTPANEL-013, FR-BURSTPANEL-014, UC-BURSTPANEL-004 | BR | Given B1 (all files) and B2 (only back). When the page opens. Then B1 shows «Foto frontal», «Foto trasera» as loaded images (natural size > 0 for a tiny valid 1×1 JPEG fixture) and «Audio» with an `audio` control; B2 shows «Foto frontal: no recibida», the back photo image, «Audio: no recibido». B3 shows «no recibida», «no recibida», «no recibido». | Partial and empty bursts; wording gender (photos «recibida», audio «recibido»). |
| TC-028 | FR-BURSTPANEL-014, UC-BURSTPANEL-004 | BR | Given B1. When the front photo is clicked. Then a new tab opens at `/anti-theft/dev-example/bursts/burst-0001/front_photo` showing the full-size image (status 200); the original page stays open. The `audio` element has `controls`, its `src` is `.../burst-0001/audio`, and `play()` then `pause()` change `paused` accordingly; audio fixture is a tiny valid `audio/mp4` file. | Play, pause, listen to the end (`ended` fires). Keyboard: the link/controls are focusable and activate with Enter. |
| TC-029 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | When the list request is held back by the test. Then the page shows «Cargando capturas…»; once answered it disappears. | Loading state. |
| TC-030 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | Given `dev-example` without bursts. Then «Sin capturas registradas» and no entries. | Empty. |
| TC-031 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | Given the list request fails (`503`, then network drop). Then «No se pudieron cargar las capturas», no entries and no «Sin capturas registradas». | Both a 503 and a transport failure; error text clears nothing wrongly. |
| TC-032 | FR-BURSTPANEL-015, UC-BURSTPANEL-004 | BR | Open `/anti-theft-captures/dev-unknown`. Then «El device no existe» and no entries. | Unknown device. |
| TC-033 | FR-BURSTPANEL-015, FR-BURSTPANEL-005, UC-BURSTPANEL-004 | BR | Given B2 shown with «Foto frontal: no recibida». When the device uploads the front photo and the page is reloaded. Then the front photo shows as an image. Before reloading, the page was not changed. | Loads once at opening; no polling. |
| TC-034 | FR-BURSTPANEL-013, FR-BURSTPANEL-012 | BR | Device id with markup characters is not possible by enrolment rules; instead a fix/id with text such as `<b>x</b>` in `burst.id` (stored via the real route) is displayed as literal text, not HTML. Page at a 360 px wide viewport: no horizontal scroll, images within the viewport. | Escaping; narrow screen. |

## F. Flows

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-035 | FR-BURSTPANEL-002, FR-BURSTPANEL-006, FR-BURSTPANEL-013, FR-BURSTPANEL-014, UC-BURSTPANEL-001, UC-BURSTPANEL-002, UC-BURSTPANEL-004 | BR | Full flow, starting from the device: the device registers `burst-0001` and uploads only `back_photo` through the D API; the panel person opens «Modo antirrobo» → «Capturas»; sees the burst with back photo and «no recibida»/«no recibido» for the rest; the device uploads the rest; reload shows all three. | Incomplete burst completed later. |
| TC-036 | FR-BURSTPANEL-011, UC-BURSTPANEL-005 | INT | Flow: bursts exist, the device is deleted and re-added; page shows «Sin capturas registradas» (BR) and the file URL gives `404`. | Page after re-enrolment. |

## G. Documentation and examples

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-037 | FR-BURSTPANEL-017 | DOC | `server/README.md` has a section naming `GET /anti-theft/{device}/bursts`, `GET /anti-theft/{device}/bursts/{burst}/{file}`, `GET /anti-theft-captures/{device}` with the panel listener (8081), the fields `id,ts,received_at,fix,files`, the order, `image/jpeg` and `audio/mp4`, `no-store` and `nosniff`, the codes `200`, `404`, `503` each with its cause, that login and the redirect to login without session belong to the edge, and a deployment check that an unauthenticated request to the captures page or a file does not reach the server. | Each item asserted separately. |
| TC-038 | FR-BURSTPANEL-018 | DOC | The new tests, fixtures and README section contain no real-looking data: ids match `dev-*`/`burst-*`, coordinates are the example ones, file bytes are the filler strings; no hostnames or real fingerprints (scan for long hex fingerprints and non-example hostnames). | Scan covers `server/tests/burst_panel*` and the README section. |

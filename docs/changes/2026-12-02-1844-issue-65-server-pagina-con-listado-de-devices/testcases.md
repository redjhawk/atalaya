# Test cases: device list in the panel (#65)

Specification: `docs/specifications/device-list/functional.md`. Use cases: `UC-DEVLIST-001` (pick a device from the
list), `UC-DEVLIST-002` (back to the list from the map).

Fixtures: integration cases use `dev-a` («beta», one accepted batch), `dev-b` («alfa») and `dev-c` («Alfa», revoked);
only name order ignoring case, then id, lists them `dev-b`, `dev-c`, `dev-a`. Browser cases use `dev-a` («Alfa»),
`dev-b` and `dev-c` (revoked) with the names given per case. Devices are enrolled and revoked through the CLI; fingerprints `FP_A`, `FP_B`, `FP_C` (64 × `a`, `b`, `c`). Integration cases run the routers
in process; browser cases run the real server and headless Chromium.

| TC | FR | Level | Given / When / Then | Test |
| --- | --- | --- | --- | --- |
| TC-111 | FR-DEVLIST-001, 002, 003 | Integration | Given the three devices, when `GET /devices`, then `200` with exactly `dev-b`, `dev-c` (`revoked: true`), `dev-a` (its `last_contact`), in that order, with exactly four keys each. | `device_list.rs::the_list_has_every_device_by_name_with_revoked_ones_marked` |
| TC-112 | FR-DEVLIST-004 | Integration | Given the three devices, when `GET /devices`, then the body contains no fingerprint and no `fingerprint` key. | `device_list.rs::the_list_never_shows_a_fingerprint` |
| TC-113 | FR-DEVLIST-005 | Integration | Given no device, when `GET /devices`, then `200 {"devices": []}`. | `device_list.rs::with_no_device_the_list_is_empty` |
| TC-114 | FR-DEVLIST-006 | Integration | When `GET /devices`, then `Cache-Control: no-store`. | `device_list.rs::the_list_is_not_cached` |
| TC-115 | FR-DEVLIST-007 | Integration | When `GET /`, then `200` HTML with the same CSP as the map page (`script-src 'self'`), loading `/static/devices.js` and `/static/devices.css`, both served. | `device_list.rs::the_panel_root_is_the_list_page_with_its_own_files` |
| TC-116 | FR-DEVLIST-009 | Integration | When `GET /map/dev-a`, then the page has `<a href="/" id="back">`. | `device_list.rs::the_map_page_links_back_to_the_list` |
| TC-117 | FR-DEVLIST-010 | Integration | When `/`, `/devices` and the page's files are asked on the device API, then each is `404`. | `device_list.rs::neither_the_list_nor_its_page_exist_on_the_device_api` |
| TC-118 | FR-DEVLIST-002, 003, 007, 008 | Browser | Given `dev-b` named `Beta <b>no es HTML</b>` and `dev-c` revoked, when `/` is open, then entries Alfa, Beta…, Gamma in order, each linking to `/map/{id}` with its id; only Gamma marked «Revocado»; the name is text (no `<b>` element). | `device_list_browser.rs::the_list_shows_each_device_and_marks_the_revoked_one` |
| TC-119 | FR-DEVLIST-005 | Browser | Given no device, when `/` is open, then «No hay devices dados de alta.». | `device_list_browser.rs::with_no_device_the_page_says_so` |
| TC-120 | FR-DEVLIST-008, 009 | Browser | Given `dev-a`, when its entry is clicked, then `/map/dev-a` opens; when «← Devices» is clicked, then `/` opens. | `device_list_browser.rs::an_entry_opens_the_map_and_the_map_links_back_to_the_list` |

| TC-121 | FR-DEVLIST-006 | Integration | Given the three devices and the database closed, when `GET /devices`, then `503` «database unavailable». | `device_list.rs::a_database_failure_is_503` |
| TC-122 | FR-DEVLIST-011 | Browser | Given `dev-a` and `/devices` answered `503` by the browser, when `/` is open, then «No se han podido cargar los devices.» and no entry. | `device_list_browser.rs::when_the_list_cannot_load_the_page_says_so` |
| TC-123 | FR-DEVLIST-007 | Browser | Given `dev-a` with last contact `NOW_MS` + 9 h 5 min and `dev-b` with none, in Europe/Madrid, when `/` is open, then «Último contacto: 18/11/2026 21:05» and «Sin contacto todavía». | `device_list_browser.rs::each_entry_shows_its_last_contact_in_local_time` |

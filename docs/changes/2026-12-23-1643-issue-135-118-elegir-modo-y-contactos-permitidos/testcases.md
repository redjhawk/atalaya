# Test cases: política de llamadas en el panel (issue #135)

Integration cases are in `server/tests/`: they run the device and panel routers in process against a temporary
SQLite database (real handlers, real database). Browser cases drive `GET /call-policy/{device}` in headless Chrome
against the panel router served on a local port, with a real temporary database; the "server fails" cases make the
`PUT` or the reads fail at the HTTP boundary (a proxy or a closed server), never by mocking page code. Device ids,
fingerprints, names and numbers are obvious fakes (`+155555501xx`). Times: the tests read the server clock before and
after the action and assert `at`/`synced_at` fall between the two readings (a literal window, not a recomputation).
"Device acks" means `POST /commands/{device}/{id}/ack` or the commands WebSocket, as the case says. "Browser time"
cases fix the browser timezone (UTC) and give a literal expected text.

## Policy query on the panel (`GET /policies/{device}/call`)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-CALLPANEL-001, UC-CALLPANEL-001, FR-CALLPOLICY-016 | integration | Given an enrolled device with no policy. When the panel gets `/policies/{device}/call`. Then `200` with exactly `{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}`. | Same body with and without fingerprint header (UC A1); GET creates no row and no command. |
| TC-002 | FR-CALLPANEL-001, FR-CALLPANEL-002, UC-CALLPANEL-001 | integration | Given a device. When the panel `PUT`s `EXPLICIT_LIST`, numbers `["+15555550102","+15555550101"]`, region `PT`, then gets the policy. Then `200` with exactly that object, numbers in that order. | Repeated GETs identical; order not sorted. |
| TC-003 | FR-CALLPANEL-001, UC-CALLPANEL-001 | integration | Given a revoked device with a stored policy. When the panel gets it. Then `200` with the stored policy. | Revoked behaves as enrolled. |
| TC-004 | FR-CALLPANEL-014, UC-CALLPANEL-001 | integration | Given devices A (`EXPLICIT_LIST`, `+15555550101`) and B (`ALL_CONTACTS`, region `FR`). When the panel gets each. Then A's body is A's policy and B's is B's; neither contains the other's numbers. | |
| TC-005 | FR-CALLPANEL-015, FR-CALLPANEL-016, UC-CALLPANEL-001 | integration | Panel `GET /policies/nope/call` gives `404`; with the database closed for an existing device it gives `503`. | |
| TC-006 | FR-CALLPOLICY-016, FR-CALLPANEL-040, UC-CALLPANEL-001 | integration | On the device API, `PUT /policies/{device}/call` with a valid body, with and without the device fingerprint, gives `404` or `405`, and a panel GET afterwards still returns the previous policy. `GET` on the device API keeps working for the owning device (`200`). | No command created by the rejected PUT. |

## Application state (`GET /policies/{device}/call-state`)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-007 | FR-CALLPANEL-003, FR-CALLPANEL-004, UC-CALLPANEL-002 | integration | Given an enrolled device with no `UPDATE_CALL_POLICY`. When the panel gets call-state. Then `200` with exactly `{"state":"NONE","last_ack":null}`. | Exactly two fields; same with or without fingerprint header; revoked device also `200`. |
| TC-008 | FR-CALLPANEL-005, UC-CALLPANEL-002 | integration | Given a policy change that creates a command. When the panel gets call-state. Then `{"state":"PENDING","last_ack":null}`. When the device fetches its commands (command now `sent`) and the panel gets call-state again. Then still `PENDING`. | `pending` and `sent` both give `PENDING`. |
| TC-009 | FR-CALLPANEL-006, FR-CALLPANEL-003, UC-CALLPANEL-002 | integration | Given a `sent` command. When the device acks `ok` by HTTP. Then call-state is `APPLIED` and `last_ack` is `{"status":"ok","at":T}` with exactly those two fields and T within the clock window. | |
| TC-010 | FR-CALLPANEL-006, UC-CALLPANEL-002 | integration | Same with the ack `error` sent through the commands WebSocket. Then `state` `ERROR` and `last_ack` `{"status":"error","at":T}`. | Ack by WebSocket also records the time. |
| TC-011 | FR-CALLPANEL-007, UC-CALLPANEL-002 | integration | Given `APPLIED` with `last_ack` ok at T1. When the panel saves a different policy. Then `state` `PENDING` and `last_ack` still `{"status":"ok","at":T1}`. | |
| TC-012 | FR-CALLPANEL-007, FR-CALLPOLICY-010, UC-CALLPANEL-002 | integration | Given `APPLIED`. When the panel saves a policy equal to the stored one (no command created). Then call-state is unchanged: `APPLIED`, same `at`. Also a change that creates no command (FR-CALLPOLICY-011) leaves both fields as they were. | Also on a device in `NONE`: stays `NONE`. |
| TC-013 | FR-CALLPANEL-008, UC-CALLPANEL-002 | integration | Given two commands, the older still `sent` and the newer `sent`. When the device acks the older `error`. Then `state` is still `PENDING` and `last_ack` is `{"status":"error","at":T}`. | Ack of a non-latest command moves `last_ack` only. |
| TC-014 | FR-CALLPANEL-009, UC-CALLPANEL-002 | integration | Given an acked command with `last_ack` at T1. When the device repeats the same ack (same and a different result). Then `last_ack` keeps `at` = T1 and `state` is unchanged. | Repeat by HTTP and by WebSocket. |
| TC-015 | FR-CALLPANEL-009, UC-CALLPANEL-002 | integration | Given a `sent` command. When acks are rejected: no fingerprint (`401`), another device's fingerprint, non-existent command (`404`), invalid body (`400`), a command already `error` acked as `ok` (`409`), and the FR-WS-015 WebSocket cases. Then after each, call-state is unchanged (`PENDING`, `last_ack` null). | One request per rejection kind. |
| TC-016 | FR-CALLPANEL-009, UC-CALLPANEL-002 | integration | Given a device with `NONE` state. When the device acks commands of types `REQUEST_LOCATION`, `LOCK`, `UNLOCK`, `RELOAD_LOCK_SCHEDULES`. Then call-state stays `{"state":"NONE","last_ack":null}`. | Each type separately; also with an `UPDATE_CALL_POLICY` pending, its `state` and `last_ack` stay. |
| TC-017 | FR-CALLPANEL-010, UC-CALLPANEL-002 | integration | Given a database with an `UPDATE_CALL_POLICY` already `ok` (and another `error`) inserted without ack time (as before this change). When the panel gets call-state. Then `state` is `APPLIED` (resp. `ERROR` when the latest is the `error` one) and `last_ack` is `null`. | Latest chosen by `created_at`, then `id` on tie (two commands with same `created_at`, higher id wins). |
| TC-018 | FR-CALLPANEL-017, UC-CALLPANEL-002 | integration | Given a device whose last contact was seeded in the database as the literal `1600000000000`. When the panel saves a policy, then the ack is applied through the commands WebSocket (which does not touch contact time in its own right). Then the last contact read through the device listing is still `1600000000000`. | Recording the ack time does not move last contact. Where the ack route legitimately refreshes last contact (device API call), the case uses only paths that do not. |
| TC-019 | FR-CALLPANEL-014, UC-CALLPANEL-002 | integration | Given devices A (acked ok) and B (pending). When the panel gets each state. Then A is `APPLIED` with its ack and B is `PENDING` with `last_ack` null. | |
| TC-020 | FR-CALLPANEL-015, FR-CALLPANEL-016, UC-CALLPANEL-002 | integration | Non-existent device gives `404`; with the database closed gives `503`. | |

## Contact photo (`GET /contacts/{device}`)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-021 | FR-CALLPANEL-011, FR-CALLPANEL-012, UC-CALLPANEL-003 | integration | Given an enrolled device that never synced. When the panel gets `/contacts/{device}`. Then `200` with exactly `{"synced_at":null,"contacts":[]}`. | Same with and without fingerprint; revoked device also `200`. |
| TC-022 | FR-CALLPANEL-011, FR-CALLPANEL-013, UC-CALLPANEL-003 | integration | Given the device posts Ana `+15555550101` and Luis `+15555550102`. When the panel gets the photo. Then `contacts` is exactly `[{"name":"Ana Ejemplo","number":"+15555550101"},{"name":"Luis Ejemplo","number":"+15555550102"}]` in that order and `synced_at` is within the clock window. | Each contact has exactly `name` and `number`; duplicated names/numbers returned as sent, repeated included. |
| TC-023 | FR-CALLPANEL-013, UC-CALLPANEL-003 | integration | Given a photo synced at T1. When the device posts one different contact later. Then `synced_at` is greater than T1 and `contacts` has only the new one. | Replacement. |
| TC-024 | FR-CALLPANEL-013, FR-CALLPANEL-012, UC-CALLPANEL-003 | integration | Given a device that never synced. When it posts `{"contacts":[]}`. Then the panel sees `synced_at` non-null and `contacts` `[]`. Given a photo with two contacts, posting `[]` leaves `synced_at` updated and `contacts` empty. | Empty photo is distinct from never synced. |
| TC-025 | FR-CALLPANEL-013, UC-CALLPANEL-003 | integration | Given a photo synced at T1. When the device posts rejected bodies (invalid number, invalid name, 5001 contacts, not JSON, no fingerprint). Then the panel still sees the same `contacts` and `synced_at` = T1. | One request per rejection kind. |
| TC-026 | FR-CALLPANEL-014, UC-CALLPANEL-003 | integration | Given devices A and B with different photos. When the panel gets each. Then each returns only its own contacts. | |
| TC-027 | FR-CALLPANEL-015, FR-CALLPANEL-016, UC-CALLPANEL-003 | integration | Non-existent device gives `404`; database closed gives `503`. | |
| TC-028 | FR-CALLPANEL-017, UC-CALLPANEL-003 | integration | Given a device whose last contact was seeded as the literal `1600000000000`. When the panel reads photo, state and policy any number of times. Then the last contact is still `1600000000000`. A sync rejected by validation also leaves it unchanged. | Panel reads and rejected syncs never move last contact; `synced_at` is a separate value. |

## Listeners and read-only agenda

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-029 | FR-CALLPANEL-040, UC-CALLPANEL-002, UC-CALLPANEL-003, UC-CALLPANEL-004 | integration | On the device API router, `GET /call-policy/{device}`, `GET /policies/{device}/call-state` and `GET /contacts/{device}`, with and without a valid fingerprint, for an existing device. Then all give `404` and the body contains no policy, state or contact. | Six requests (three routes × with/without header). |
| TC-030 | FR-CALLPANEL-041, UC-CALLPANEL-003 | integration | On the panel router, `POST /contacts/{device}/sync` with a valid body, with and without header, gives `404` and the photo is unchanged. `POST`, `PUT`, `PATCH`, `DELETE` on `/contacts/{device}` give `404` or `405` and change nothing. | Photo and `synced_at` read back unchanged. |
| TC-031 | FR-CALLPANEL-041, FR-CALLPANEL-031, UC-CALLPANEL-005 | integration | Saving a policy through the panel (`PUT /policies/{device}/call`) after a sync. Then the photo and `synced_at` read through `GET /contacts/{device}` are byte-identical to before. | Also after a `ALL_CONTACTS` change. |

## Deletion

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-032 | FR-CALLPANEL-042, UC-CALLPANEL-007 | integration | Given a device with a synced photo and an acked `UPDATE_CALL_POLICY`. When the device is deleted and added again with the same id. Then the panel gets `{"synced_at":null,"contacts":[]}` and `{"state":"NONE","last_ack":null}`. | Another device's `synced_at` and `last_ack` are intact. |
| TC-033 | FR-CALLPANEL-042, UC-CALLPANEL-007 | integration | When a deletion is refused (the existing refusal case of `device remove`). Then the device's `synced_at` and `last_ack` are unchanged. | |

## Page: navigation and loading (browser)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-034 | FR-CALLPANEL-018, UC-CALLPANEL-004 | e2e (browser) | Given the map page of the test device. When the user clicks «Política de llamadas». Then the URL is `/call-policy/{device}` and the page title/heading is the call policy page; clicking its link back returns to the map of that device. | Link target carries the right device when two devices exist. |
| TC-035 | FR-CALLPANEL-018, UC-CALLPANEL-004 | integration | `GET /call-policy/{device}` on the panel router for an existing device. Then `200`, `text/html`, and the body contains the literals «Política de llamadas», the link to `/map/{device}` (or the map route in use) and the form labels. For the map page, the body contains a link to `/call-policy/{device}`. | Page is served for a non-existent device too (the page reports it, FR-CALLPANEL-020). |
| TC-036 | FR-CALLPANEL-019, UC-CALLPANEL-004 | e2e (browser) | Given the reads are held back by a gate in front of the server. When the page opens. Then it shows a loading text and no form (`Guardar` absent). When the gate opens, the form appears. | Form never visible during loading. |
| TC-037 | FR-CALLPANEL-020, UC-CALLPANEL-004 | e2e (browser) | When opening `/call-policy/nope`. Then the page says the device does not exist, with no form, no state, no «Guardar». | |
| TC-038 | FR-CALLPANEL-021, UC-CALLPANEL-004 | e2e (browser) | Given the server answers `503` to one of the three reads (run once per read: policy, photo, state), and once the network connection is refused. Then the page shows an error message saying the load failed and no form is shown, so there is no «Guardar». | One run per failing read; network failure variant. |

## Page: display of saved data (browser)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-039 | FR-CALLPANEL-022, FR-CALLPANEL-023, UC-CALLPANEL-004 | e2e (browser) | Given saved policy `EXPLICIT_LIST`, region `PT`. When the page loads. Then three radio options with the texts «Sin restricción (`OFF`)», «Solo contactos de la agenda (`ALL_CONTACTS`)», «Solo números permitidos (`EXPLICIT_LIST`)» exist, only the third is selected, and the field «Región por defecto» holds `PT`. | Repeat with the default policy: `OFF` selected, region `ES`. Selecting one radio deselects the others. |
| TC-040 | FR-CALLPANEL-024, UC-CALLPANEL-004 | e2e (browser) | Given photo Ana `+15555550101`, Luis `+15555550102`, a second contact Otra `+15555550101` and saved numbers `["+15555550101"]`. When the page loads. Then three rows in that order with name, number and a checkbox; Ana's and Otra's are checked, Luis's is not. | Duplicate number shows two rows; nothing checked with the default policy. |
| TC-041 | FR-CALLPANEL-026, UC-CALLPANEL-004 | e2e (browser) | Given saved numbers `["+15555550101","+15555550199"]` and a photo without `+15555550199`. Then «Otros números permitidos» lists exactly `+15555550199` with a remove button; `+15555550101` is not listed there. | Section shows no entries when every allowed number is in the photo. |
| TC-042 | FR-CALLPANEL-030, UC-CALLPANEL-004 | e2e (browser) | Given a device with `synced_at` null. Then the page says the device has not synced its agenda and the rest of the form is present. Given `synced_at` set and `contacts` empty, it says the synced agenda is empty, with the form present. | The two messages differ. |
| TC-043 | FR-CALLPANEL-037, UC-CALLPANEL-004 | e2e (browser) | For devices whose state is `NONE`, `PENDING`, `APPLIED`, `ERROR`. Then the page shows «Sin cambios enviados», «Pendiente», «Aplicada», «Error al aplicar» respectively. | One device per state, set up through the real routes. |
| TC-044 | FR-CALLPANEL-038, UC-CALLPANEL-004 | e2e (browser) | With the browser in UTC and a photo of 2 contacts synced at `1700000000000`. Then the page shows `14/11/2023 22:13` and «2 contactos». With `synced_at` null it shows «Nunca». | Needs the server clock fixed or the value seeded in the database; with 0 contacts and a value shows «0 contactos». |
| TC-045 | FR-CALLPANEL-039, UC-CALLPANEL-004 | e2e (browser) | With the browser in UTC and `last_ack` `{"status":"ok","at":1700000000000}`. Then «Correcto» with `14/11/2023 22:13`. With `error` shows «Error» with its date; with `null` shows «Ninguno». | Three runs. |
| TC-046 | FR-CALLPANEL-038, FR-CALLPANEL-039, FR-CALLPANEL-037, UC-CALLPANEL-004 | e2e (browser) | Reload after the device acks: the page opened with `PENDING` and «Ninguno» is not updated on its own; after reloading it shows «Aplicada» and «Correcto». | No auto-refresh (spec exclusion): wait, assert text unchanged, then reload. |

## Page: choosing contacts and numbers (browser)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-047 | FR-CALLPANEL-025, UC-CALLPANEL-005 | e2e (browser) | Given the photo of TC-040 (Ana and Otra share a number) and nothing allowed. When the user checks Ana. Then Otra's checkbox is also checked. When the user unchecks Otra. Then Ana's is unchecked too. | Number-based, not row-based. |
| TC-048 | FR-CALLPANEL-027, UC-CALLPANEL-005 | e2e (browser) | When the user types `+15555550199` (not in the photo) and presses «Añadir». Then it appears in «Otros números permitidos». When typing `+15555550102` (in the photo), Luis's checkbox becomes checked and nothing is listed under «Otros». | The input is emptied after a successful add (or at least the number is not added twice, see TC-049). |
| TC-049 | FR-CALLPANEL-027, UC-CALLPANEL-005 | e2e (browser) | When adding a number already allowed (by checkbox or in «Otros»). Then it is not duplicated: the «Otros» list holds it once, and the saved body (TC-056) has it once. | Added twice in a row. |
| TC-050 | FR-CALLPANEL-027, UC-CALLPANEL-005 | e2e (browser) | When adding `600 000 000`, `+0123`, `""`, `+1`, `+1555555501011111` (16 digits), `15555550101`. Then none is added and a message says it is not an E.164 number. | One run per input; a later valid add clears or replaces the message. |
| TC-051 | FR-CALLPANEL-027, UC-CALLPANEL-005 | e2e (browser) | Boundaries: `+12` and `+` followed by 15 digits are accepted. | Matches the E.164 rule of `contact-sync`. |
| TC-052 | FR-CALLPANEL-028, UC-CALLPANEL-005 | e2e (browser) | Given a saved policy with exactly 1000 allowed numbers (set through the real `PUT`). When the user adds a valid new number. Then it is not added and a message says the maximum was reached. With 999 allowed, adding one valid number works and the 1001st is refused. | Boundary 999/1000. |
| TC-053 | FR-CALLPANEL-026, UC-CALLPANEL-005 | e2e (browser) | When the user presses the remove button of an entry in «Otros números permitidos». Then it disappears from the list; if the number is also a photo number it cannot be there, so only non-photo numbers are listed. | Removing the last one leaves an empty section. |
| TC-054 | FR-CALLPANEL-029, UC-CALLPANEL-005 | e2e (browser) | With mode `OFF` and with `ALL_CONTACTS`, checkboxes, «Otros», the field and «Añadir» are present and usable, and a note says the allowed numbers only count in «Solo números permitidos». With `EXPLICIT_LIST` selected the note is absent. Switching radio buttons toggles the note without losing the checks. | |
| TC-055 | FR-CALLPANEL-031, UC-CALLPANEL-005 | e2e (browser) | Scan the page's controls and form. Then there is no input or button to add, remove or edit contacts, names or numbers of the photo (only checkboxes of numbers, the «Añadir» of allowed numbers and the remove buttons of «Otros»). After checking, adding, removing and saving, `GET /contacts/{device}` returns the same body as before. | Page makes no non-GET request except `PUT /policies/{device}/call` (recorded by the gate in front of the server). |

## Page: saving (browser)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-056 | FR-CALLPANEL-032, FR-CALLPANEL-034, UC-CALLPANEL-006 | e2e (browser) | Given the photo of two contacts and no policy. When the user checks Ana, adds `+15555550199`, selects `EXPLICIT_LIST` and presses «Guardar». Then the page says it saved, the request body is exactly `{"mode":"EXPLICIT_LIST","allowed_numbers":["+15555550101","+15555550199"],"default_region":"ES"}`, and `GET /policies/{device}/call` returns that policy. | Numbers without duplicates (a number checked on two rows once); order as listed. |
| TC-057 | FR-CALLPANEL-032, UC-CALLPANEL-006 | e2e (browser) | When the user changes the mode, checks and region but does not press «Guardar». Then the gate records no `PUT` and `GET /policies/{device}/call` is unchanged. | Changes stay unsent until save. |
| TC-058 | FR-CALLPANEL-034, FR-CALLPANEL-037, UC-CALLPANEL-006 | e2e (browser) | After the save of TC-056. Then the status reads «Pendiente», the form shows the saved policy, and `last ack` still shows «Ninguno». After a device ack `ok` and a reload: «Aplicada» and «Correcto» with the time. | The page re-read the state after saving (a `GET call-state` follows the `PUT`). |
| TC-059 | FR-CALLPANEL-034, FR-CALLPANEL-007, UC-CALLPANEL-006 | e2e (browser) | Given `APPLIED` with ack `ok`. When the user changes to `ALL_CONTACTS` and saves. Then «Pendiente» and last ack «Correcto» with the same time as before. | |
| TC-060 | FR-CALLPANEL-034, UC-CALLPANEL-006 | e2e (browser) | When saving a policy equal to the stored one. Then the page says it saved and state/last ack are as before (no new command). | Repeated save. |
| TC-061 | FR-CALLPANEL-033, UC-CALLPANEL-006 | e2e (browser) | When the region is `es`, `ESP`, `E1`, `""` or a lowercase/space variant and the user presses «Guardar». Then no `PUT` is sent and a message says the region is not valid; `GET /policies/{device}/call` is unchanged. `ES`, `PT` are accepted. | One run per value; field keeps its text. |
| TC-062 | FR-CALLPANEL-035, UC-CALLPANEL-006 | e2e (browser) | When the `PUT` is answered `400`, `503` and when the connection fails. Then the page shows an error saying it was not saved, and the form keeps the selected mode, checks, «Otros» entries and region. | Selection survives; page does not say "guardada". |
| TC-063 | FR-CALLPANEL-036, UC-CALLPANEL-006 | e2e (browser) | Given the `PUT` is held by the gate. When the user presses «Guardar». Then the button is disabled and a second click sends no second request; when the gate releases it, the button is enabled again. | Also enabled again after an error. |

## Documentation

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-064 | FR-CALLPANEL-043, UC-CALLPANEL-004 | integration | Read `server/README.md`. Then it contains the literals `GET /call-policy/{device}`, `GET /policies/{device}/call-state`, `GET /contacts/{device}`, `GET /policies/{device}/call`, their listener (panel; the last also device API), the fields `state`, `last_ack`, `synced_at`, `contacts`, the words `null`, the four values `NONE`, `PENDING`, `APPLIED`, `ERROR`, the codes `200`, `404`, `503` with causes, and only fake example values (no value other than `+155555501xx` style numbers). | Documentation check by literal strings. |

## Flows (end to end)

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-065 | FR-CALLPANEL-018, FR-CALLPANEL-022, FR-CALLPANEL-024, FR-CALLPANEL-027, FR-CALLPANEL-034, FR-CALLPANEL-037, FR-CALLPANEL-038, FR-CALLPANEL-039, UC-CALLPANEL-004, UC-CALLPANEL-005, UC-CALLPANEL-006 | e2e (browser) | Success flow: the device synced Ana and Luis. From the map the user clicks «Política de llamadas»; sees «Sin restricción (`OFF`)», region `ES`, both unchecked, «Sin cambios enviados», «2 contactos», «Ninguno». Chooses «Solo números permitidos», checks Ana, adds `+15555550199`, saves: sees «guardó» and «Pendiente». The device fetches commands and acks `ok`; after reload the page shows «Aplicada» and «Correcto». | Complete flow across panel and device API. |
| TC-066 | FR-CALLPANEL-001, FR-CALLPANEL-003, FR-CALLPANEL-004, FR-CALLPANEL-005, FR-CALLPANEL-006, FR-CALLPANEL-007, FR-CALLPANEL-011, FR-CALLPANEL-013, FR-CALLPANEL-002, FR-CALLPANEL-031, UC-CALLPANEL-001, UC-CALLPANEL-002, UC-CALLPANEL-003 | integration | Feature path over HTTP: defaults (`OFF`, `ES`, `NONE`, null, empty photo); the device syncs 2 contacts (`{"contacts":2}`); the panel saves `EXPLICIT_LIST` with `+15555550101`, `+15555550199`; policy returned in order; `PENDING`; device fetches commands (`UPDATE_CALL_POLICY`, `sent`); `PENDING`; ack `ok`; `APPLIED` with `ok` and time; photo and `synced_at` identical; save `ALL_CONTACTS`; `PENDING` with the old ack and time. | Whole path in one test. |
| TC-067 | FR-CALLPANEL-030, FR-CALLPANEL-038, FR-CALLPANEL-027, UC-CALLPANEL-005 | e2e (browser) | With a device whose agenda was never synced, open the page and add `+15555550199` and save. Then it saves and the page shows «Nunca» for the last sync. | Agenda-without-sync flow: free numbers are allowed. |

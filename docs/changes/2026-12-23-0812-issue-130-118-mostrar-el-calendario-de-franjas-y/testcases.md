# Test cases: página «Bloqueo» del panel (issue #130)

Levels: **I** = integration (real routers in process, temporary SQLite, real HTTP); **B** = browser (headless Chrome driving the panel page, device side through the device API or the command connection). All values are fake examples (device id `dev-test`, example fingerprint, schedule «22:00–07:00»).

Browser tests that depend on the 10 s refresh use the page's real timer where the wait is short enough or a controllable visibility/timer hook of the same kind the live-map browser tests use. Expected texts are literals from the specification.

## Server: last lock command and ack time (I)

| TC | Covers | Given / When / Then | Corner cases |
|----|--------|---------------------|--------------|
| TC-001 | FR-LOCKPANEL-028, FR-LOCKPANEL-030 UC-LOCKPANEL-007 | Given an enrolled device with no commands. When `GET /policies/dev-test/lock-state`. Then the body has `state` `NORMAL`, `origin` null, `since` null, `desired` `NORMAL`, `last_command` `null`. | Fresh device. |
| TC-002 | FR-LOCKPANEL-028, FR-LOCKPANEL-029 UC-LOCKPANEL-007 | Given a manual lock requested while the device is not connected. When `lock-state` is read. Then `last_command` has exactly the keys `id`, `type`, `reason`, `status`, `created_at`, `acked_at` with `type` `LOCK`, `reason` `manual`, `status` `pending`, `created_at` an integer within the test's start/end wall-clock window (ms), `acked_at` null; `state` is `NORMAL` and `desired` `LOCKED`. | Exact key set; ms integer; pending has null ack time. |
| TC-003 | FR-LOCKPANEL-028, FR-LOCKPANEL-029 UC-LOCKPANEL-007 | Given the device connected on the command connection so the `LOCK` is `sent`. When `lock-state` is read. Then `last_command.status` is `sent` and `acked_at` null. | sent state. |
| TC-004 | FR-LOCKPANEL-027, FR-LOCKPANEL-029 UC-LOCKPANEL-007 | Given a `sent`/delivered `LOCK`. When the device acks `ok` over HTTP. Then `lock-state` has `last_command.status` `ok` and `acked_at` an integer inside the time window of the ack call, `state` `LOCKED`, `origin` `MANUAL`. | HTTP ack path. |
| TC-005 | FR-LOCKPANEL-027, FR-LOCKPANEL-029 UC-LOCKPANEL-007 | Given a `LOCK` delivered over the command connection. When the device acks `error` through the WebSocket. Then `last_command.status` is `error` and `acked_at` is an integer inside the window; `state` stays `NORMAL`. | WS ack path; error result. |
| TC-006 | FR-LOCKPANEL-027 UC-LOCKPANEL-007 | Given a command already acked `ok` with a recorded `acked_at`. When the device repeats the same ack (HTTP and WS) and sends a contradictory ack (`error`). Then those are rejected as before and `lock-state.last_command.acked_at` and `status` are unchanged (same literal read before and after). | Repeated and rejected acks, both channels. |
| TC-007 | FR-LOCKPANEL-028 UC-LOCKPANEL-007 | Given a schedule-originated `LOCK` older than a manual `UNLOCK`. When `lock-state` is read. Then `last_command` is the `UNLOCK` (`reason` `manual`). Given two commands with equal `created_at`, then the one with the higher `id` is returned. | Ordering by `created_at` then `id`; any reason. |
| TC-008 | FR-LOCKPANEL-028 UC-LOCKPANEL-007 | Given a `LOCK` with `reason` `schedule`. When `lock-state` is read. Then `last_command.reason` is `schedule`. | Reason schedule. |
| TC-009 | FR-LOCKPANEL-028 UC-LOCKPANEL-007 | Given a pending `LOCK` that is then voided by FR-LOCK-035 (e.g. the opposite manual request cancels it) and a `REQUEST_LOCATION` and `RELOAD_LOCK_SCHEDULES` created after it. When `lock-state` is read. Then `last_command` is the surviving lock command (or null if none), never the voided one nor a non-lock command. | Voided commands; other command types. |
| TC-010 | FR-LOCKPANEL-029 UC-LOCKPANEL-007 | Given a database row with a `LOCK` in `ok` and no stored ack time (a command confirmed before this change, inserted directly). When `lock-state` is read. Then `last_command.status` `ok` and `acked_at` null. | Legacy rows; existing database upgraded without data loss. |
| TC-011 | FR-LOCKPANEL-030 UC-LOCKPANEL-007 | Given a device with a lock command that is deleted and enrolled again with the same id. When `lock-state` is read. Then `last_command` is null. | Re-enrolment. |
| TC-012 | FR-LOCKPANEL-028 UC-LOCKPANEL-007 | When `lock-state` is read for a device that does not exist. Then the response is the same not-found error as before this change. | Unknown device. |
| TC-013 | FR-LOCKPANEL-028 UC-LOCKPANEL-005 | Given a `LOCK` then an `UNLOCK` both acked `ok`. When `lock-state` is read. Then `state` `NORMAL`, `desired` `NORMAL`, `last_command.type` `UNLOCK`, `status` `ok` (existing fields keep their FR-LOCK-055 meaning). | Existing fields unchanged. |

## Server: page, assets and listeners (I)

| TC | Covers | Given / When / Then | Corner cases |
|----|--------|---------------------|--------------|
| TC-014 | FR-LOCKPANEL-023 UC-LOCKPANEL-001 | When `GET /lock/dev-test` on the panel listener. Then 200 HTML whose title contains «Bloqueo» and the device id, with the same Content-Security-Policy value as the map page and only own-origin script/style references. | Same origin limits as the map. |
| TC-015 | FR-LOCKPANEL-023 UC-LOCKPANEL-001 | When the page's script and stylesheet are requested on the panel listener. Then 200 with the right content types. | Assets served. |
| TC-016 | FR-LOCKPANEL-023 UC-LOCKPANEL-001 | When `GET /lock/dev-test` and the lock page's asset paths are requested on the device listener. Then each is 404. And the device routes do not appear on the panel. | Listener separation. |
| TC-017 | FR-LOCKPANEL-023, FR-LOCKPANEL-022 UC-LOCKPANEL-001 | When `GET /lock/unknown-device` on the panel. Then the page is served (the page itself reports the missing device from the API). | Unknown device id. |
| TC-018 | FR-LOCKPANEL-024 UC-LOCKPANEL-002 | Given two enrolled devices. When the device list page is fetched. Then each entry has a link «Bloqueo» to `/lock/{id}` in addition to its map link. | Several devices; map link kept. |
| TC-019 | FR-LOCKPANEL-025, FR-LOCKPANEL-026 UC-LOCKPANEL-002 | When the map page and lock page of `dev-test` are fetched. Then the map page has a visible «Bloqueo» link to `/lock/dev-test` and the lock page has a visible «← Mapa» link to `/map/dev-test`. | Same device in both links. |
| TC-020 | FR-LOCKPANEL-005, FR-LOCKPANEL-027, FR-LOCKPANEL-028 UC-LOCKPANEL-003 UC-LOCKPANEL-004 | Server flow of the feature path: save a disabled Mon–Fri 22:00–07:00 schedule (days returned in week order); manual lock → `pending`; `lock-state` shows `NORMAL`/`LOCKED`/last_command pending without ack time; the device with its fingerprint fetches its commands, receives the `LOCK`, acks `ok`; `lock-state` shows `LOCKED`, `MANUAL`, recent `since`, last_command `ok` with recent `acked_at`; then manual unlock rejected by `error` leaves `state` `LOCKED`, `desired` `NORMAL`, last_command `UNLOCK` `error` with `acked_at`. | End-to-end server flow through both listeners; empty schedule save rejected leaves the stored schedule. |
| TC-021 | FR-LOCKPANEL-005, FR-LOCKPANEL-008 UC-LOCKPANEL-003 | When a schedule with no days, then one with start equal to end, is saved. Then each is rejected with a 4xx and a text; `GET lock-schedules` still returns the prior list. | Invalid input. |
| TC-022 | FR-LOCKPANEL-005 UC-LOCKPANEL-003 | When saving an empty list. Then `GET lock-schedules` returns an empty set. | Empty list clears. |
| TC-023 | server/README FR-LOCKPANEL-023 UC-LOCKPANEL-001 | The `server/README.md` documents the `/lock/{device}` page and the `last_command` field of `lock-state` (checked by a readme test like `lock_readme.rs`). | Documentation. |

## Browser: schedules (B)

Each case opens `/lock/dev-test` unless stated.

| TC | Covers | Given / When / Then | Corner cases |
|----|--------|---------------------|--------------|
| TC-024 | FR-LOCKPANEL-001, FR-LOCKPANEL-002 UC-LOCKPANEL-001 | Given saved schedules in this order: Mon–Fri 22:00–07:00 enabled; Sat 09:00–11:30 disabled. Then the page lists them in that order, with «lun mar mié jue vie», «22:00 – 07:00 (día siguiente)», «habilitada», then «sáb», «09:00 – 11:30» with no «(día siguiente)», «deshabilitada». | Days in week order; abbreviations with accents; order kept. |
| TC-025 | FR-LOCKPANEL-003 UC-LOCKPANEL-001 | Given no schedules. Then the page shows «Sin franjas de bloqueo». And after the last schedule is removed in the editor, and saved, it shows the same text. | Empty list. |
| TC-026 | FR-LOCKPANEL-004 UC-LOCKPANEL-003 | Given one schedule. When the person ticks/unticks days, changes start and end, toggles enabled, presses «Añadir franja» then «Quitar» on another. Then the editor reflects each change; the new schedule is last, enabled with no days; the server still holds the original list (read through the API). | Nothing saved until «Guardar franjas»; keyboard operation (Tab/Space on checkboxes and buttons) works; narrow viewport (360 px) keeps all controls reachable. |
| TC-027 | FR-LOCKPANEL-005, FR-LOCKPANEL-007 UC-LOCKPANEL-003 | Given no schedules. When the person adds a schedule, ticks lun–vie, sets 22:00 and 07:00, and presses «Guardar franjas». Then «Franjas guardadas» appears, the list shows the server's schedule with «(día siguiente)», and the API returns exactly that one schedule. | Spec flow «Editar». |
| TC-028 | FR-LOCKPANEL-005 UC-LOCKPANEL-003 | Given three saved schedules. When the person removes the middle one, edits the first and saves. Then the API returns exactly the two remaining schedules in displayed order, days in week order (days ticked in non-week order). | Replacement of the full set; order. |
| TC-029 | FR-LOCKPANEL-007 UC-LOCKPANEL-003 | When a save succeeds. Then the lock state is requested again (the page requests `lock-state` after the save: observed through the panel request log or an updated field). | Reload after save. |
| TC-030 | FR-LOCKPANEL-006, FR-LOCKPANEL-010 UC-LOCKPANEL-003 | Given the save request is held. Then «Guardar franjas» is disabled and the page indicates «Guardando…» (saving text); after the response it is enabled again and a second save replaces the earlier indicator. | Double click does not send two requests. |
| TC-031 | FR-LOCKPANEL-008 UC-LOCKPANEL-003 | When the person unticks every day of a schedule and saves. Then the page shows «No se guardaron las franjas:» followed by the server's rejection text, the edited list is still there, no «Franjas guardadas», and the API still holds the previous schedules. Same with start equal to end. | Invalid input; edits kept; spec flow «Inválida». |
| TC-032 | FR-LOCKPANEL-009 UC-LOCKPANEL-003 | Given the save fails with a 500 (server error) or a network failure, and a device deleted after the page opened (404). Then the page says the schedules could not be saved, keeps the edited list, and the button is enabled again. | Non-validation failures. |

## Browser: manual lock (B)

| TC | Covers | Given / When / Then | Corner cases |
|----|--------|---------------------|--------------|
| TC-033 | FR-LOCKPANEL-011 UC-LOCKPANEL-004 | Given each of the combinations (NORMAL/NORMAL, LOCKED/LOCKED, NORMAL desired LOCKED). Then «Bloquear ahora» and «Desbloquear ahora» are both visible and enabled. | Both buttons always. |
| TC-034 | FR-LOCKPANEL-012, FR-LOCKPANEL-016 UC-LOCKPANEL-004 | Given the request is held. When «Bloquear ahora» is pressed. Then both buttons are disabled and the page says it is sending the order; after the response both are enabled and a second press replaces the earlier message. Same with «Desbloquear ahora». The server holds a `LOCK`/`UNLOCK` with `reason` `manual` respectively. | Keyboard activation with Enter; no double submit. |
| TC-035 | FR-LOCKPANEL-013, FR-LOCKPANEL-014 UC-LOCKPANEL-004 | Given the device is not connected. When «Bloquear ahora» is pressed. Then the page says the device is not connected and the order will be sent when it connects; and the lock state is requested again, showing «Estado deseado: Bloqueado» while the state stays «Normal». | pending; desired changes, state does not. |
| TC-036 | FR-LOCKPANEL-013 UC-LOCKPANEL-004 | Given the device connected on the command connection. When «Bloquear ahora» is pressed. Then the page says the order was sent to the device and awaits its confirmation. | sent. |
| TC-037 | FR-LOCKPANEL-013 UC-LOCKPANEL-004 | Given a `pending` `LOCK` exists. When «Bloquear ahora» is pressed again. Then the message is the same as for a newly created order and the server still has one lock command. | Existing pending command returned. |
| TC-038 | FR-LOCKPANEL-015 UC-LOCKPANEL-004 | Given the request fails (500, network error, device removed). Then the page says the order could not be sent, the displayed state is unchanged, and buttons are enabled again. | Failure paths. |

## Browser: state, policy and last command (B)

| TC | Covers | Given / When / Then | Corner cases |
|----|--------|---------------------|--------------|
| TC-039 | FR-LOCKPANEL-017 UC-LOCKPANEL-005 | Given a `LOCK` manual acked `ok` (since = a known instant, e.g. 2026-01-02 03:04 in the browser zone set by the test). Then the page shows «Bloqueado», «manual» and «02/01/2026 03:04». With a schedule-origin `UNLOCK` acked `ok`: «Normal», «por franja» and its time. | Both states and origins; date format `dd/mm/aaaa hh:mm`; browser timezone. |
| TC-040 | FR-LOCKPANEL-018 UC-LOCKPANEL-005 | Given a device that never confirmed a lock. Then the page shows «Normal» and says the device has not confirmed any lock yet, with no origin or time text. | origin/since null. |
| TC-041 | FR-LOCKPANEL-019 UC-LOCKPANEL-005 | Given state `NORMAL` and desired `LOCKED`, then both «Normal» and «Estado deseado: Bloqueado» are visible. Given state `LOCKED`, desired `NORMAL`: «Bloqueado» and «Estado deseado: Normal». | Difference shown. |
| TC-042 | FR-LOCKPANEL-031 UC-LOCKPANEL-005 | Given state equals desired (also with a last command in `error` and with none). Then the page shows «Política: aplicada». | Equal wins over error. |
| TC-043 | FR-LOCKPANEL-031 UC-LOCKPANEL-005 | Given state differs from desired and the last lock command is `pending`, and then `sent`. Then «Política: pendiente». | Both pending and sent. |
| TC-044 | FR-LOCKPANEL-031 UC-LOCKPANEL-005 | Given the device acks the `LOCK` `error` (state `NORMAL`, desired `LOCKED`). Then «Política: no aplicada (el device respondió con error)». Spec flow «Error del device». | Error ack. |
| TC-045 | FR-LOCKPANEL-031 UC-LOCKPANEL-005 | Given state differs from desired and there is no lock command in the response (response stub with `last_command` null). Then «Política: pendiente». | No command. |
| TC-046 | FR-LOCKPANEL-032 UC-LOCKPANEL-007 | Given a manual `LOCK` pending. Then the page shows «Bloquear», «manual», «pendiente», its creation time (`dd/mm/aaaa hh:mm`) and that there is no ack yet; with `sent`: «enviado» and no ack yet. | pending/sent states. |
| TC-047 | FR-LOCKPANEL-032 UC-LOCKPANEL-007 | Given an `UNLOCK` by schedule acked `ok`, then one acked `error`. Then the page shows «Desbloquear», «por franja», the state «ok»/«error», creation time, ack time and result «ok»/«error». | Ack time and result. |
| TC-048 | FR-LOCKPANEL-032 UC-LOCKPANEL-007 | Given a stub response with status `ok` and `acked_at` null (legacy command). Then no ack time is shown and the page does not say that the ack is missing as pending; no error. | Legacy null ack. |
| TC-049 | FR-LOCKPANEL-032 UC-LOCKPANEL-007 | Given `last_command` null. Then the page shows «Sin comandos de bloqueo». | Empty. |
| TC-050 | FR-LOCKPANEL-017, FR-LOCKPANEL-019, FR-LOCKPANEL-031, FR-LOCKPANEL-032 UC-LOCKPANEL-005 UC-LOCKPANEL-004 | Manual-lock flow in the real browser: device disconnected, press «Bloquear ahora»; the page shows pending message, «Estado deseado: Bloqueado», «Normal», «Política: pendiente», «Bloquear», «manual», «pendiente». The device fetches the commands and acks `ok`; within 10 s with no reload the page shows «Bloqueado», «manual», «Política: aplicada» and the ack time. | Spec flow «Bloqueo manual»; no reload (a page marker set before survives). |

## Browser: periodic refresh (B)

| TC | Covers | Given / When / Then | Corner cases |
|----|--------|---------------------|--------------|
| TC-051 | FR-LOCKPANEL-033 UC-LOCKPANEL-006 | Given the page open and visible. When a state change happens on the server. Then within 10 s (plus margin) the state, desired, policy and last command update; with a counted request log, the interval between lock-state requests is about 10 s. | No reload. |
| TC-052 | FR-LOCKPANEL-033 UC-LOCKPANEL-006 | Given edits in the schedule list, an unsaved checkbox, a «Franjas guardadas» indicator and a manual-lock message on screen. When a refresh happens. Then the edited list, the indicators and the messages stay unchanged, and no `lock-schedules` request is made by the refresh. | Edits untouched; schedules not polled. |
| TC-053 | FR-LOCKPANEL-034 UC-LOCKPANEL-006 | Given the tab hidden (visibility `hidden`). Then no `lock-state` requests during more than 10 s. When it becomes visible. Then a request is made at once and the 10 s cycle resumes. | Hidden/visible transition; no duplicate timers after several toggles. |
| TC-054 | FR-LOCKPANEL-035 UC-LOCKPANEL-006 | Given a loaded state and the next refresh fails (500 or network). Then the last state remains and the page says the state could not be updated; when the next refresh succeeds the notice is gone. | Failure then recovery. |
| TC-055 | FR-LOCKPANEL-035, FR-LOCKPANEL-022 UC-LOCKPANEL-006 | Given a device that does not exist. Then no periodic `lock-state` requests are made over more than 10 s. | No polling for missing device. |

## Browser: loading, errors, unknown device, navigation (B)

| TC | Covers | Given / When / Then | Corner cases |
|----|--------|---------------------|--------------|
| TC-056 | FR-LOCKPANEL-020 UC-LOCKPANEL-001 | Given the schedule and state requests are held. Then the page indicates they are loading; once they answer the indicators go away. | Both loads independent. |
| TC-057 | FR-LOCKPANEL-021 UC-LOCKPANEL-001 | Given the schedule request fails. Then the page says the schedules could not be loaded, shows neither the editor nor «Guardar franjas», while state, buttons and last command still work. | Partial failure. |
| TC-058 | FR-LOCKPANEL-021 UC-LOCKPANEL-005 | Given the first `lock-state` request fails. Then the page says the state could not be loaded and shows no state, desired state, policy or last command, while schedules and manual buttons still work. | Partial failure (inverse). |
| TC-059 | FR-LOCKPANEL-022 UC-LOCKPANEL-001 | Given `/lock/unknown-device`. Then the page says the device does not exist and shows no schedules, no manual-lock buttons, no state and no last command. | Unknown device. |
| TC-060 | FR-LOCKPANEL-024, FR-LOCKPANEL-026, FR-LOCKPANEL-025 UC-LOCKPANEL-002 | Start at the device list; press «Bloqueo» of `dev-test` → URL `/lock/dev-test`, page loaded; press «← Mapa» → `/map/dev-test`; press the map's «Bloqueo» → `/lock/dev-test`. | Round trip; keyboard Tab+Enter on links. |
| TC-061 | FR-LOCKPANEL-001, FR-LOCKPANEL-004, FR-LOCKPANEL-011 UC-LOCKPANEL-001 | At a 360 px wide viewport the editor, the manual buttons and the state are visible without horizontal scrolling of the page body. | Narrow screen. |

## Coverage

| Requirement | Cases |
|-------------|-------|
| FR-LOCKPANEL-001 | TC-024, TC-061 |
| FR-LOCKPANEL-002 | TC-024 |
| FR-LOCKPANEL-003 | TC-025 |
| FR-LOCKPANEL-004 | TC-026, TC-061 |
| FR-LOCKPANEL-005 | TC-020, TC-021, TC-022, TC-027, TC-028 |
| FR-LOCKPANEL-006 | TC-030 |
| FR-LOCKPANEL-007 | TC-027, TC-029 |
| FR-LOCKPANEL-008 | TC-021, TC-031 |
| FR-LOCKPANEL-009 | TC-032 |
| FR-LOCKPANEL-010 | TC-030 |
| FR-LOCKPANEL-011 | TC-033, TC-061 |
| FR-LOCKPANEL-012 | TC-034 |
| FR-LOCKPANEL-013 | TC-035, TC-036, TC-037 |
| FR-LOCKPANEL-014 | TC-035 |
| FR-LOCKPANEL-015 | TC-038 |
| FR-LOCKPANEL-016 | TC-034 |
| FR-LOCKPANEL-017 | TC-039, TC-050 |
| FR-LOCKPANEL-018 | TC-040 |
| FR-LOCKPANEL-019 | TC-041, TC-050 |
| FR-LOCKPANEL-020 | TC-056 |
| FR-LOCKPANEL-021 | TC-057, TC-058 |
| FR-LOCKPANEL-022 | TC-017, TC-055, TC-059 |
| FR-LOCKPANEL-023 | TC-014, TC-015, TC-016, TC-017, TC-023 |
| FR-LOCKPANEL-024 | TC-018, TC-060 |
| FR-LOCKPANEL-025 | TC-019, TC-060 |
| FR-LOCKPANEL-026 | TC-019, TC-060 |
| FR-LOCKPANEL-027 | TC-004, TC-005, TC-006, TC-020 |
| FR-LOCKPANEL-028 | TC-001, TC-002, TC-003, TC-007, TC-008, TC-009, TC-012, TC-013, TC-020 |
| FR-LOCKPANEL-029 | TC-002, TC-003, TC-004, TC-005, TC-010 |
| FR-LOCKPANEL-030 | TC-001, TC-009, TC-011 |
| FR-LOCKPANEL-031 | TC-042, TC-043, TC-044, TC-045, TC-050 |
| FR-LOCKPANEL-032 | TC-046, TC-047, TC-048, TC-049, TC-050 |
| FR-LOCKPANEL-033 | TC-051, TC-052 |
| FR-LOCKPANEL-034 | TC-053 |
| FR-LOCKPANEL-035 | TC-054, TC-055 |

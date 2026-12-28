# Test cases — #151 avisos del modo antirrobo

Levels: **U** unit, **I** integration (real router in process, temporary SQLite; JVM tests with fakes for locator),
**B** browser (headless Chrome on the panel page), **A** agent script tests (`agent/tests/run.sh`), **D** documentation/static check.
All numbers are fake (`+34600000000`, `+33600000000`, ...), all locations fake (40.0, -3.0). Names are examples.
Components: S = server, L = locator (JVM), A = agent.

## Server: numbers (panel routes)

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-001 | FR-001, 004, 016 · UC-001 | I S | Given a registered device with no numbers, when `GET /anti-theft/{device}/alert-numbers` on the panel, then `200` and body exactly `{"numbers":[]}`. | empty |
| TC-002 | FR-002, 011, 012, 016, 017 · UC-001 | I S | When `PUT` `{"numbers":[{"name":"  Ejemplo A ","number":"600 000 000"},{"name":"Ejemplo B","number":"06 00 00 00 00"}]}`, then `200` with `[{"name":"Ejemplo A","number":"+34600000000"},{"name":"Ejemplo B","number":"+33600000000"}]`; a later `GET` returns the same. | name trimmed; E.164 only returned |
| TC-003 | FR-002, 011 · UC-001 | U S | Number parser table. Accepted: `600 000 000`→`+34600000000`; `900.000.000`→`+34900000000`; `600-000-000`→`+34600000000`; `07 00 00 00 00`→`+33700000000`; `+34 600 000 000`→`+34600000000`; `0034 600000000`→`+34600000000`; `+33 6 00 00 00 00`→`+33600000000`; `0033 6 00 00 00 00`→`+33600000000`; `+33100000000`→`+33100000000`. Rejected: `500 000 000` (ES first digit 5), `+34500000000`, `60000000` (8 digits), `6000000000` (10 digits, no leading 0), `00 00 00 00 00` (FR first digit 0) rejected, `+330600000000` (0 after prefix), `+49 30 000000`, `+44 7000 000000`, `60a 000 000`, `600 000 00#`, empty string, `+34`. | boundary digits 1/9/0/5, separators, letters |
| TC-004 | FR-011, 018 · UC-002 | I S | Given stored list L, when `PUT` with a German number, a 8-digit number, or `abc` in position 2, then `400`, Spanish text that names position and typed value, and `GET` returns L unchanged. | each invalid form; list unchanged |
| TC-005 | FR-012, 018 · UC-002 | I S | `PUT` with empty name, whitespace-only name, 51-character name → `400` naming position and name, list unchanged. 50-character name and 1-character name → `200`. Two numbers with the same name → `200`. | boundary 1/50; duplicate names allowed |
| TC-006 | FR-013, 018 · UC-002 | I S | `PUT` with 5 distinct numbers → `200`; with 6 → `400` and list unchanged. | boundary 5/6 |
| TC-007 | FR-014, 018 · UC-002 | I S | `PUT` with `600 000 000` and `+34 600 000 000` → `400` "repetido"; with `0033 6 00 00 00 00` and `06 00 00 00 00` → `400`; same digits `+34600000000` vs `+33600000000` (different country) → `200`. List unchanged after the `400`s. | same number in other forms |
| TC-008 | FR-015, 016, 017 · UC-001 | I S | Save [A, B], then save [B, A]; `GET` returns B first. | reorder |
| TC-009 | FR-017, 018, 004 · UC-001, UC-002 | I S | `PUT {"numbers":[]}` on a device with numbers → `200` `{"numbers":[]}` and later `GET` empty. Bodies `not json`, `{}`, `{"numbers":"x"}`, `{"numbers":[{"name":"A"}]}`, `{"numbers":[{"name":"A","number":"600000000","extra":1}]}` → `400`, list unchanged. | malformed, missing/extra fields |
| TC-010 | FR-001 · UC-001 | I S | Two devices; `PUT` list on device 1; `GET` device 2 returns empty, and a different `PUT` on device 2 leaves device 1's list intact. | isolation |
| TC-011 | FR-019 · UC-001 | I S | `GET`/`PUT` alert-numbers and `GET alerts` for an unknown device → `404`, and no row nor command is created. With the database made failing (closed pool), `PUT` → `503` and the previous list is intact (no half list). | atomic replace |
| TC-012 | FR-020, 027, 028 · UC-001 | I S | Each accepted `PUT` creates a `RELOAD_ANTI_THEFT` command; a second accepted `PUT` while the first is `pending` creates none; a rejected `PUT` creates none. After the device acks the first, a new `PUT` creates a new one. | no duplicate pending |
| TC-013 | FR-003, 025 · UC-006 | I S | On the device API router, with and without fingerprint header: `PUT`/`GET /anti-theft/{device}/alert-numbers`, `GET /anti-theft/{device}/alerts` and `GET /anti-theft-mode/{device}` → `404`, and nothing changes. No device route can create/change/delete numbers. | with/without header |

## Server: event alerts

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-014 | FR-007, 021, 022 · UC-003 | I S | Given numbers [A, B], when the panel activates, renews and deactivates, then `GET alerts` lists `ACTIVATED`, `RENEWED`, `DEACTIVATED` in `at` order, each with recipients A, B (names, numbers) and sms/call `{"status":"pending","at":null,"reason":null}`; each event created a `RELOAD_ANTI_THEFT` (after the device acked the previous one). | one alert per event |
| TC-015 | FR-007 · UC-003 | I S | Activating with a current activation (`200`, no new event) adds no event, no recipients and no command. | repeated action |
| TC-016 | FR-007, 022 · UC-003 | I S | Activation expires by itself (fake clock) → `EXPIRED` event with the then-current recipients and a `RELOAD_ANTI_THEFT`. Same for the `EXPIRED` registered at server start for an activation already past its end. | auto and startup expiry |
| TC-074 | FR-007, 021, 022 · UC-003 | I S | Given numbers [A, B], when the device activates with `POST /anti-theft-status/{device}/activate` (`201`), then `GET alerts` lists one `ACTIVATED` with recipients A, B in `pending` and one `RELOAD_ANTI_THEFT` is created and delivered; an `ANTI_THEFT_CHANGED` in `pending` does not prevent it. A second activate (`200`) creates neither. | activation from the phone (#150) |
| TC-017 | FR-021 · UC-003 | I S | Activate with [A]; save [B, C]; renew. `ACTIVATED` keeps recipient A only, `RENEWED` has B, C. | snapshot |
| TC-018 | FR-008 · UC-003 | I S | With numbers configured, no panel or device route, header, query, or body field exists that skips alerts: every lifecycle request still registers its event with recipients (try extra fields in activate body, device API `POST` to activation routes → `404`/unchanged). | no suppression |
| TC-019 | FR-009 · UC-003 | I S | With the empty list, activate (`201`), renew, deactivate, expire: same codes and same six-field activation object as in `FR-ANTITHEFT`; events have `recipients: []`. | empty list |
| TC-020 | FR-023, 024 · UC-011 | I S | `GET /anti-theft/{device}/alerts` after results are posted returns exactly the documented shape: event keys `type`,`at`,`recipients`; recipient keys `name`,`number`,`sms`,`call`; status keys `status`,`at`,`reason`. Only the most recent activation (by `started_at`) is shown, current or closed; an older closed activation is not. | key sets; two activations |
| TC-021 | FR-023 · UC-011 | I S | Device with no activations → `200` `{"activation_id":null,"events":[]}`. | empty |
| TC-022 | FR-024 · UC-011 | I S | Statuses/reasons round-trip: sms `sent` (at set, reason null), `failed` with each of `no_service`, `radio_off`, `no_permission`, `error`; call `done`, `failed`, `not_sent_offline` (at null, reason null); `pending` has at/reason null. | every enum value |

## Server: device API

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-023 | FR-029, 030 · UC-004 | I S | Device named "Móvil de ejemplo" with numbers [B, A], no activation: `GET /anti-theft-alerts/{device}` with fingerprint → `200` exactly keys `device_name`,`activation_id`(null),`active`(false),`ends_at`(null),`numbers`,`pending`(`[]`). | exact keys |
| TC-024 | FR-029, 030 · UC-004 | I S | After activation with recipients: `active` true, `ends_at` equals `GET /anti-theft-status/{device}`'s `ends_at`, `pending` is `[{"activation_id":N,"type":"ACTIVATED","at":T}]`. After the first accepted result `pending` no longer has it, even if other recipients are still `pending`. Events with no recipients (empty list) never appear in `pending`. Several events are listed by `at`. | partial results; ordering |
| TC-025 | FR-031, 035 · UC-004 | I S | `GET` and `POST results` without header, with unknown fingerprint, and with another device's fingerprint → `401` byte-identical to the `POST /telemetry/{device}` case; the `GET` leaves last contact unchanged (compared before/after). | identity cases |
| TC-026 | FR-032, 033 · UC-005 | I S | `POST results` with `sms` `sent` at T1 for A → `200`, event as in FR-023 with A's sms `sent`, call `pending`. Then `call` `done` for A only: sms stays `sent`. Repeating the same body leaves the same state. | partial update; idempotent |
| TC-027 | FR-032, 033 · UC-005 | I S | Result with both `sms` `sent` and `call` `failed` `no_service` for B, with `at` per rule (`at` set for sent/done/failed, rejected for `pending`). | combined |
| TC-028 | FR-034 · UC-005 | I S | Result for `+34611111111` "Ejemplo Z" not among recipients → appended last in `recipients` with name received and `pending` for what it did not bring. | extra number |
| TC-029 | FR-032, 035 · UC-005 | I S | `400` and nothing changed for: status `pending` in results, `sent` with `reason`, `failed` without valid reason, `done` for `sms`, `sent` for `call`, element with neither `sms` nor `call`, non-E.164 number, missing `type`, bad JSON. `404` for an event (activation_id/type/at) not in that device (also another device's event). `503` with failing DB and no partial write. | invalid bodies; cross-device |
| TC-030 | FR-027, 028 · UC-004 | I S | `RELOAD_ANTI_THEFT` appears in `GET /commands/{device}` (as `RELOAD_LOCK_SCHEDULES` does) with exactly `id`,`type`,`status`,`created_at`; is sent over the websocket, acked, and follows FR-COMMAND/FR-WS rules (delivered once, ack marks it done). | representation |
| TC-031 | FR-025, 026 · UC-006 | I S | Panel router: `GET /anti-theft-alerts/{device}` and `POST /anti-theft-alerts/{device}/results` → `404`. Device router: panel routes of TC-013 → `404`. The alerts route and page exist only on their own listener. | both directions |

## Server: lifecycle of data

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-032 | FR-005 · UC-007 | I S | Device with numbers, events and results is deleted; numbers and results are gone from the database; `device add` with the same id gives `{"numbers":[]}` and `{"activation_id":null,"events":[]}`. Another device's numbers survive. | other device intact |
| TC-033 | FR-006 · UC-007 | I S | Retention purge with old activations/events runs; numbers and alert results are still present (purge of old data aside). | old data |

## Server: page and links

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-034 | FR-057 · UC-008 | I S | Panel `GET /anti-theft-mode/{device}` → `200` HTML with title «Modo antirrobo» and the device id; same origin limits (headers/CSP) as `/map/{device}`; its assets are not served on the device API (`404`). | headers equal map page |
| TC-035 | FR-058 · UC-008 | B | Device list entry has a «Modo antirrobo» link to `/anti-theft-mode/{device}`; map page has it too; the page has «← Mapa» to `/map/{device}`. | link per entry |

## Browser: page (headless Chrome, fake panel API)

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-036 | FR-059 · UC-009 | B | Status active until today 11:20 shows «Activo hasta 11:20»; end on another day shows `dd/mm/aaaa hh:mm`; inactive shows «Inactivo». | today vs other day |
| TC-037 | FR-060 · UC-009 | B | Click «Activar»: all three buttons disabled while the request is held; afterwards state shows «Activo hasta …» and alerts are reloaded (request observed). Same for «Renovar», «Desactivar» («Inactivo»). | double click does one request |
| TC-038 | FR-060 · UC-009 | B | Server answers `409` to «Renovar» → «No hay activación vigente», state unchanged; `500`/network error → "no se pudo" message, state unchanged; buttons enabled again. | 409 vs other |
| TC-039 | FR-061 · UC-010 | B | Saved list shows rows in order with name and E.164. «Añadir número» adds an empty last row; with 5 rows it is disabled; «Quitar» removes; «Subir»/«Bajar» reorder (first «Subir» and last «Bajar» no-ops/disabled); editing sends nothing until «Guardar números». Keyboard: rows and buttons reachable with Tab, activated with Enter/Space. | 0, 1, 5 rows; keyboard |
| TC-040 | FR-062 · UC-010 | B | «Guardar números» sends the `PUT` with page order; on `200` the list shows returned E.164 (`600 000 000` becomes `+34600000000`) and «Números guardados». | normalisation shown |
| TC-041 | FR-062 · UC-010 | B | `400` with text "repetido" → «No se guardaron los números:» plus that text, edited list kept; `503` → "no se pudieron guardar", edited list kept. | both rejections |
| TC-042 | FR-063 · UC-010 | B | Empty saved list shows «Sin números de aviso: los avisos del modo antirrobo no tienen destinatarios»; disappears after saving one number; reappears after saving empty. Removing rows without saving does not hide it. | not tied to edit state |
| TC-043 | FR-064 · UC-011 | B | Alerts show event labels «Activado», «Renovado», «Desactivado», «Terminado (1 hora sin renovar)» with HH:MM; per recipient name, number, SMS «enviado 10:05»/«pendiente»/«fallido: sin cobertura»/«no enviado: móvil sin datos», call «hecha 10:06»/«pendiente»/«fallida: modo avión»/«no hecha: móvil sin datos»; reasons «sin permiso», «error». | every text |
| TC-044 | FR-065 · UC-011 | B | Event with `recipients: []` shows «Sin destinatarios»; no activations shows «Sin activaciones del modo antirrobo». | empty states |
| TC-045 | FR-066 · UC-011 | B | Visible tab (fake timers): status and alerts requested every 10 s and updated without reload; a half-edited number row and focus survive the refresh. Hidden tab: no requests during 30 s; on becoming visible an immediate request. | hidden/visible |
| TC-046 | FR-067 · UC-008 | B | First load shows loading indicator. Failing numbers request shows "no se pudieron cargar los números" while status and alerts still render; same for status and alerts individually. A failing periodic poll keeps last data, shows "no se pudo actualizar", and clears after the next success. | partial failure |
| TC-047 | FR-068 · UC-008 | B | Unknown device (`404`) → page says the device does not exist; no buttons, numbers or alerts. | not found |

## Server end-to-end flow

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-048 | FR-016, 017, 021, 022, 023, 027, 029, 030, 033 · UC-001, 003, 004, 005, 011 | I S | The feature path in `feature-path.md` sections 1–3 end to end on both routers in process: save [A,B], conflicting saves rejected, reorder, `active` false with pending empty; activate, `RELOAD_ANTI_THEFT`, device query shows `ACTIVATED` pending; results posted; panel shows exact states, times and `no_service`; device query no longer lists it; empty list then renew/deactivate give `RENEWED`/`DEACTIVATED` without recipients and an empty `pending`. | full flow |
| TC-049 | FR-025, 026, 031 · UC-006 | I S | Feature path section 4: device-API call to panel numbers route `404`; panel call to device alerts route `404`; no-header device query `401`. | |

## Locator (JVM, fakes: SMS sender, dialer, location source, clock, MockWebServer, persistent store)

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-050 | FR-036 · UC-012 | I L | The locator queries `GET /anti-theft-alerts/{device}` at service start; on `RELOAD_ANTI_THEFT` it queries and then acks `ok`; when the query returns `500` the ack is `error`. After a failed query, on the next regained connectivity it queries again. | ack ok/error |
| TC-051 | FR-037 · UC-012 | I L | After a `200` query the store holds device name, active activation with `ends_at` and numbers; a new locator instance on the same store (restart) alerts without network from them. A failing query leaves the stored data untouched. | restart |
| TC-052 | FR-038 · UC-013 | I L | The same event (`activation_id`,`type`,`at`) appearing in `pending` in two queries, and after a restart, produces SMS and calls once. | no repeat |
| TC-053 | FR-039, 044 · UC-013 | I L | Two new pending events `ACTIVATED`, `RENEWED` arrive while an alert for an earlier one is running: after that alert finishes they are alerted in `at` order, never overlapping. Numbers used are the last stored list when the alert starts. | queueing |
| TC-054 | FR-040, 041 · UC-014 | I L | Offline for a while; on reconnect, `pending` has two new events, `RENEWED` (earlier) and `RENEWED` (later), the activation being still current: one SMS per number and one call round for the latest only; the older event's results posted with sms and call `not_sent_offline` for every recipient. | older → not_sent_offline |
| TC-055 | FR-041 · UC-014 | I L | `ACTIVATED` and `DEACTIVATED` (and a variant with `EXPIRED`) both new in the same query: no SMS, no call; both events posted entirely `not_sent_offline`. If `ACTIVATED` was already alerted before, `DEACTIVATED` alone is alerted normally. | nothing sent |
| TC-056 | FR-044 · UC-013 | I L | Numbers [A, B, C]: every SMS (A, B, C) is sent before the first call; calls go A, B, C. | order |
| TC-057 | FR-045 · UC-013 | U L | With device name "Móvil de ejemplo", clock zone Europe/Madrid, event at 10:05: ACTIVATED `Atalaya: modo antirrobo ACTIVADO en Móvil de ejemplo, 10:05`; RENEWED at 10:20 with end `hasta las 11:20`; DEACTIVATED `DESACTIVADO en Móvil de ejemplo, 10:40`; EXPIRED at 11:05 `TERMINADO en Móvil de ejemplo a las 11:05 (1 hora sin renovar)`; each followed by `\n` and the location line. Different zone shifts hour. | four texts; midnight wrap |
| TC-058 | FR-046 · UC-013 | U L | Latest fix lat 40.0, lon -3.0, acc 12.4, at 10:04 same day: line `Ubicación de las 10:04, ±12 m: https://www.openstreetmap.org/?mlat=40.00000&mlon=-3.00000#map=17/40.00000/-3.00000`. Acc 12.5/12.6 rounds to 13; lat 40.123456 → `40.12346`; negative lon keeps `-`; decimal point even with comma locale. Fix from previous day → `dd/mm HH:MM`. No fix → `Sin ubicación`. The location source fake records zero requests for a new fix. | rounding; no fresh fix |
| TC-059 | FR-047 · UC-013 | I L | Long device name makes the text exceed one SMS: sender is asked for a multipart send; all parts accepted → `sent`; one part failing → `failed` with a reason. | multipart |
| TC-060 | FR-048 · UC-013 | I L | Fake clock: each call hangs up at dialing start + 30 s (not before 29.9 s); next call starts only after the previous hang-up, in list order, whether or not the fake says answered. | timing |
| TC-061 | FR-049 · UC-013 | I L | Call to B fails to dial (fake throws `no service`): B `failed` `no_service`, round continues to C; A and C `done` with `at` = dialing start by device clock. | continue round |
| TC-062 | FR-050 · UC-013 | I L | Call policy (`FR-CALLSCREEN`) active in whitelist mode with the alert numbers not allowed: alert calls are still made and the policy does not hang them up; a non-alert call during the round is still screened. | policy bypass limited |
| TC-063 | FR-051 · UC-013 | I L | Each SMS and call result is POSTed to `/results` as soon as obtained (observed sequence on MockWebServer) with `activation_id`,`type`,`at`, name, number, and `sms` or `call`. | immediate |
| TC-064 | FR-051 · UC-015 | I L | Server down (500/no connection): results are stored and sent after reconnect; also after a locator restart in between; each sent once. A `200` removes them from the store. | restart |
| TC-065 | FR-042 · UC-015 | I L | Stored active activation with `ends_at` E, no network. When the fake clock reaches E, an `EXPIRED` alert (`at` = E) with the text TERMINADO goes to the stored numbers (SMS then calls), activation marked closed; not before E (E−1 ms nothing). Same with network. Restart after E does not alert again. | boundary E |
| TC-066 | FR-042, 052 · UC-015 | I L | After local end alert, the query shows `EXPIRED` in `pending`: no new SMS/calls; the stored results are POSTed. Before the server registers `EXPIRED`, `POST results` gets `404`: the results are kept and retried. | results first |
| TC-067 | FR-043, 052 · UC-015 | I L | After local end alert, the query shows the activation renewed (`RENEWED` new, active again, no `EXPIRED`): results of the local end are discarded (not sent), `RENEWED` is alerted per FR-039–041, stored current activation is the query's. A case with `DEACTIVATED` instead is the same. | discard |
| TC-068 | FR-055 · UC-016 | I L | Fake sender rejects with `SecurityException`: every SMS `failed` `no_permission`; calls still made. Dialer lacks permission: every call `failed` `no_permission`, SMS still sent. Hang-up capability missing: call `done`, left up, no crash; other locator functions (location tracking) unaffected. `radio_off`, `no_service`, `error` mapping from the fake's failure kinds. | each reason |
| TC-069 | FR-056 · UC-016 | I L | Capture log output during all scenarios above: no number, name, SMS text or coordinate; the store holds only the list (FR-037) and unsent results. | log scan |
| TC-070 | FR-053 · UC-016 | I L | Manifest test: contains `SEND_SMS`, `CALL_PHONE`, `ANSWER_PHONE_CALLS`; does not contain `RECEIVE_SMS`, `READ_SMS`, `READ_CALL_LOG`, `READ_PHONE_STATE`, nor foreground service type `phoneCall`; existing permissions test updated. | forbidden list |

## Agent

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-071 | FR-054 · UC-017 | A | With fake `pm`, the agent grants `SEND_SMS`, `CALL_PHONE` and `ANSWER_PHONE_CALLS` to the locator (calls recorded in `$WORK/calls`), alongside the existing ones; revoked/missing permission is granted again on the next check; already-granted is not regranted needlessly per `FR-AGENTPERM` rules; no capture command; under dash and busybox sh. | regrant |

## Documentation and example data

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-072 | FR-010, 056 · UC-016 | D | A scan of changed sources, tests and docs finds only example numbers (`+34600000000`, `+33600000000`, `600 000 000`...) and fake coordinates; no real-looking number patterns outside the allowed list. | all components |
| TC-073 | FR-069 | D | `server/README.md` mentions each route with its listener, objects, conversion, `RELOAD_ANTI_THEFT`, response codes; `apps/locator/README.md` mentions texts, order, 30 s, offline, new permissions with the grant command, call policy not cutting alerts, SIM fixed dialing (`FR-FDN`), manual checklist; `agent/README.md` lists the permissions. A test greps for these key phrases. | |

## Coverage

FR-001: TC-001, 010 · FR-002: 002, 003 · FR-003: 013 · FR-004: 001, 009 · FR-005: 032 · FR-006: 033 · FR-007: 014–016 · FR-008: 018 · FR-009: 019 · FR-010: 072 · FR-011: 002–004, 007 · FR-012: 002, 005 · FR-013: 006 · FR-014: 007 · FR-015: 008 · FR-016: 001, 002, 008 · FR-017: 002, 008, 009 · FR-018: 004–007, 009 · FR-019: 011 · FR-020: 012 · FR-021: 014, 017 · FR-022: 014, 016 · FR-023: 020, 021 · FR-024: 020, 022 · FR-025: 013, 031 · FR-026: 031 · FR-027: 012, 030 · FR-028: 012, 030 · FR-029: 023, 024 · FR-030: 024 · FR-031: 025 · FR-032: 026, 027, 029 · FR-033: 026, 027 · FR-034: 028 · FR-035: 025, 029 · FR-036: 050 · FR-037: 051 · FR-038: 052 · FR-039: 053 · FR-040: 054 · FR-041: 054, 055 · FR-042: 065, 066 · FR-043: 067 · FR-044: 053, 056 · FR-045: 057 · FR-046: 058 · FR-047: 059 · FR-048: 060 · FR-049: 061 · FR-050: 062 · FR-051: 063, 064 · FR-052: 066, 067 · FR-053: 070 · FR-054: 071 · FR-055: 068 · FR-056: 069, 072 · FR-057: 034 · FR-058: 035 · FR-059: 036 · FR-060: 037, 038 · FR-061: 039 · FR-062: 040, 041 · FR-063: 042 · FR-064: 043 · FR-065: 044 · FR-066: 045 · FR-067: 046 · FR-068: 047 · FR-069: 073.

## Coverage by full requirement ID

In the tables above `FR-nnn` and `UC-nnn` stand for `FR-ANTIALERT-nnn` and `UC-ANTIALERT-nnn`. Full IDs:

- FR-ANTIALERT-001: TC-001, TC-010
- FR-ANTIALERT-002: TC-002, TC-003
- FR-ANTIALERT-003: TC-013
- FR-ANTIALERT-004: TC-001, TC-009
- FR-ANTIALERT-005: TC-032
- FR-ANTIALERT-006: TC-033
- FR-ANTIALERT-007: TC-014, TC-015, TC-016, TC-074
- FR-ANTIALERT-008: TC-018
- FR-ANTIALERT-009: TC-019
- FR-ANTIALERT-010: TC-072
- FR-ANTIALERT-011: TC-002, TC-003, TC-004, TC-007
- FR-ANTIALERT-012: TC-002, TC-005
- FR-ANTIALERT-013: TC-006
- FR-ANTIALERT-014: TC-007
- FR-ANTIALERT-015: TC-008
- FR-ANTIALERT-016: TC-001, TC-002, TC-008
- FR-ANTIALERT-017: TC-002, TC-008, TC-009
- FR-ANTIALERT-018: TC-004, TC-005, TC-006, TC-007, TC-009
- FR-ANTIALERT-019: TC-011
- FR-ANTIALERT-020: TC-012
- FR-ANTIALERT-021: TC-014, TC-017, TC-074
- FR-ANTIALERT-022: TC-014, TC-016, TC-074
- FR-ANTIALERT-023: TC-020, TC-021
- FR-ANTIALERT-024: TC-020, TC-022
- FR-ANTIALERT-025: TC-013, TC-031
- FR-ANTIALERT-026: TC-031
- FR-ANTIALERT-027: TC-012, TC-030
- FR-ANTIALERT-028: TC-012, TC-030
- FR-ANTIALERT-029: TC-023, TC-024
- FR-ANTIALERT-030: TC-023, TC-024
- FR-ANTIALERT-031: TC-025, TC-049
- FR-ANTIALERT-032: TC-026, TC-027, TC-029
- FR-ANTIALERT-033: TC-026, TC-027
- FR-ANTIALERT-034: TC-028
- FR-ANTIALERT-035: TC-025, TC-029
- FR-ANTIALERT-036: TC-050
- FR-ANTIALERT-037: TC-051
- FR-ANTIALERT-038: TC-052
- FR-ANTIALERT-039: TC-053
- FR-ANTIALERT-040: TC-054
- FR-ANTIALERT-041: TC-054, TC-055
- FR-ANTIALERT-042: TC-065, TC-066
- FR-ANTIALERT-043: TC-067
- FR-ANTIALERT-044: TC-053, TC-056
- FR-ANTIALERT-045: TC-057
- FR-ANTIALERT-046: TC-058
- FR-ANTIALERT-047: TC-059
- FR-ANTIALERT-048: TC-060
- FR-ANTIALERT-049: TC-061
- FR-ANTIALERT-050: TC-062
- FR-ANTIALERT-051: TC-063, TC-064
- FR-ANTIALERT-052: TC-066, TC-067
- FR-ANTIALERT-053: TC-070
- FR-ANTIALERT-054: TC-071
- FR-ANTIALERT-055: TC-068
- FR-ANTIALERT-056: TC-069, TC-072
- FR-ANTIALERT-057: TC-034
- FR-ANTIALERT-058: TC-035
- FR-ANTIALERT-059: TC-036
- FR-ANTIALERT-060: TC-037, TC-038
- FR-ANTIALERT-061: TC-039
- FR-ANTIALERT-062: TC-040, TC-041
- FR-ANTIALERT-063: TC-042
- FR-ANTIALERT-064: TC-043
- FR-ANTIALERT-065: TC-044
- FR-ANTIALERT-066: TC-045
- FR-ANTIALERT-067: TC-046
- FR-ANTIALERT-068: TC-047
- FR-ANTIALERT-069: TC-073

UC-001: 001, 002, 008 · UC-002: 004–007, 009 · UC-003: 014–019 · UC-004: 023, 024, 030 · UC-005: 026–029 · UC-006: 013, 031, 049 · UC-007: 032, 033 · UC-008: 034, 035, 046, 047 · UC-009: 036–038 · UC-010: 039–042 · UC-011: 020–022, 043–045 · UC-012: 050, 051 · UC-013: 052, 053, 056–063 · UC-014: 054, 055 · UC-015: 064–067 · UC-016: 068–070, 072 · UC-017: 071.

# Test cases — #242 avisos del modo antirrobo (component `server`)

This is the `server` part of the test cases of #151 (`docs/changes/2026-12-26-2339-issue-151-122-avisar-por-sms-con-ubicacion-y-llam/testcases.md`). Its `TC-`, `FR-` and `UC-` IDs are kept. The locator and agent cases (TC-050 to TC-071, TC-072 for their sources, TC-073 for their READMEs) belong to the other components. Contract cases are new (TC-075 onwards), derived from `docs/specifications/anti-theft-alerts/contract.md`; each says "contract".

Levels: **U** unit, **I** integration (real routers in process, temporary SQLite), **B** browser (headless Chrome on the panel page, fake panel API), **D** documentation/static check.
In the tables `FR-nnn` and `UC-nnn` stand for `FR-ANTIALERT-nnn` and `UC-ANTIALERT-nnn`. All numbers are fake (`+34600000000`, `+33600000000`, `+34611111111`), all locations fake. Names are examples.

## Numbers (panel routes)

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-001 | FR-001, 004, 016 · UC-001 | I | Given a registered device with no numbers, when `GET /anti-theft/{device}/alert-numbers` on the panel, then `200` and body exactly `{"numbers":[]}`. | empty |
| TC-002 | FR-002, 011, 012, 016, 017 · UC-001 | I | When `PUT` `{"numbers":[{"name":"  Ejemplo A ","number":"600 000 000"},{"name":"Ejemplo B","number":"06 00 00 00 00"}]}`, then `200` with `[{"name":"Ejemplo A","number":"+34600000000"},{"name":"Ejemplo B","number":"+33600000000"}]` (inside `numbers`); a later `GET` returns the same. | name trimmed; only E.164 returned |
| TC-003 | FR-002, 011 · UC-001 | U | Number parser table. Accepted: `600 000 000`→`+34600000000`; `900.000.000`→`+34900000000`; `600-000-000`→`+34600000000`; `07 00 00 00 00`→`+33700000000`; `+34 600 000 000`→`+34600000000`; `0034 600000000`→`+34600000000`; `+33 6 00 00 00 00`→`+33600000000`; `0033 6 00 00 00 00`→`+33600000000`; `+33100000000`→`+33100000000`. Rejected: `500 000 000`, `+34500000000`, `60000000` (8 digits), `6000000000` (10 digits, no leading 0), `00 00 00 00 00`, `+330600000000`, `+49 30 000000`, `+44 7000 000000`, `60a 000 000`, `600 000 00#`, empty string, `+34`. | boundary digits 1/9/0/5, separators, letters |
| TC-004 | FR-011, 018 · UC-002 | I | Given stored list L, when `PUT` with a German number, an 8-digit number, or `abc` in position 2, then `400`, Spanish text that names position and typed value, and `GET` returns L unchanged. | each invalid form; list unchanged |
| TC-005 | FR-012, 018 · UC-002 | I | `PUT` with empty name, whitespace-only name, 51-character name → `400` naming position and name, list unchanged. 50-character and 1-character names → `200`. Two numbers with the same name → `200`. | boundary 1/50; duplicate names |
| TC-006 | FR-013, 018 · UC-002 | I | `PUT` with 5 distinct numbers → `200`; with 6 → `400` and list unchanged. | boundary 5/6 |
| TC-007 | FR-011, 014, 018 · UC-002 | I | `PUT` with `600 000 000` and `+34 600 000 000` → `400` "repetido"; with `0033 6 00 00 00 00` and `06 00 00 00 00` → `400`; `+34600000000` and `+33600000000` → `200`. List unchanged after each `400`. | same number in other forms |
| TC-008 | FR-015, 016, 017 · UC-001 | I | Save [A, B], then save [B, A]; `GET` returns B first. | reorder |
| TC-009 | FR-004, 017, 018 · UC-001, UC-002 | I | `PUT {"numbers":[]}` on a device with numbers → `200` `{"numbers":[]}` and later `GET` empty. Bodies `not json`, `{}`, `{"numbers":"x"}`, `{"numbers":[{"name":"A"}]}`, `{"numbers":[{"name":"A","number":"600000000","extra":1}]}` → `400`, list unchanged. | malformed, missing/extra fields |
| TC-010 | FR-001 · UC-001 | I | Two devices; `PUT` list on device 1; `GET` device 2 returns empty; a different `PUT` on device 2 leaves device 1's list intact. | isolation |
| TC-011 | FR-019 · UC-001 | I | `GET`/`PUT` alert-numbers and `GET alerts` for an unknown device → `404`, and no row nor command is created. With the database made failing (closed pool), `PUT` → `503` and the previous list is intact. | atomic replace |
| TC-012 | FR-020, 027, 028 · UC-001 | I | Each accepted `PUT` creates a `RELOAD_ANTI_THEFT` command; a second accepted `PUT` while the first is `pending` creates none; a rejected `PUT` creates none. After the device acks the first, a new `PUT` creates a new one. | no duplicate pending |
| TC-013 | FR-003, 025 · UC-006 | I | On the device API router, with and without fingerprint header: `PUT`/`GET /anti-theft/{device}/alert-numbers`, `GET /anti-theft/{device}/alerts` and `GET /anti-theft-mode/{device}` → `404`, and nothing changes. | with/without header |

## Event alerts

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-014 | FR-007, 021, 022 · UC-003 | I | Given numbers [A, B], when the panel activates, renews and deactivates, then `GET alerts` lists `ACTIVATED`, `RENEWED`, `DEACTIVATED` in `at` order, each with recipients A, B (names, numbers) and sms/call `{"status":"pending","at":null,"reason":null}`; each event created a `RELOAD_ANTI_THEFT` (after the device acked the previous one). | one alert per event |
| TC-015 | FR-007 · UC-003 | I | Activating with a current activation (`200`, no new event) adds no event, no recipients and no command. | repeated action |
| TC-016 | FR-007, 022 · UC-003 | I | Activation expires by itself (fake clock) → `EXPIRED` event with the then-current recipients and a `RELOAD_ANTI_THEFT`. Same for the `EXPIRED` registered at server start for an activation already past its end. | auto and startup expiry |
| TC-074 | FR-007, 021, 022 · UC-003 | I | Given numbers [A, B], when the device activates with `POST /anti-theft-status/{device}/activate` (`201`), then `GET alerts` lists one `ACTIVATED` with recipients A, B in `pending` and one `RELOAD_ANTI_THEFT` is created and delivered; an `ANTI_THEFT_CHANGED` in `pending` does not prevent it. A second activate (`200`) creates neither. | activation from the phone |
| TC-017 | FR-021 · UC-003 | I | Activate with [A]; save [B, C]; renew. `ACTIVATED` keeps recipient A only, `RENEWED` has B, C. | snapshot |
| TC-018 | FR-008 · UC-003 | I | With numbers configured, no panel or device route, header, query or body field skips alerts: every lifecycle request still registers its event with recipients (extra fields in the activate body, device API `POST` to the panel activation routes → `404`/unchanged). | no suppression |
| TC-019 | FR-009 · UC-003 | I | With the empty list, activate (`201`), renew, deactivate, expire: same codes and same six-field activation object as in `FR-ANTITHEFT`; the events have `recipients: []`. | empty list |
| TC-020 | FR-023, 024 · UC-011 | I | `GET /anti-theft/{device}/alerts` after results are posted returns exactly the documented shape: event keys `type`,`at`,`recipients`; recipient keys `name`,`number`,`sms`,`call`; status keys `status`,`at`,`reason`. Only the most recent activation (by `started_at`) is shown, current or closed; an older closed activation is not. | key sets; two activations |
| TC-021 | FR-023 · UC-011 | I | Device with no activations → `200` `{"activation_id":null,"events":[]}`. | empty |
| TC-022 | FR-024 · UC-011 | I | Statuses/reasons round-trip: sms `sent` (at set, reason null), `failed` with each of `no_service`, `radio_off`, `no_permission`, `error`; call `done`, `failed`, `not_sent_offline` (at null, reason null); `pending` has at/reason null. | every enum value |

## Device API

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-023 | FR-029, 030 · UC-004 | I | Device named "Móvil de ejemplo" with numbers [B, A], no activation: `GET /anti-theft-alerts/{device}` with fingerprint → `200` exactly keys `device_name`,`activation_id` (null),`active` (false),`ends_at` (null),`numbers`,`pending` (`[]`). | exact keys |
| TC-024 | FR-029, 030 · UC-004 | I | After activation with recipients: `active` true, `ends_at` equals `GET /anti-theft-status/{device}`'s `ends_at`, `pending` is `[{"activation_id":N,"type":"ACTIVATED","at":T}]`. After the first accepted result `pending` no longer has it, even if other recipients are still `pending`. Events with no recipients never appear in `pending`. Several events are listed by `at`. | partial results; ordering |
| TC-025 | FR-031, 035 · UC-004 | I | `GET` and `POST results` without header, with unknown fingerprint, and with another device's fingerprint → `401` byte-identical to the `POST /telemetry/{device}` case; the `GET` leaves last contact unchanged (compared before/after). | identity cases |
| TC-026 | FR-032, 033 · UC-005 | I | `POST results` with `sms` `sent` at T1 for A → `200`, event as in FR-023 with A's sms `sent`, call `pending`. Then `call` `done` for A only: sms stays `sent`. Repeating the same body leaves the same state. | partial update; idempotent |
| TC-027 | FR-032, 033 · UC-005 | I | Result with both `sms` `sent` and `call` `failed` `no_service` for B, with `at` per rule (`at` set for sent/done/failed). | combined |
| TC-028 | FR-034 · UC-005 | I | Result for `+34611111111` "Ejemplo Z" not among recipients → appended last in `recipients` with name received and `pending` for what it did not bring. | extra number |
| TC-029 | FR-032, 035 · UC-005 | I | `400` and nothing changed for: status `pending`, `sent` with `reason`, `failed` without valid reason, `done` for `sms`, `sent` for `call`, element with neither `sms` nor `call`, non-E.164 number, missing `type`, bad JSON. `404` for an event (activation_id/type/at) not in that device (also another device's event). `503` with failing DB and no partial write. | invalid bodies; cross-device |
| TC-030 | FR-027, 028 · UC-004 | I | `RELOAD_ANTI_THEFT` appears in `GET /commands/{device}` (as `RELOAD_LOCK_SCHEDULES` does) with exactly `id`,`type`,`status`,`created_at`; is sent over the websocket, acked, and follows FR-COMMAND/FR-WS rules (delivered once, ack marks it done). | representation |
| TC-031 | FR-025, 026 · UC-006 | I | Panel router: `GET /anti-theft-alerts/{device}` and `POST /anti-theft-alerts/{device}/results` → `404`. Device router: panel routes of TC-013 → `404`. | both directions |

## Lifecycle of data

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-032 | FR-005 · UC-007 | I | Device with numbers, events and results is deleted; numbers and results are gone from the database; `device add` with the same id gives `{"numbers":[]}` and `{"activation_id":null,"events":[]}`. Another device's numbers survive. | other device intact |
| TC-033 | FR-006 · UC-007 | I | Retention purge with old activations/events runs; numbers and alert results of the retained data are still present. | old data |

## Page and links

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-034 | FR-057 · UC-008 | I | Panel `GET /anti-theft-mode/{device}` → `200` HTML with title «Modo antirrobo» and the device id; same origin limits (headers/CSP) as `/map/{device}`; its assets are not served on the device API (`404`). | headers equal map page |
| TC-035 | FR-058 · UC-008 | B | Device list entry has a «Modo antirrobo» link to `/anti-theft-mode/{device}`; map page has it too; the page has «← Mapa» to `/map/{device}`. | link per entry |

## Browser: page (headless Chrome, fake panel API)

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-036 | FR-059 · UC-009 | B | Status active until today 11:20 shows «Activo hasta 11:20»; end on another day shows `dd/mm/aaaa hh:mm`; inactive shows «Inactivo». | today vs other day |
| TC-037 | FR-060 · UC-009 | B | Click «Activar»: all three buttons disabled while the request is held; afterwards state shows «Activo hasta …» and alerts are reloaded (request observed). Same for «Renovar», «Desactivar» («Inactivo»). | double click does one request |
| TC-038 | FR-060 · UC-009 | B | Server answers `409` to «Renovar» → «No hay activación vigente», state unchanged; `500`/network error → "no se pudo" message, state unchanged; buttons enabled again. | 409 vs other |
| TC-039 | FR-061 · UC-010 | B | Saved list shows rows in order with name and E.164. «Añadir número» adds an empty last row; with 5 rows it is disabled; «Quitar» removes; «Subir»/«Bajar» reorder (first «Subir» and last «Bajar» disabled); editing sends nothing until «Guardar números». Keyboard: rows and buttons reachable with Tab, activated with Enter/Space. | 0, 1, 5 rows; keyboard |
| TC-040 | FR-062 · UC-010 | B | «Guardar números» sends the `PUT` with page order; on `200` the list shows returned E.164 (`600 000 000` becomes `+34600000000`) and «Números guardados». | normalisation shown |
| TC-041 | FR-062 · UC-010 | B | `400` with text "repetido" → «No se guardaron los números:» plus that text, edited list kept; `503` → "no se pudieron guardar", edited list kept. | both rejections |
| TC-042 | FR-063 · UC-010 | B | Empty saved list shows «Sin números de aviso: los avisos del modo antirrobo no tienen destinatarios»; disappears after saving one number; reappears after saving empty. Removing rows without saving does not hide it. | not tied to edit state |
| TC-043 | FR-064 · UC-011 | B | Alerts show event labels «Activado», «Renovado», «Desactivado», «Terminado (1 hora sin renovar)» with HH:MM; per recipient name, number, SMS «enviado 10:05»/«pendiente»/«fallido: sin cobertura»/«no enviado: móvil sin datos», call «hecha 10:06»/«pendiente»/«fallida: modo avión»/«no hecha: móvil sin datos»; reasons «sin permiso», «error». | every text |
| TC-044 | FR-065 · UC-011 | B | Event with `recipients: []` shows «Sin destinatarios»; no activations shows «Sin activaciones del modo antirrobo». | empty states |
| TC-045 | FR-066 · UC-011 | B | Visible tab (fake timers): status and alerts requested every 10 s and updated without reload; a half-edited number row and focus survive the refresh. Hidden tab: no requests during 30 s; on becoming visible an immediate request. | hidden/visible |
| TC-046 | FR-067 · UC-008 | B | First load shows loading indicator. Failing numbers request shows "no se pudieron cargar los números" while status and alerts still render; same for status and alerts individually. A failing periodic poll keeps last data, shows "no se pudo actualizar", and clears after the next success. | partial failure |
| TC-047 | FR-068 · UC-008 | B | Unknown device (`404`) → page says the device does not exist; no buttons, numbers or alerts. | not found |

## End-to-end flow

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-048 | FR-016, 017, 021, 022, 023, 027, 029, 030, 033 · UC-001, 003, 004, 005, 011 | I | Feature path sections 1–3 on both routers in process: save [A,B], conflicting saves rejected, reorder, `active` false with pending empty; activate, `RELOAD_ANTI_THEFT`, device query shows `ACTIVATED` pending; results posted; panel shows exact states, times and `no_service`; device query no longer lists it; empty list then renew/deactivate give `RENEWED`/`DEACTIVATED` without recipients and an empty `pending`. | full flow |
| TC-049 | FR-025, 026, 031 · UC-006 | I | Feature path section 4: device-API call to panel numbers route `404`; panel call to device alerts route `404`; no-header device query `401`. | |

## Contract tests (provider side: the server answers the examples of `contract.md`)

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-075 | FR-029, 030, 031 · UC-004 | I contract | Route 1, first example. Given device "Móvil de ejemplo", numbers [Ejemplo A `+34600000000`, Ejemplo B `+33600000000`], activation vigente created at a fixed clock so `ends_at` is `activation start + 1 hour` and one `ACTIVATED` event: `GET` with the fingerprint → `200`, `Content-Type: application/json`, JSON equal to the example shape: exactly keys `device_name`,`activation_id`,`active`,`ends_at`,`numbers`,`pending`; `active` true; `numbers` in the given order with keys `name`,`number`; `pending` equal to `[{"activation_id":<id>,"type":"ACTIVATED","at":<event at>}]`, with integer values. | no extra field |
| TC-076 | FR-029, 030 · UC-004 | I contract | Route 1, second example (no activation, no numbers): body JSON exactly `{"device_name":"Móvil de ejemplo","activation_id":null,"active":false,"ends_at":null,"numbers":[],"pending":[]}`. | nulls |
| TC-077 | FR-031 · UC-004 | I contract | Route 1 and route 2 errors: no header, unknown fingerprint, another device's fingerprint, device deleted → `401` with body exactly `unauthorized\n`, byte-identical to `POST /telemetry/{device}`. | four causes |
| TC-078 | FR-029, 035 · UC-004 | I contract | Route 1 and route 2 with a valid identity and the database failing after identity is resolved (as the existing device-route tests inject it) → `503` with body exactly `database unavailable\n`, and nothing changed. | `503` body |
| TC-079 | FR-029 · UC-004 | I contract | Route 1 is read-only: before/after `GET`, last contact, commands, events, results are unchanged. A query string or body sent with the `GET` does not change the answer. | no side effect |
| TC-080 | FR-032, 033 · UC-005 | I contract | Route 2, request example verbatim (event `ACTIVATED`, ids replaced by the real activation id and event `at`; A with `sms` `sent`, B with `sms` `failed` `no_service` and `call` `done`) → `200`, `Content-Type: application/json`, body equal to the response example: keys `type`,`at`,`recipients`; A: sms `sent` at 1700000004000-like value, call `{"status":"pending","at":null,"reason":null}`; B: sms `failed`/`no_service`, call `done`. | exact response |
| TC-081 | FR-032, 035 · UC-005 | I contract | Route 2, offline example: `RENEWED` event with A `sms` and `call` `not_sent_offline` (`at` null, `reason` null) → `200`; the event leaves `pending` of route 1 although B (recipient) is still `pending`; the response shows B `pending`. | event leaves pending for good |
| TC-082 | FR-032, 033 · UC-005 | I contract | Status table matrix on route 2, one body per row. Accepted: `sms` `sent`+at≥0+reason null; `call` `done`+at+null; `sms` and `call` `failed` with each of the four reasons and at ≥ 0; `sms` and `call` `not_sent_offline` with null/null; `at` equal to 0. Rejected `400` body starting with `invalid result: `: `sms` `done`; `call` `sent`; `sent` with a reason; `done` with a reason; `failed` with reason null or `other`; `failed` with `at` null; `not_sent_offline` with an integer `at` or a reason; `pending` for `sms` and for `call`; negative `at`; `at` as string or float. State unchanged after each. | every table row |
| TC-083 | FR-032, 035 · UC-005 | I contract | Route 2 shape errors, each `400` with `invalid result: <cause>\n` and plain-text content, nothing changed: not JSON; array instead of object; missing `activation_id`, `type`, `at` or `results`; extra key at top level, in a result element, in a status object; wrongly typed `activation_id` (string), `results` (object); `type` `OTHER` or lowercase `activated`; empty `results`; 20 results → `200`, 21 → `400`; same `number` twice; name empty, whitespace-only, 51 characters (50 → `200`, stored trimmed); non-E.164 or German number; body of 64 KiB → accepted if valid, 64 KiB + 1 byte → `400`. | boundaries 20/21, 50/51, 64 KiB |
| TC-084 | FR-034, 035 · UC-005 | I contract | Route 2 semantics: a `number` that is a recipient keeps its registered name even if the request brings another; a later different result for the same number replaces the earlier (`failed` then `sent`); a number outside the recipients is appended last with the received name (trimmed); a rejected request with one valid and one invalid element changes neither (all or nothing); repeating a request leaves the same state. | replace; all or nothing |
| TC-085 | FR-035 · UC-005 | I contract | Route 2 `404` with body exactly `event not found\n` for a `(activation_id, type, at)` that does not exist, differs in only one of the three values, or belongs to another device; `404` precedes nothing changed. | each of three keys |
| TC-086 | FR-025, 026 · UC-006 | I contract | On the panel router, `GET /anti-theft-alerts/{device}` and `POST /anti-theft-alerts/{device}/results` → `404 Not Found`, with and without a fingerprint header and with a valid body. | listener split |
| TC-087 | FR-027, 028 · UC-004 | I contract | Command example: after an event, `GET /commands/{device}` contains an object equal to `{"id":N,"type":"RELOAD_ANTI_THEFT","status":"pending","created_at":T}` with exactly those four keys (no `reason`); after delivery over `/ws/{device}` status is `sent`; ack `{"id":N,"status":"ok"}` makes it `ok`, ack `error` makes it `error`. | exact keys; both acks |
| TC-088 | FR-020, 027, 028 · UC-004 | I contract | "Unless the device already has one in `pending`": two events (activate then renew) before any delivery create one `pending` command; a pending command already delivered (`sent`) does not count as pending and a new event creates another; the same for an accepted `PUT` of numbers. | pending vs sent |
| TC-089 | FR-030 · UC-004 | I contract | Ordering of `pending` in route 1: events with the same `at` are ordered by registration order; different `at` by `at`; after results for the earliest event it is gone and the rest keep order. `ends_at` is `null` and `active` false after `DEACTIVATED`, while the `DEACTIVATED` event is still in `pending`. | ties |

## Documentation

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-072 | FR-010, 056 · UC-016 | D | A scan of the server sources, tests and docs finds only example numbers (`+34600000000`, `+33600000000`, `+34611111111`, `600 000 000`...) and fake coordinates; no real-looking number outside the allowed list. | server files |
| TC-073 | FR-069 | D | `server/README.md` mentions each route with its listener, objects, number conversion, `RELOAD_ANTI_THEFT`, response codes; a test greps for these key phrases. | server part only |

## Coverage

Server `FR-ANTIALERT` IDs (all in this component's scope):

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
- FR-ANTIALERT-020: TC-012, TC-088
- FR-ANTIALERT-021: TC-014, TC-017, TC-074
- FR-ANTIALERT-022: TC-014, TC-016, TC-074
- FR-ANTIALERT-023: TC-020, TC-021
- FR-ANTIALERT-024: TC-020, TC-022
- FR-ANTIALERT-025: TC-013, TC-031, TC-086
- FR-ANTIALERT-026: TC-031, TC-086
- FR-ANTIALERT-027: TC-012, TC-030, TC-087, TC-088
- FR-ANTIALERT-028: TC-012, TC-030, TC-087, TC-088
- FR-ANTIALERT-029: TC-023, TC-024, TC-075, TC-076, TC-079
- FR-ANTIALERT-030: TC-023, TC-024, TC-075, TC-076, TC-089
- FR-ANTIALERT-031: TC-025, TC-049, TC-077
- FR-ANTIALERT-032: TC-026, TC-027, TC-029, TC-080, TC-082
- FR-ANTIALERT-033: TC-026, TC-027, TC-080, TC-082
- FR-ANTIALERT-034: TC-028, TC-084
- FR-ANTIALERT-035: TC-025, TC-029, TC-078, TC-081, TC-083, TC-085
- FR-ANTIALERT-056: TC-072 (server files)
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
- FR-ANTIALERT-069: TC-073 (server README)

Locator and agent requirements (FR-ANTIALERT-036 to 055) belong to the other components' sub-issues.

UC-ANTIALERT-001: TC-001, 002, 008 · UC-002: 004–007, 009 · UC-003: 014–019, 074 · UC-004: 023, 024, 030, 075–079, 087–089 · UC-005: 026–029, 080–085 · UC-006: 013, 031, 049, 086 · UC-007: 032, 033 · UC-008: 034, 035, 046, 047 · UC-009: 036–038 · UC-010: 039–042 · UC-011: 020–022, 043–045.

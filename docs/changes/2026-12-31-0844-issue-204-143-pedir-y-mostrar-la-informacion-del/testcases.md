# Test cases — #204 información del device en el modo antirrobo

Levels: **INT** = integration (routers in process, real temporary SQLite, real handlers; server clock controlled by the
test where time matters); **BR** = end-to-end in headless Chrome against the panel page; **DOC** = test that reads
`server/README.md`/the repo. Unit level is not needed: every behaviour is observable through HTTP.
All values are obviously fake (device `dev-example`, IMEI `000000000000000`, ICCID `8900000000000000000`, number
`+15555550101`, operator `Operador de ejemplo`, fingerprint examples). Expected values are literals.

Notation: "mode active" = a current anti-theft activation exists (FR-ANTITHEFT-032). `P` = panel listener, `D` = device
listener.

## A. Object shapes and stored data

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-001 | FR-DEVINFO-001, FR-DEVINFO-004, UC-DEVINFO-001 | INT | Given mode inactive, clock = 1700000000000. When the panel activates (P, `201`). Then `GET /anti-theft/dev-example/device-info` returns `request` with exactly the keys `id,status,requested_by,requested_at,ended_at` = `{status:"pending", requested_by:"server", requested_at:1700000000000, ended_at:null}`. | Key set compared exactly (no extra field). |
| TC-002 | FR-DEVINFO-002, FR-DEVINFO-003, FR-DEVINFO-016, UC-DEVINFO-004 | INT | Given a pending request R. When the device replies with the full example body (battery 57/true, mobile/4G, operator, SIM inserted, ICCID `8900000000000000000`, number `+15555550101`, IMEI `000000000000000`). Then `201` and the body has exactly the keys `id,request_id,activation_id,received_at,battery,network,operator,sim,imei`; `request_id`=R.id, `activation_id`=the current activation id, `received_at`=clock; ICCID, number and IMEI equal the sent strings character for character; `GET .../device-info` shows `request.status` `answered`, `ended_at` = `received_at`. | Full-length values not masked or truncated; `battery`/`network`/`sim` objects have all their fields. |
| TC-003 | FR-DEVINFO-002, FR-DEVINFO-016, UC-DEVINFO-004 | INT | Given a pending request. When the device replies with only `{"request_id":R}`. Then `201`; `battery={level:null,charging:null}`, `network={type:null,generation:null}`, `operator:null`, `sim={inserted:null,iccid:null,number:null}`, `imei:null`. | Missing objects, missing fields. |
| TC-004 | FR-DEVINFO-002, FR-DEVINFO-016 | INT | When the device replies with `"battery":null,"network":null,"sim":null,"operator":null,"imei":null` and `battery.level:0`. Then `201`, all-null objects as in TC-003; and with `{"battery":{"level":0,"charging":false}}` the stored level is `0` (not null). | Explicit `null` ≡ missing; boundary 0. |
| TC-005 | FR-DEVINFO-016, FR-DEVINFO-019 | INT | Replies with unknown extra fields (`"foo":1`, `"battery":{"temp":30}`). Then `201` and the reply has no such fields. | Unknown fields ignored. |

## B. Requesting at activation

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-006 | FR-DEVINFO-004, FR-DEVINFO-013, UC-DEVINFO-001 | INT | Given no activation and no commands. When the panel activates (`201`). Then `GET /commands/dev-example` (D, with fingerprint) lists exactly one `REQUEST_DEVICE_INFO` with keys `id,type,request_id,status,created_at`, `status:"pending"`, `request_id` = the request id; the usual activation commands (FR-ANTITHEFT-044, FR-ANTIALERT-022) are also listed and no other new one. | Exactly one command. |
| TC-007 | FR-DEVINFO-004, UC-DEVINFO-001 | INT | When the device itself activates the mode (FR-ANTITHEFT-043 route, `201`). Then a `pending` request with `requested_by:"server"` and one `REQUEST_DEVICE_INFO` exist. | Activation from the device. |
| TC-008 | FR-DEVINFO-004, FR-DEVINFO-010, UC-DEVINFO-001 | INT | Given a request already `pending` (created by the panel earlier, mode then deactivated). When the mode is activated again (`201`, new activation). Then no new request and no new `REQUEST_DEVICE_INFO`; `request.id` unchanged, `requested_by` still `panel`. | Pending from before the activation; pending from panel. |
| TC-009 | FR-DEVINFO-004 | INT | Given the previous request is `answered` (or `error`). When the mode is activated again (`201`). Then a new request with a higher `id`, `server`, `pending`, and one new command. | Re-activation after answered/error. |
| TC-010 | FR-DEVINFO-005, UC-DEVINFO-001 | INT | Given mode active with request answered. When: (a) activation attempted again (`200` with the current one, from panel and from device FR-ANTITHEFT-033), (b) renew, (c) deactivate, (d) the activation expires by the clock, (e) rejected requests (invalid duration `400`, unknown device `404`, bad identity `401`), (f) all GET queries. Then after each, the request count is unchanged (`request.id` same) and no new `REQUEST_DEVICE_INFO` exists. | One assertion per operation. |
| TC-011 | FR-DEVINFO-006, FR-DEVINFO-030, UC-DEVINFO-001 | INT | Given the database is made to fail when inserting the request/command (e.g. table dropped/trigger abort in the temporary DB). When the panel activates. Then `503`; afterwards (DB restored) there is no activation, no request, no `REQUEST_DEVICE_INFO`. Repeated with the failure on the command insert only. | Fail at each of the two later writes; nothing half-saved. |

## C. Requesting from the panel

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-012 | FR-DEVINFO-007, FR-DEVINFO-013, UC-DEVINFO-002 | INT | Given mode active and the current request `answered`. When `POST /anti-theft/dev-example/device-info/request` (P, no body). Then `201` with `{status:"pending", requested_by:"panel", requested_at:clock, ended_at:null}` and a new `id`; the device lists one new `REQUEST_DEVICE_INFO` with that `request_id`. | Starting from no request, `answered`, `error`; body ignored (send junk JSON body and an empty body, same result). |
| TC-013 | FR-DEVINFO-007, FR-DEVINFO-008, UC-DEVINFO-002 | INT | Given mode active and a `pending` request. When requesting again twice. Then both `200`, same `id`, same fields; the commands list still has one `REQUEST_DEVICE_INFO` for it. | Repeat; pending created by `server` or by `panel`. |
| TC-014 | FR-DEVINFO-007, FR-DEVINFO-026 | INT | Given mode active with request in `error`. When requesting. Then `201`, new request `pending`. | Retry after error. |
| TC-015 | FR-DEVINFO-007, FR-DEVINFO-009, UC-DEVINFO-002 | INT | The header is irrelevant: request with no header, with the device's fingerprint, with an unknown fingerprint, and for a revoked device with mode active. Then the same `201`/`200` outcome in each. | Revoked device; header ignored. |
| TC-016 | FR-DEVINFO-009, UC-DEVINFO-002 | INT | Given never activated; deactivated; and ended by expiry (clock past `ends_at`). When requesting. Then `409` with a text saying the anti-theft mode is not active; request, command and last information unchanged. | Three inactive variants; exactly at `ends_at` boundary per FR-ANTITHEFT-032 → `409`. |
| TC-017 | FR-DEVINFO-008, FR-DEVINFO-009 | INT | Given a request `pending` and the mode inactive. When requesting. Then `409` (not `200`); nothing changes. | Check precedence. |
| TC-018 | FR-DEVINFO-010, UC-DEVINFO-002 | INT | Given mode active and no pending request. When 10 requests are sent concurrently (all from the panel). Then exactly one `201`, nine `200`, all with the same request `id`; one `REQUEST_DEVICE_INFO` in the command list. | Concurrency. |
| TC-019 | FR-DEVINFO-010, UC-DEVINFO-001 | INT | Given mode inactive. When an activation (`201`) and panel requests happen concurrently (the activation wins the mode check). Then at most one `pending` request, one `REQUEST_DEVICE_INFO` created, and every `200`/`201` returns the same request `id`; requests arriving before the activation commits get `409`. | Activation × request race (repeat the race several times). |

## D. The pending request and the command

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-020 | FR-DEVINFO-011, FR-DEVINFO-012, UC-DEVINFO-003 | INT | Given mode active and a `pending` request. When the mode is deactivated, then the clock advances 3 hours. Then `GET .../device-info` still shows `pending` with `ended_at:null`; the command is still `pending` and is delivered by `GET /commands/dev-example`. | Deactivation; expiry by clock instead; 3 h and 30 days. |
| TC-021 | FR-DEVINFO-011, UC-DEVINFO-003 | INT | Given a `pending` request and command, the server is restarted over the same database file. Then request and command are still `pending` and the command is delivered. | Restart. |
| TC-022 | FR-DEVINFO-012 | INT | Given a pending request, the activation expires and the expiry job runs. Then the request and the command are byte-identical to before (same status, `ended_at`). | Expiry job. |
| TC-023 | FR-DEVINFO-013, FR-DEVINFO-014, UC-DEVINFO-003 | INT | Given the command connection (WebSocket) of the device open. When the panel requests information. Then the device receives the command by the socket in under 1 s with exactly `id,type,request_id,status,created_at`; the device acks `ok` by the socket and the ack response has the same key set; the request stays `pending`. | Socket delivery; key set of the ack response. |
| TC-024 | FR-DEVINFO-014, UC-DEVINFO-003 | INT | Given no connection. When the request is created and later the device opens the socket (and in another case calls `GET /commands/dev-example`). Then the command is delivered on open / in the list, `pending`; delivering it does not change the request (`pending`, `ended_at:null`). Ack by HTTP `ok` → command acked, request still `pending`. | Delivery by both routes; ack by HTTP; repeated ack follows FR-COMMAND-015..019 rules. |
| TC-025 | FR-DEVINFO-015 | INT | Given a pending `REQUEST_DEVICE_INFO` and other commands (force update, `UPDATE_CALL_POLICY`, `LOCK`, `SOUND_ALARM`, `STOP_ALARM`, `RELOAD_ANTI_THEFT`, `ANTI_THEFT_CHANGED`). When each of those is created or acked. Then it does not coalesce with or supersede the info command and vice-versa; a pending info command for another device never shows in this device's list. | Cross-type independence; other device. |

## E. Device reply (device API)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-026 | FR-DEVINFO-016, FR-DEVINFO-023, UC-DEVINFO-004 | INT | Given a pending request, with the device's last contact, status and telemetry samples/fixes recorded before. When the device replies. Then `201`; afterwards last contact, device status and the number of samples and fixes are exactly as before. | Time later than last contact. |
| TC-027 | FR-DEVINFO-016, UC-DEVINFO-004 | INT | Given a pending request whose command was never delivered. When the device replies. Then `201`, request `answered`; the command never appears in `GET /commands/dev-example`, and its ack (by HTTP) answers `404`. | Reply before delivery. |
| TC-028 | FR-DEVINFO-016 | INT | Given the command was delivered but not acked. When the device replies. Then `201`; the later ack follows FR-COMMAND rules and does not change the request. | Delivered, unacked. |
| TC-029 | FR-DEVINFO-017, UC-DEVINFO-004 | INT | Given a pending request created with the mode active; mode deactivated; clock +3 h. When the device replies. Then `201` with `activation_id:null`, `received_at` = created + 3 h; `GET .../device-info` returns it as `reply`. | Also with an expired activation; also a reply while a different (newer) activation is current gets that activation's id. |
| TC-030 | FR-DEVINFO-018, UC-DEVINFO-004 | INT | Given an answered request. When the device repeats the reply with other data (battery 10). Then `200` and the body is the first stored reply (battery 57, same `id`, same `received_at`); `GET .../replies` still lists one. | Retry; different body. |
| TC-031 | FR-DEVINFO-018, UC-DEVINFO-005 | INT | Given a request in `error`. When the device replies. Then `409`; request stays `error`, no reply stored. | Error state. |
| TC-032 | FR-DEVINFO-019, UC-DEVINFO-004 | INT | Table of invalid bodies each answering `400` and changing nothing: not JSON; JSON array; `null`; string; no `request_id`; `request_id` 0, -1, 1.5, `"9"`, `null`; `battery.level` 101, -1, `"57"`, 57.5; `charging` `"yes"`; `network.type` `"ethernet"`; `generation` `"6G"`, `"4g"`; `generation` `"4G"` with `type` `"wifi"`, `null`, or missing; `operator` `""`, 65 chars, `5`; `iccid` `""`, 33 chars; `number` 33 chars; `imei` `""`, 33 chars; `inserted:false` with `iccid` set, and with `number` set. Then request still `pending`, no reply stored. | Boundaries: level 0 and 100 → `201`; operator of 64 and 1 chars → `201`; iccid/number/imei of 32 chars → `201`; `inserted:false` with `iccid:null` → `201`; `generation` omitted with `type:"wifi"` → `201`. |
| TC-033 | FR-DEVINFO-020, UC-DEVINFO-004 | INT | A `request_id` that does not exist, and one that belongs to another device (device B's pending request, replied by device A with A's fingerprint). Then both `404` with byte-identical bodies; B's request still `pending`. | Identical bodies. |
| TC-034 | FR-DEVINFO-020 | INT | Invalid body with a non-existent `request_id` (e.g. level 101, id 99999). Then `400`, not `404`. | Validation order. |
| TC-035 | FR-DEVINFO-020 | INT | Without fingerprint header; unknown fingerprint; fingerprint of another device; `{device}` not existing; revoked device; each also with an invalid body. Then `401`, status and body identical to those of `POST /telemetry/{device}` in the same cases; nothing changes. | `401` takes precedence over `400`/`404`. |

## F. Ack of the command

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-036 | FR-DEVINFO-021, UC-DEVINFO-005 | INT | Given a pending request and its delivered command. When the device acks it `error` (HTTP) at clock T. Then request `error`, `ended_at:T`, last information unchanged; with mode active, a panel request answers `201` with a new request. | Ack by the socket too. |
| TC-037 | FR-DEVINFO-021, UC-DEVINFO-003 | INT | Given a pending request; the device acks `ok`. Then the request is `pending`, `ended_at:null`; a later reply gives `answered`. | Ok ack. |
| TC-038 | FR-DEVINFO-021, UC-DEVINFO-005 | INT | Given an `answered` request and (separately) an `error` request, the command still `pending`/delivered cannot be (answered voids it) → use: request A answered then another request B error-acked; then a late repeat ack of A's command. Then the ack follows the command rules (`404` for voided command) and A stays `answered`, B stays `error`. | Late ack doesn't revive or change the request. |

## G. Things it does not do

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-039 | FR-DEVINFO-022, UC-DEVINFO-002 | INT | Given mode active with number of notices, events, SMS/call jobs and commands counted. When the panel requests and the device replies (and an error ack on another request). Then the only difference is the new request, the `REQUEST_DEVICE_INFO` command and the reply: no `RELOAD_ANTI_THEFT`, no `ANTI_THEFT_CHANGED`, no mode event in the activation history/events, no anti-theft notice. At activation the commands are exactly the usual ones plus one `REQUEST_DEVICE_INFO`. | Count by type. |
| TC-040 | FR-DEVINFO-023 | INT | See TC-026; additionally the device-state panel route (FR-STATUS) answers the same JSON before and after the reply. | Status JSON equal. |

## H. Queries (panel)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-041 | FR-DEVINFO-024, UC-DEVINFO-006 | INT | Given a freshly added device. When `GET /anti-theft/dev-example/device-info`. Then `200` and `{"request":null,"reply":null}`. | Empty. |
| TC-042 | FR-DEVINFO-024, FR-DEVINFO-026, UC-DEVINFO-006 | INT | Given requests R1 (answered at T1), R2 (pending). Then `request` = R2, `reply` = R1's reply. With two requests with the same `requested_at` (clock frozen, R1 error, R2 new) the one with the higher `id` is current. Replies: with equal `received_at` the higher `id` is last. | Tie-breaks by `id`; reply of an old activation or `null` activation is still last. |
| TC-043 | FR-DEVINFO-025, UC-DEVINFO-006 | INT | Given three replies at T1<T2<T3 (the first in activation A1, second in A2, third with `null`). When `GET .../device-info/replies`. Then `200` and `replies` ids in order [third, second, first] with `activation_id` [null, A2, A1]. Two replies at the same time → higher `id` first. No replies → `{"replies":[]}`. | Empty; ties. |
| TC-044 | FR-DEVINFO-026, UC-DEVINFO-006 | INT | After each of: panel request, activation, device reply, error ack, ok ack, void by reply — the query result equals the response body that operation returned (e.g. `201` body ≡ `request` in the query). | Consistency after each effect. |
| TC-045 | FR-DEVINFO-024, FR-DEVINFO-025 | INT | The GET routes called with any header (none, a fingerprint, junk) answer the same and change nothing (request count, replies count, last contact). | Header ignored. |
| TC-046 | FR-DEVINFO-027, UC-DEVINFO-006 | INT | With requests and replies existing, `GET /anti-theft/dev-example` and its `history` activation objects have exactly their six fields. | Key sets compared exactly. |

## I. Devices, errors and listeners

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-047 | FR-DEVINFO-028, UC-DEVINFO-002, UC-DEVINFO-006 | INT | For `no-such-device`: the three panel routes answer `404`; the device table, requests, commands stay empty. | Each route; POST creates nothing. |
| TC-048 | FR-DEVINFO-029 | INT | Devices A and B both with mode active. Request, reply and error-ack on A. Then B's `device-info`, replies and commands are unchanged; and a request on B yields a distinct `id`. | Isolation. |
| TC-049 | FR-DEVINFO-030, UC-DEVINFO-002, UC-DEVINFO-004, UC-DEVINFO-005 | INT | With the DB made to fail (a) while creating the request/command for the panel request, (b) while storing the reply, (c) while marking the request answered, (d) while the error ack updates the command or request. Then each route answers `503` and, once the DB is restored: no request without its command; no reply stored with the request still `pending`; no request `answered` without a reply; the command and request statuses are the ones from before. Queries (`GET`) under failure also `503`. | One failure injection per write step. |
| TC-050 | FR-DEVINFO-031, UC-DEVINFO-008 | INT | On the device router (D) `POST /anti-theft/dev-example/device-info/request`, `GET .../device-info`, `GET .../device-info/replies`, with and without the fingerprint header. Then `404` each and nothing is created or changed. | With/without header; mode active. |
| TC-051 | FR-DEVINFO-032, UC-DEVINFO-008 | INT | On the panel router (P) `POST /device-info/dev-example/replies` with a valid body, with and without the header. Then `404`; the request stays `pending`, no reply. | With/without header. |
| TC-052 | FR-DEVINFO-033, UC-DEVINFO-009 | INT | Given a device with requests (pending, answered, error), replies (with and without activation). When the device is deleted (device deletion route/`device delete`) and `device add` is run again with the same id. Then `GET .../device-info` = `{"request":null,"reply":null}`, `GET .../replies` = `{"replies":[]}`, no `REQUEST_DEVICE_INFO` in its commands; another device's requests remain. | Other device unaffected; also a pending request, deleted. |
| TC-053 | FR-DEVINFO-033, UC-DEVINFO-009 | INT | Given a reply received 400 days ago and a pending request 400 days old by the test clock. When the retention purge runs. Then both are still there, queries unchanged. | Purge. |

## J. Panel page (browser)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-054 | FR-DEVINFO-034, UC-DEVINFO-007 | BR | Given an active mode, open `/anti-theft-mode/dev-example`. Then the block «Información del device» is visible with the button «Pedir información». After deactivating from the page, the block is visible and the button is absent. A page opened with the mode inactive never shows the button. | Active/inactive. |
| TC-055 | FR-DEVINFO-035, UC-DEVINFO-007 | BR | Page text shows: «Información: sin pedir» with no request; «Información: pendiente» with a pending one; «Información: recibida» after answered; «Información: el device no pudo darla» after the error ack. | Four states; also with the mode inactive. |
| TC-056 | FR-DEVINFO-036, UC-DEVINFO-007 | BR | Given no reply: «Sin información recibida». Given a reply at a known time with the example full data: lines «Recibida el dd/mm/aaaa a las hh:mm:ss» (browser time zone fixed by the test, e.g. UTC), «Batería: 57 %», «Cargando: sí», «Red: datos móviles», «Tipo de red: 4G», «Operador: Operador de ejemplo», «SIM: insertada», «ICCID: 8900000000000000000», «Número: +15555550101», «IMEI: 000000000000000». Then with wifi/charging false/SIM not inserted: «Red: wifi», «Cargando: no», «SIM: no insertada». Also shown while the current request is pending or error. | Complete IMEI/ICCID. |
| TC-057 | FR-DEVINFO-036, UC-DEVINFO-007 | BR | A reply with every datum `null` shows «Batería: no disponible», «Cargando: no disponible», «Red: no disponible», «Tipo de red: no disponible», «Operador: no disponible», «SIM: no disponible», «ICCID: no disponible», «Número: no disponible», «IMEI: no disponible»; a reply with only the ICCID missing shows «ICCID: no disponible» and the rest as sent. | Level 0 shows «Batería: 0 %». |
| TC-058 | FR-DEVINFO-036, UC-DEVINFO-007 | BR | A reply with `operator` = `<b>x</b><script>window.__x=1</script>` is shown literally as that text; no `<b>` element in the block and `window.__x` undefined. | Text, not HTML. |
| TC-059 | FR-DEVINFO-037, UC-DEVINFO-007 | BR | Clicking «Pedir información» (with the server delaying the response): the button is disabled meanwhile; after `201` the page shows «Información: pendiente» and the previous information with its date; a second click gives `200` and the same state. With the mode ended by another actor, the `409` text (the anti-theft mode is not active) is displayed and the state shown is unchanged; with the route forced to `503` the page shows «No se pudo pedir la información» and the state shown is unchanged. | Double click while waiting sends one request; keyboard (Tab to the button + Enter) works; narrow viewport (360 px wide) shows the block without horizontal scroll. |
| TC-060 | FR-DEVINFO-038, UC-DEVINFO-007 | BR | With the tab visible and the clock accelerated/10 s elapsed, a reply sent by the simulated device appears in the block without reloading; after activating from the page «Información: pendiente» shows (the request created on activation); after renewing the block is as before; after deactivating the button disappears and the last information remains. A hidden tab does not poll (FR-ANTIALERT-066). | Poll timing. |
| TC-061 | FR-DEVINFO-038, UC-DEVINFO-007 | BR | With `GET .../device-info` forced to fail (`503`), the page says it could not load the device information, and the rest (mode state, history, buttons) still works; it recovers on the next successful poll. | Isolated failure (FR-ANTIALERT-067). |

## K. Flows, documentation and examples

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-062 | FR-DEVINFO-004, FR-DEVINFO-007, FR-DEVINFO-008, FR-DEVINFO-016, FR-DEVINFO-018, FR-DEVINFO-024, FR-DEVINFO-025, UC-DEVINFO-001, UC-DEVINFO-002, UC-DEVINFO-003, UC-DEVINFO-004, UC-DEVINFO-006 | INT | Feature path 1–2: activate → request `pending/server` and one command with its `request_id` → device replies → `request.answered`, `reply` with full data; panel «Pedir información» → `201`, then `200` same id; device replies without ICCID with wifi → ICCID `null`; repeat → same reply; `replies` has two in order newest first, the second's `received_at` later than the first's. | Flow, no mocks. |
| TC-063 | FR-DEVINFO-011, FR-DEVINFO-012, FR-DEVINFO-017, FR-DEVINFO-025, UC-DEVINFO-003, UC-DEVINFO-004, UC-DEVINFO-006 | INT | Feature path 3: pending request, deactivate, +3 h, reply → `activation_id:null`, last information; `replies` shows [null, A, A] with A the deactivated activation. | Flow with clock. |
| TC-064 | FR-DEVINFO-009, FR-DEVINFO-020, FR-DEVINFO-031, FR-DEVINFO-032, UC-DEVINFO-008 | INT | Feature path 4: inactive → `409`; no header → `401`; non-existent id → `404`; level 101 → `400`; routes on the wrong listener → `404`. | Flow of rejections. |
| TC-065 | FR-DEVINFO-034, FR-DEVINFO-035, FR-DEVINFO-036, FR-DEVINFO-037, FR-DEVINFO-038, UC-DEVINFO-007 | BR | End-to-end user flow: log in, activate the mode on the page → «Información: pendiente»; simulated device replies → data with date and time; click «Pedir información» → «pendiente» with the old data still shown; device replies → new data, newer time; deactivate → button gone, data remain. | Full flow. |
| TC-066 | FR-DEVINFO-039 | DOC | `server/README.md` mentions: request creation (activation and button), no expiry, no duplicate while pending, states `pending/answered/error`, `REQUEST_DEVICE_INFO` with `request_id`, `POST /device-info/{device}/replies` with its fields and rules, `activation_id` (mode history or general), the three panel routes and their listener, no SMS/call, and the codes `200, 201, 400, 401, 404, 409, 503` with a cause each. | Each route and code present. |
| TC-067 | FR-DEVINFO-040 | DOC | Every new test and doc value for IMEI, ICCID, numbers and fingerprints is an obvious example (IMEI `000000000000000`, ICCID `8900000000000000000`, number `+1555555xxxx`); a scan of the diff finds no 15-digit IMEI different from the example nor real-looking fingerprints. | Scan. |

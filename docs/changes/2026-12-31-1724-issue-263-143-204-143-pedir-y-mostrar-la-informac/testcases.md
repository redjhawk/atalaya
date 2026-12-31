# Test cases — #263 (server part of #204): device information in anti-theft mode

This change is the `server` part of #204. All behaviour of #204 is server behaviour (panel routes, device route, command,
panel page), so the catalogue of `docs/changes/2026-12-31-0844-issue-204-143-pedir-y-mostrar-la-informacion-del/testcases.md`
(TC-001..TC-067) applies in full and keeps its IDs. Sections A–K below restate those cases for this component; section L
adds the contract tests (TC-068..TC-077), derived from the examples of `docs/specifications/device-info/contract.md`.

Levels: **INT** = integration (routers in process, real temporary SQLite, real handlers; clock controlled by the test where
time matters); **BR** = end-to-end in headless Chrome against the panel page; **DOC** = reads `server/README.md`/the repo.
Unit level is not needed: every behaviour is observable through HTTP.
Values are obviously fake (device `dev-example`, IMEI `000000000000000`, ICCID `8900000000000000000`, number
`+15555550101`, operator `Operador de ejemplo`, fingerprints `fp-a`/`fp-b`). Expected values are literals.
"mode active" = a current anti-theft activation exists (FR-ANTITHEFT-032). `P` = panel listener, `D` = device listener.

## A. Object shapes and stored data

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-001 | FR-DEVINFO-001, FR-DEVINFO-004, UC-DEVINFO-001 | INT | Given mode inactive, clock = 1700000000000. When the panel activates (P, `201`). Then `GET /anti-theft/dev-example/device-info` returns `request` with exactly the keys `id,status,requested_by,requested_at,ended_at` = `{status:"pending", requested_by:"server", requested_at:1700000000000, ended_at:null}`. | Key set compared exactly. |
| TC-002 | FR-DEVINFO-002, FR-DEVINFO-003, FR-DEVINFO-016, UC-DEVINFO-004 | INT | Given a pending request R. When the device replies with the full example body (battery 57/true, mobile/4G, operator, SIM inserted, ICCID `8900000000000000000`, number `+15555550101`, IMEI `000000000000000`). Then `201`, body keys exactly `id,request_id,activation_id,received_at,battery,network,operator,sim,imei`; `request_id`=R.id, `activation_id`=current activation id, `received_at`=clock; ICCID, number, IMEI equal the sent strings; `GET .../device-info` shows `request.status` `answered`, `ended_at` = `received_at`. | Full-length values not masked or truncated. |
| TC-003 | FR-DEVINFO-002, FR-DEVINFO-016, UC-DEVINFO-004 | INT | When the device replies with only `{"request_id":R}`. Then `201`; `battery={level:null,charging:null}`, `network={type:null,generation:null}`, `operator:null`, `sim={inserted:null,iccid:null,number:null}`, `imei:null`. | Missing objects/fields. |
| TC-004 | FR-DEVINFO-002, FR-DEVINFO-016 | INT | Reply with `"battery":null,"network":null,"sim":null,"operator":null,"imei":null`: `201`, all-null objects as TC-003; reply with `{"battery":{"level":0,"charging":false}}` stores level `0` (not null). | Explicit `null` ≡ missing; boundary 0. |
| TC-005 | FR-DEVINFO-016, FR-DEVINFO-019 | INT | Reply with unknown fields (`"foo":1`, `"battery":{"temp":30}`). Then `201` and the reply has no such fields. | Unknown fields ignored. |

## B. Requesting at activation

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-006 | FR-DEVINFO-004, FR-DEVINFO-013, UC-DEVINFO-001 | INT | Given no activation, no commands. When the panel activates (`201`). Then `GET /commands/dev-example` (D, fingerprint) lists exactly one `REQUEST_DEVICE_INFO` with keys `id,type,request_id,status,created_at`, `status:"pending"`, `request_id` = request id; the usual activation commands (FR-ANTITHEFT-044, FR-ANTIALERT-022) are also listed, no other new one. | Exactly one command. |
| TC-007 | FR-DEVINFO-004, UC-DEVINFO-001 | INT | When the device itself activates the mode (FR-ANTITHEFT-043 route, `201`). Then a `pending` request with `requested_by:"server"` and one `REQUEST_DEVICE_INFO` exist. | Activation from the device. |
| TC-008 | FR-DEVINFO-004, FR-DEVINFO-010, UC-DEVINFO-001 | INT | Given a request already `pending` (created by the panel, mode then deactivated). When the mode is activated again (`201`). Then no new request/command; `request.id` unchanged, `requested_by` still `panel`. | Pending from before; from panel. |
| TC-009 | FR-DEVINFO-004 | INT | Given the previous request `answered` (or `error`). When the mode is activated again (`201`). Then a new request with a higher `id`, `server`, `pending`, and one new command. | Re-activation after answered/error. |
| TC-010 | FR-DEVINFO-005, UC-DEVINFO-001 | INT | Given mode active with request answered. When: (a) activation attempted again (`200`, from panel and device FR-ANTITHEFT-033), (b) renew, (c) deactivate, (d) expiry by clock, (e) rejected requests (invalid duration `400`, unknown device `404`, bad identity `401`), (f) all GET queries. Then after each, `request.id` is the same and no new `REQUEST_DEVICE_INFO` exists. | One assertion per operation. |
| TC-011 | FR-DEVINFO-006, FR-DEVINFO-030, UC-DEVINFO-001 | INT | Given the DB fails when inserting the request (then, separately, the command). When the panel activates. Then `503`; after the DB is restored there is no activation, no request, no `REQUEST_DEVICE_INFO`. | Failure at each later write; nothing half-saved. |

## C. Requesting from the panel

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-012 | FR-DEVINFO-007, FR-DEVINFO-013, UC-DEVINFO-002 | INT | Given mode active and current request `answered`. When `POST /anti-theft/dev-example/device-info/request` (P, no body). Then `201` `{status:"pending", requested_by:"panel", requested_at:clock, ended_at:null}` with a new `id`; the device lists one new `REQUEST_DEVICE_INFO` with that `request_id`. | From no request, `answered`, `error`; body ignored (junk JSON and empty give the same). |
| TC-013 | FR-DEVINFO-007, FR-DEVINFO-008, UC-DEVINFO-002 | INT | Given mode active and a `pending` request. When requesting twice more. Then both `200`, same `id`/fields; one `REQUEST_DEVICE_INFO` for it in the list. | Repeat; pending by `server` or `panel`. |
| TC-014 | FR-DEVINFO-007, FR-DEVINFO-026 | INT | Given mode active with request in `error`. When requesting. Then `201`, new request `pending`. | Retry after error. |
| TC-015 | FR-DEVINFO-007, FR-DEVINFO-009, UC-DEVINFO-002 | INT | Request with no header, with the device's fingerprint, with an unknown fingerprint, and for a revoked device with mode active. Then the same `201`/`200` outcome each. | Header irrelevant; revoked device. |
| TC-016 | FR-DEVINFO-009, UC-DEVINFO-002 | INT | Given never activated; deactivated; ended by expiry. When requesting. Then `409` with text saying the anti-theft mode is not active; request, command, last information unchanged. | Three variants; exactly at `ends_at` → `409`. |
| TC-017 | FR-DEVINFO-008, FR-DEVINFO-009 | INT | Given a request `pending` and mode inactive. When requesting. Then `409` (not `200`); nothing changes. | Check precedence. |
| TC-018 | FR-DEVINFO-010, UC-DEVINFO-002 | INT | Given mode active and no pending request. When 10 requests are sent concurrently. Then exactly one `201`, nine `200`, same request `id`; one `REQUEST_DEVICE_INFO` in the list. | Concurrency. |
| TC-019 | FR-DEVINFO-010, UC-DEVINFO-001 | INT | Given mode inactive. When an activation (`201`) and panel requests race. Then at most one `pending` request and one `REQUEST_DEVICE_INFO`; every `200`/`201` returns the same `id`; requests before the activation commits get `409`. | Race repeated several times. |

## D. The pending request and the command

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-020 | FR-DEVINFO-011, FR-DEVINFO-012, UC-DEVINFO-003 | INT | Given mode active and a `pending` request. When the mode is deactivated and the clock advances 3 h. Then `GET .../device-info` still `pending`, `ended_at:null`; the command is still `pending` and delivered by `GET /commands/dev-example`. | Expiry instead of deactivation; 3 h and 30 days. |
| TC-021 | FR-DEVINFO-011, UC-DEVINFO-003 | INT | Given a `pending` request and command, the server is restarted over the same DB file. Then both still `pending` and the command is delivered. | Restart. |
| TC-022 | FR-DEVINFO-012 | INT | Given a pending request, the activation expires and the expiry job runs. Then request and command are unchanged (status, `ended_at`). | Expiry job. |
| TC-023 | FR-DEVINFO-013, FR-DEVINFO-014, UC-DEVINFO-003 | INT | Given the device's command WebSocket open. When the panel requests information. Then the device receives the command by the socket in under 1 s with exactly `id,type,request_id,status,created_at`; ack `ok` by the socket returns the same key set; the request stays `pending`. | Socket delivery; ack key set. |
| TC-024 | FR-DEVINFO-014, UC-DEVINFO-003 | INT | Given no connection. When the request is created and later the device opens the socket (other case: `GET /commands/dev-example`). Then the command is delivered, `pending`; delivery does not change the request. Ack by HTTP `ok` → command acked, request still `pending`. | Both routes; repeated ack follows FR-COMMAND-015..019. |
| TC-025 | FR-DEVINFO-015 | INT | Given a pending `REQUEST_DEVICE_INFO` and other commands (force update, `UPDATE_CALL_POLICY`, `LOCK`, `SOUND_ALARM`, `STOP_ALARM`, `RELOAD_ANTI_THEFT`, `ANTI_THEFT_CHANGED`). When each is created or acked. Then none coalesces with or supersedes the info command, nor the reverse; another device's info command never shows in this list. | Cross-type independence; other device. |

## E. Device reply (device API)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-026 | FR-DEVINFO-016, FR-DEVINFO-023, UC-DEVINFO-004 | INT | Given a pending request and recorded last contact, status, samples and fixes. When the device replies. Then `201`; last contact, status, and the numbers of samples and fixes are exactly as before. | Time later than last contact. |
| TC-027 | FR-DEVINFO-016, UC-DEVINFO-004 | INT | Given a pending request whose command was never delivered. When the device replies. Then `201`, request `answered`; the command never appears in `GET /commands/dev-example`; its HTTP ack answers `404`. | Reply before delivery. |
| TC-028 | FR-DEVINFO-016 | INT | Given the command delivered but not acked. When the device replies. Then `201`; the later ack follows FR-COMMAND rules and does not change the request. | Delivered, unacked. |
| TC-029 | FR-DEVINFO-017, UC-DEVINFO-004 | INT | Given a pending request created with the mode active; mode deactivated; clock +3 h. When the device replies. Then `201`, `activation_id:null`, `received_at` = created + 3 h; `GET .../device-info` returns it as `reply`. | Expired activation; a reply while a newer activation is current gets that activation's id. |
| TC-030 | FR-DEVINFO-018, UC-DEVINFO-004 | INT | Given an answered request. When the device repeats the reply with other data (battery 10). Then `200` with the first stored reply (battery 57, same `id`, same `received_at`); `GET .../replies` lists one. | Retry with different body. |
| TC-031 | FR-DEVINFO-018, UC-DEVINFO-005 | INT | Given a request in `error`. When the device replies. Then `409`; request stays `error`, no reply stored. | Error state. |
| TC-032 | FR-DEVINFO-019, UC-DEVINFO-004 | INT | Each invalid body answers `400` and changes nothing: not JSON; array; `null`; string; no `request_id`; `request_id` 0, -1, 1.5, `"9"`, `null`; `battery.level` 101, -1, `"57"`, 57.5; `charging` `"yes"`; `network.type` `"ethernet"`; `generation` `"6G"`, `"4g"`; `generation` `"4G"` with `type` `"wifi"`, `null`, or missing; `operator` `""`, 65 chars, `5`; `iccid` `""`, 33 chars; `number` 33 chars; `imei` `""`, 33 chars; `inserted:false` with `iccid` set, and with `number` set. Request still `pending`, no reply. | Valid boundaries → `201`: level 0 and 100; operator 1 and 64 chars; iccid/number/imei 32 chars; `inserted:false` with `iccid:null`; `generation` omitted with `type:"wifi"`. |
| TC-033 | FR-DEVINFO-020, UC-DEVINFO-004 | INT | A `request_id` that does not exist, and one of another device (B's pending request replied by A with A's fingerprint). Then both `404` with byte-identical bodies; B's request still `pending`. | Identical bodies. |
| TC-034 | FR-DEVINFO-020 | INT | Invalid body with a non-existent `request_id` (level 101, id 99999). Then `400`, not `404`. | Validation order. |
| TC-035 | FR-DEVINFO-020, UC-DEVINFO-004 | INT | No fingerprint header; unknown fingerprint; another device's fingerprint; `{device}` not existing; revoked device; each also with an invalid body. Then `401`, status and body identical to `POST /telemetry/{device}` in the same cases; nothing changes. | `401` before `400`/`404`. |

## F. Ack of the command

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-036 | FR-DEVINFO-021, UC-DEVINFO-005 | INT | Given a pending request and its delivered command. When the device acks `error` (HTTP) at clock T. Then request `error`, `ended_at:T`, last information unchanged; with mode active a panel request answers `201` with a new request. | Ack by the socket too. |
| TC-037 | FR-DEVINFO-021, UC-DEVINFO-003 | INT | Given a pending request; the device acks `ok`. Then request `pending`, `ended_at:null`; a later reply gives `answered`. | Ok ack. |
| TC-038 | FR-DEVINFO-021, UC-DEVINFO-005 | INT | Request A answered, then request B error-acked; then a late repeat ack of A's command. Then the ack follows command rules (`404` for the voided command), A stays `answered`, B stays `error`. | Late ack doesn't revive. |

## G. Things it does not do

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-039 | FR-DEVINFO-022, UC-DEVINFO-002 | INT | Given mode active, with counts of notices, events, SMS/call jobs and commands. When the panel requests, the device replies, and another request is error-acked. Then the only differences are the new requests, the `REQUEST_DEVICE_INFO` commands and the reply: no `RELOAD_ANTI_THEFT`, no `ANTI_THEFT_CHANGED`, no mode event in history/events, no anti-theft notice. At activation the commands are the usual ones plus one `REQUEST_DEVICE_INFO`. | Count by type. |
| TC-040 | FR-DEVINFO-023 | INT | As TC-026; also the device-state panel route (FR-STATUS) answers the same JSON before and after the reply. | Status JSON equal. |

## H. Queries (panel)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-041 | FR-DEVINFO-024, UC-DEVINFO-006 | INT | Given a freshly added device. When `GET /anti-theft/dev-example/device-info`. Then `200` `{"request":null,"reply":null}`. | Empty. |
| TC-042 | FR-DEVINFO-024, FR-DEVINFO-026, UC-DEVINFO-006 | INT | Given R1 (answered at T1), R2 (pending). Then `request` = R2, `reply` = R1's reply. Two requests with the same `requested_at` (clock frozen, R1 error, R2 new): higher `id` is current. Replies with equal `received_at`: higher `id` is last. | Tie-breaks by `id`; reply of an old/null activation still last. |
| TC-043 | FR-DEVINFO-025, UC-DEVINFO-006 | INT | Given three replies at T1<T2<T3 (activations A1, A2, `null`). When `GET .../device-info/replies`. Then ids [third, second, first], `activation_id` [null, A2, A1]. Same time → higher `id` first. None → `{"replies":[]}`. | Empty; ties. |
| TC-044 | FR-DEVINFO-026, UC-DEVINFO-006 | INT | After each of: panel request, activation, device reply, error ack, ok ack, void by reply — the query result equals the body that operation returned. | Consistency after each effect. |
| TC-045 | FR-DEVINFO-024, FR-DEVINFO-025 | INT | GET routes with any header (none, fingerprint, junk) answer the same and change nothing (requests, replies, last contact). | Header ignored. |
| TC-046 | FR-DEVINFO-027, UC-DEVINFO-006 | INT | With requests and replies existing, `GET /anti-theft/dev-example` and its `history` activation objects have exactly their six fields. | Exact key sets. |

## I. Devices, errors and listeners

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-047 | FR-DEVINFO-028, UC-DEVINFO-002, UC-DEVINFO-006 | INT | For `no-such-device` the three panel routes answer `404`; device table, requests, commands stay empty. | Each route; POST creates nothing. |
| TC-048 | FR-DEVINFO-029 | INT | Devices A and B with mode active. Request, reply and error-ack on A. Then B's `device-info`, replies and commands are unchanged; a request on B has a distinct `id`. | Isolation. |
| TC-049 | FR-DEVINFO-030, UC-DEVINFO-002, UC-DEVINFO-004, UC-DEVINFO-005 | INT | DB failing (a) creating request/command for the panel request, (b) storing the reply, (c) marking the request answered, (d) in the error ack updating command or request. Each route answers `503`; once restored: no request without its command; no reply with request still `pending`; no `answered` request without a reply; statuses as before. `GET` queries under failure also `503`. | One failure injection per write step. |
| TC-050 | FR-DEVINFO-031, UC-DEVINFO-008 | INT | On the device router (D): `POST /anti-theft/dev-example/device-info/request`, `GET .../device-info`, `GET .../device-info/replies`, with and without fingerprint. Then `404` each, nothing created or changed. | With/without header; mode active. |
| TC-051 | FR-DEVINFO-032, UC-DEVINFO-008 | INT | On the panel router (P) `POST /device-info/dev-example/replies` with a valid body, with and without header. Then `404`; request stays `pending`, no reply. | With/without header. |
| TC-052 | FR-DEVINFO-033, UC-DEVINFO-009 | INT | Given a device with requests (pending, answered, error) and replies. When the device is deleted and `device add` is run again with the same id. Then `device-info` = `{"request":null,"reply":null}`, `replies` = `{"replies":[]}`, no `REQUEST_DEVICE_INFO` in its commands; another device's requests remain. | Other device unaffected; pending deleted too. |
| TC-053 | FR-DEVINFO-033, UC-DEVINFO-009 | INT | Given a reply received 400 days ago and a pending request 400 days old (test clock). When the retention purge runs. Then both remain, queries unchanged. | Purge. |

## J. Panel page (browser)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-054 | FR-DEVINFO-034, UC-DEVINFO-007 | BR | Given an active mode, open `/anti-theft-mode/dev-example`. The block «Información del device» is visible with button «Pedir información». After deactivating from the page the block is visible and the button absent. A page opened with the mode inactive never shows the button. | Active/inactive. |
| TC-055 | FR-DEVINFO-035, UC-DEVINFO-007 | BR | Page text: «Información: sin pedir» with no request; «Información: pendiente» with a pending one; «Información: recibida» after answered; «Información: el device no pudo darla» after the error ack. | Four states; also mode inactive. |
| TC-056 | FR-DEVINFO-036, UC-DEVINFO-007 | BR | No reply: «Sin información recibida». A reply at a known time with the full data: «Recibida el dd/mm/aaaa a las hh:mm:ss» (time zone fixed to UTC), «Batería: 57 %», «Cargando: sí», «Red: datos móviles», «Tipo de red: 4G», «Operador: Operador de ejemplo», «SIM: insertada», «ICCID: 8900000000000000000», «Número: +15555550101», «IMEI: 000000000000000». With wifi/charging false/SIM not inserted: «Red: wifi», «Cargando: no», «SIM: no insertada». Also shown while the current request is pending or error. | Complete IMEI/ICCID. |
| TC-057 | FR-DEVINFO-036, UC-DEVINFO-007 | BR | A reply with every datum `null` shows «Batería: no disponible», «Cargando: no disponible», «Red: no disponible», «Tipo de red: no disponible», «Operador: no disponible», «SIM: no disponible», «ICCID: no disponible», «Número: no disponible», «IMEI: no disponible»; a reply missing only the ICCID shows «ICCID: no disponible» and the rest as sent. | Level 0 shows «Batería: 0 %». |
| TC-058 | FR-DEVINFO-036, UC-DEVINFO-007 | BR | A reply with `operator` = `<b>x</b><script>window.__x=1</script>` is shown literally; no `<b>` element in the block; `window.__x` undefined. | Text, not HTML. |
| TC-059 | FR-DEVINFO-037, UC-DEVINFO-007 | BR | Clicking «Pedir información» (server delaying the response): button disabled meanwhile; after `201` «Información: pendiente» and the previous information with its date; a second click gives `200` and the same state. Mode ended by another actor: the `409` text is shown and the state unchanged; route forced to `503`: «No se pudo pedir la información», state unchanged. | Double click sends one request; keyboard (Tab + Enter); 360 px viewport without horizontal scroll. |
| TC-060 | FR-DEVINFO-038, UC-DEVINFO-007 | BR | With the tab visible and 10 s elapsed, a reply sent by the simulated device appears without reloading; after activating from the page «Información: pendiente»; after renewing the block is as before; after deactivating the button disappears and the last information remains. A hidden tab does not poll (FR-ANTIALERT-066). | Poll timing. |
| TC-061 | FR-DEVINFO-038, UC-DEVINFO-007 | BR | With `GET .../device-info` forced to `503`, the page says it could not load the device information, the rest (mode state, history, buttons) still works; recovers on the next successful poll. | Isolated failure (FR-ANTIALERT-067). |

## K. Flows, documentation and examples

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-062 | FR-DEVINFO-004, FR-DEVINFO-007, FR-DEVINFO-008, FR-DEVINFO-016, FR-DEVINFO-018, FR-DEVINFO-024, FR-DEVINFO-025, UC-DEVINFO-001, UC-DEVINFO-002, UC-DEVINFO-003, UC-DEVINFO-004, UC-DEVINFO-006 | INT | Activate → request `pending/server` and one command with its `request_id` → device replies → `answered`, `reply` with full data; panel request → `201`, then `200` same id; device replies without ICCID with wifi → ICCID `null`; repeat → same reply; `replies` has two, newest first, second `received_at` later. | Flow, no mocks. |
| TC-063 | FR-DEVINFO-011, FR-DEVINFO-012, FR-DEVINFO-017, FR-DEVINFO-025, UC-DEVINFO-003, UC-DEVINFO-004, UC-DEVINFO-006 | INT | Pending request, deactivate, +3 h, reply → `activation_id:null`, last information; `replies` shows [null, A, A] with A the deactivated activation. | Flow with clock. |
| TC-064 | FR-DEVINFO-009, FR-DEVINFO-020, FR-DEVINFO-031, FR-DEVINFO-032, UC-DEVINFO-008 | INT | Inactive → `409`; no header → `401`; non-existent id → `404`; level 101 → `400`; routes on the wrong listener → `404`. | Rejections. |
| TC-065 | FR-DEVINFO-034, FR-DEVINFO-035, FR-DEVINFO-036, FR-DEVINFO-037, FR-DEVINFO-038, UC-DEVINFO-007 | BR | Log in, activate on the page → «Información: pendiente»; simulated device replies → data with date and time; click «Pedir información» → «pendiente» with old data shown; device replies → new data, newer time; deactivate → button gone, data remain. | Full flow. |
| TC-066 | FR-DEVINFO-039 | DOC | `server/README.md` mentions: request creation (activation and button), no expiry, no duplicate while pending, states `pending/answered/error`, `REQUEST_DEVICE_INFO` with `request_id`, `POST /device-info/{device}/replies` with fields and rules, `activation_id`, the three panel routes and their listener, no SMS/call, and codes `200, 201, 400, 401, 404, 409, 503` with a cause each. | Each route and code. |
| TC-067 | FR-DEVINFO-040 | DOC | Every new test/doc value for IMEI, ICCID, numbers and fingerprints is an obvious example; a scan finds no 15-digit IMEI other than `000000000000000` and no real-looking fingerprints. | Scan. |

## L. Contract tests (provider side: the server answers the contract's examples)

Each is INT, named "contract", and uses the literal JSON of `docs/specifications/device-info/contract.md`. Setup makes the
ids of the examples come out (device `dev-a`, fingerprint `fp-a`, request id 9, command id 12, activation id 7, reply id
4, by seeding rows or advancing the sequences) and the clock fixed (`created_at` 1700000000000, `received_at`
1700000060000).

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-068 | FR-DEVINFO-013, FR-DEVINFO-014, UC-DEVINFO-003 | INT (contract) | Given request 9 pending with command 12 delivered by `GET /commands/dev-a`. Then the command JSON equals `{"id":12,"type":"REQUEST_DEVICE_INFO","request_id":9,"status":"sent","created_at":1700000000000}` exactly (same by the WebSocket and in the ack response); other command types have no `request_id` key. | Three delivery routes; `pending` before delivery. |
| TC-069 | FR-DEVINFO-002, FR-DEVINFO-003, FR-DEVINFO-016, UC-DEVINFO-004 | INT (contract) | The contract's `POST /device-info/dev-a/replies` example body with `fp-a`. Then `201` and the body equals exactly the contract's reply JSON (`id:4`, `request_id:9`, `activation_id:7`, `received_at:1700000060000`, operator `Operador de ejemplo`, ICCID, number, IMEI as in the example). | Exact JSON equality; `Content-Type` JSON. |
| TC-070 | FR-DEVINFO-018, UC-DEVINFO-004 | INT (contract) | After TC-069, `{"request_id":9}` → `200` with the same reply JSON as TC-069. | First wins. |
| TC-071 | FR-DEVINFO-019, FR-DEVINFO-020 | INT (contract) | `{"request_id":9,"battery":{"level":101}}` → `400` body exactly `invalid reply\n`; `{"request_id":99999}` → `404` body exactly `request not found\n`. | Plain-text bodies end in `\n`; `400` checked before the look-up. |
| TC-072 | FR-DEVINFO-018, FR-DEVINFO-030, FR-DEVINFO-020 | INT (contract) | Request in `error` → `409` body `status conflict\n`; DB failure → `503` body `database unavailable\n` with nothing stored; missing/foreign fingerprint → `401` identical to `POST /telemetry/dev-a`. | Each status row of the contract table. |
| TC-073 | FR-DEVINFO-019 | INT (contract) | Body of 64 KiB (65536 bytes, valid JSON with only padding in an unknown field) → `201`; one byte over → rejected without storing anything, with the same status as an oversized `POST /telemetry/dev-a`. | Size boundary. |
| TC-074 | FR-DEVINFO-007, FR-DEVINFO-008, FR-DEVINFO-009, FR-DEVINFO-028, UC-DEVINFO-002 | INT (contract) | Panel `POST /anti-theft/dev-a/device-info/request` → `201` `{"id":9,"status":"pending","requested_by":"server"\|"panel","requested_at":1700000000000,"ended_at":null}` exactly (when created by the panel, `"panel"`); repeat → `200` same body; mode inactive → `409` body `el modo antirrobo no está activo\n`; unknown device → `404` body `device not found\n`; DB failure → `503`. | Texts with accents byte-exact. |
| TC-075 | FR-DEVINFO-024, FR-DEVINFO-025, FR-DEVINFO-028, UC-DEVINFO-006 | INT (contract) | `GET /anti-theft/dev-a/device-info` → `200` `{"request":Request\|null,"reply":Reply\|null}` with the contract's example `Request` and `Reply` shapes; `GET .../device-info/replies` → `200` `{"replies":[Reply]}` newest first; unknown device `404`; DB failure `503`. | `ended_at` null only while `pending`; `status` in `pending\|answered\|error`. |
| TC-076 | FR-DEVINFO-016, FR-DEVINFO-021, UC-DEVINFO-005 | INT (contract) | Ack `ok` of the command leaves the request `pending`; ack `error` sets it `error`; ack of a command voided by an answer → `404`; ack of an unknown or foreign command → `404`; status conflict → `409` (existing ack route rules). | Contract sentence "Ack rules". |
| TC-077 | FR-DEVINFO-031, FR-DEVINFO-032, UC-DEVINFO-008 | INT (contract) | The device route never exists on the panel router and the three panel routes never on the device router (`404`, nothing changes), with the contract's example bodies. | Both directions. |

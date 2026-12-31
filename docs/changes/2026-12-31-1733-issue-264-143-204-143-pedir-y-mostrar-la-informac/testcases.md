# Test cases — #264 device information, component `locator`

Part of #204 (parent catalogue: `docs/changes/2026-12-31-0844-issue-204-143-pedir-y-mostrar-la-informacion-del/testcases.md`,
TC-001 to TC-067, all of them `server` or browser cases). The parent has no locator case, and `functional.md` keeps the
phone's answer out of its FR list ("next use case of #143"). So this component's part is the device side of
`FR-DEVINFO-013`, `014`, `016`, `018`, `019`, `020`, `021`, `023`, `040`, `UC-DEVINFO-003`, `004`, `005`, and of
`docs/specifications/device-info/contract.md`. Numbers start at TC-101 so they never collide with the parent's.

**Levels.** Unit and integration cases are JVM tests in `apps/locator/app/src/test/` (the public behaviour, through fakes
for the device-state source and the clock, and OkHttp `MockWebServer` for the device API and the command WebSocket).
There is no device or emulator, so no end-to-end case: the user flow is covered by the integration cases that run the
real `CommandChannel` against a local server. "Contract" cases are derived from the examples of `contract.md`; the
locator is **consumer** (parses the command, produces the reply, reads the reply status) and **provider** of nothing
(it serves no route), so there are no provider cases.

**Values.** All fake: device `dev-a`, request id `9`, command id `12`, IMEI `000000000000000`, ICCID
`8900000000000000000`, number `+15555550101`, operator `Operador de ejemplo`, clock `1700000000000`. Expected values are
literals written in the test, never recomputed from the code under test.

**Design assumed by these cases** (the technical stage may name things differently): a port for the device information
(battery, network, operator, SIM, IMEI; each datum may be unavailable), a `REQUEST_DEVICE_INFO` handler that
`CommandChannel` calls, and an HTTP poster for `POST /device-info/{device}/replies`. The ack is `ok` only when the server
took the reply (`200` or `201`); otherwise `error`.

## A. Contract: the command (consumer)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-101 | FR-DEVINFO-013, contract | Unit (contract) | Given the contract example `{"id":12,"type":"REQUEST_DEVICE_INFO","request_id":9,"status":"sent","created_at":1700000000000}`. When the channel decodes it. Then the command has id `12`, type `REQUEST_DEVICE_INFO`, `request_id` `9`, status `sent`, created at `1700000000000`. | Same with `"status":"pending"`; an unknown extra field is ignored; the other commands (`REQUEST_LOCATION`, `LOCK`, `UPDATE_CALL_POLICY`, …) still decode without `request_id` (it is `null`). |
| TC-102 | FR-DEVINFO-014, contract | Integration | Given the command WebSocket is open to a mock server. When the server pushes the example command text. Then the device-info handler runs once with `request_id` 9 and the ack for id 12 is sent. | Delivered by `GET /commands/dev-a` after connecting (`pending` list) instead of the socket: same single run, same ack. |
| TC-103 | FR-DEVINFO-014 | Integration | Given the same command arrives by the socket and in the `GET /commands/dev-a` list (as when the connection opens). When both are processed. Then the information is read and the reply posted exactly once, and one ack is sent. | Already-done command id (#32): redelivery after completion only repeats the stored ack status, no second reply POST. |
| TC-104 | contract | Unit | Given a `REQUEST_DEVICE_INFO` without `request_id`, or with `0`, `-1`, `null`, `"9"`, `9.5`. When it arrives. Then no reply is posted and the ack for its id is `error`. | The channel keeps working: a later `REQUEST_LOCATION` is still carried out. |

## B. Contract: the reply (producer)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-105 | FR-DEVINFO-016, FR-DEVINFO-003, contract | Integration | Given the information source gives battery 57 charging, mobile 4G, operator `Operador de ejemplo`, SIM inserted with ICCID `8900000000000000000` and number `+15555550101`, IMEI `000000000000000`; mock device API answers `201` with the contract body. When the command for request 9 arrives. Then the mock receives exactly one `POST /device-info/dev-a/replies` with `Content-Type` JSON whose body is, as JSON, `{"request_id":9,"battery":{"level":57,"charging":true},"network":{"type":"mobile","generation":"4G"},"operator":"Operador de ejemplo","sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},"imei":"000000000000000"}`; and the ack for id 12 is `ok`. | IMEI, ICCID and number sent complete, not masked or truncated; the request reaches the mock through the mutual-TLS client the other device routes use (same path prefix and client as `POST /telemetry/dev-a`). |
| TC-106 | FR-DEVINFO-002, contract | Integration | Given the source gives wifi (no generation), SIM not inserted, battery 0 not charging. When the command arrives. Then the body is `{"request_id":9,"battery":{"level":0,"charging":false},"network":{"type":"wifi","generation":null},"operator":null,"sim":{"inserted":false,"iccid":null,"number":null},"imei":"000000000000000"}` (nulls explicit or the key absent, both accepted by the contract; the test accepts either). | Level `0` is sent as `0`, not dropped; `generation` is never sent with `wifi`; `iccid`/`number` never sent with `inserted:false` (the server answers `400` otherwise). |
| TC-107 | FR-DEVINFO-002, FR-DEVINFO-019, contract | Unit | Table of source values and the datum sent: level `100`→`100`; level `101` or `-1` (a faulty source)→`null`; operator `""`→`null`; operator of 65 characters→`null`; operator of 64→sent; ICCID, number or IMEI of 33 characters→`null`; of 32→sent; generation `"6G"`→`null`; `generation` `4G` with type `wifi`→ `generation` `null`. Then the reply body is always valid under the contract's table. | One row per limit, both sides of each boundary; characters, not bytes (a 64-character operator with `ñ` is sent). |
| TC-108 | FR-DEVINFO-002, UC-DEVINFO-004 | Unit | Given the source cannot give any datum (permission missing, no SIM, airplane mode: every datum unavailable). When the command arrives. Then the body is `{"request_id":9}` or all-`null` data and the reply is still posted; the ack is `ok` on `201`. | Each datum unavailable alone (only IMEI, only operator, …) → only that datum `null`, the others as read; one datum throwing an exception → that datum `null`, the rest still sent. |
| TC-109 | FR-DEVINFO-016, contract | Unit | Given the contract says the body is at most 64 KiB. When the reply of the largest allowed values (64-char operator, three 32-char strings) is built. Then it is well under 64 KiB (asserted `< 1024` bytes). | Size bound. |

## C. Contract: the reply status → ack

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-110 | FR-DEVINFO-016, FR-DEVINFO-018, UC-DEVINFO-004, contract | Integration | Given the mock device API answers `201` (stored), and in a second run `200` (already answered, first wins, body of another reply). When the command arrives. Then the ack is `ok` in both. | The body of the `200` is not used for anything (nothing shown or stored by the locator). |
| TC-111 | FR-DEVINFO-019, FR-DEVINFO-020, FR-DEVINFO-021, UC-DEVINFO-005, contract | Integration | Given the mock answers `400 invalid reply`, `404 request not found`, `409 status conflict`, `401`, `503 database unavailable`, in separate runs. When the command arrives. Then the ack is `error` each time, and the reply is posted once (no retry loop). | Table of statuses; a body that is not the contract's text is still judged by the status code. |
| TC-112 | FR-DEVINFO-021, UC-DEVINFO-005 | Integration | Given the device API is unreachable (connection refused, or a timeout). When the command arrives. Then the ack `error` is produced (sent over the socket, or by `POST /commands/dev-a/ack` when the socket is gone, and kept for resend as any unsent ack), and the channel stays up. | Timeout; the ack itself failing keeps it for the next connection (existing `CommandHttp` rule, #32). |
| TC-113 | FR-DEVINFO-021 | Unit | Given a reply was accepted and the command is delivered again. When it arrives the second time. Then the ack is the first one's (`ok`) and no second reply is posted. Given the first run ended `error`, the repeat gives `error` without posting. | Idempotence of the device side; the server's `200` makes a blind retry harmless but it is not needed. |
| TC-114 | FR-DEVINFO-014, FR-DEVINFO-021 | Integration | Given the ack goes over the socket. When the command is done. Then the text is `{"id":12,"status":"ok"}` (key set exactly `id,status`), as for the other commands; with the socket closed it is `POST /commands/dev-a/ack` with the same body. | Both routes. |

## D. Identity and the request

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-115 | FR-DEVINFO-020, ADR 0003 | Integration | Given the device is not enrolled (no device id or no API address). When the command arrives (it cannot, as the socket is not open) / the handler is called directly. Then no HTTP request is made and the ack is `error`. | Enrolment removed while the command runs. |
| TC-116 | FR-DEVINFO-020 | Integration | When the reply is posted. Then the request carries no bearer token or `Authorization` header and no device-id header; the device is identified only by the path and the client certificate (the mock records the headers). | ADR 0003. |
| TC-117 | FR-DEVINFO-016 | Unit | Given two commands for requests 9 and 10 arrive one after the other. Then two replies are posted, each with its own `request_id`, and two acks with their own command ids. | Request id echoed, never reused or cached. |

## E. What it must not do

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-118 | FR-DEVINFO-023 | Integration | Given a pending device-info command. When it is done. Then no `POST /telemetry/dev-a` is made, no fix is requested, the offline queue length is unchanged and the tracking state is unchanged. | The device-info reply is not telemetry. |
| TC-119 | SCOPE, FR-DEVINFO-022 | Integration | Given the app runs with the socket open and no `REQUEST_DEVICE_INFO`. When time passes, the mode activates (`RELOAD_ANTI_THEFT`), and a `REQUEST_LOCATION` is done. Then no `POST /device-info/...` is ever made. | The device answers only when the server asks: nothing periodic or on boot. |
| TC-120 | SCOPE, FR-DEVINFO-022 | Integration | When a device-info command is done. Then no SMS is sent, no call is placed, no contact is read, no photo or audio is captured (the fakes of those ports record zero calls). | Fakes for the SMS sender, dialer and contacts. |
| TC-121 | FR-DEVINFO-016 | Unit | Given the source throws on every read (not only a missing datum). When the command arrives. Then the handler does not crash the channel and the ack is `ok` after a reply with all data `null`, or `error`; the test fixes which: the reply is still posted with `null` data (a missing datum is "not available", FR-DEVINFO-002). | Cancelation of the coroutine scope mid-run: no ack, no crash (the command stays `sent` and is delivered again, #32). |
| TC-122 | FR-DEVINFO-021 | Integration | Given other commands are in progress (a `REQUEST_LOCATION` waiting for a fix). When a device-info command arrives. Then it is carried out without waiting for the location, and neither changes the other's ack. | Cross-type independence (FR-DEVINFO-015 from the device side). |

## F. Unknown to an older device (compatibility)

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-123 | FR-DEVINFO-013, contract | Unit | Given a type the locator does not know (`REQUEST_DEVICE_INFO_V2`). When it arrives. Then no reply is posted and the ack is `error` (existing rule for unknown types), unchanged by this change. | Regression of the `else` branch. |

## G. Sensitive data, documentation and examples

| TC | Covers | Level | Given / When / Then | Corner cases |
| --- | --- | --- | --- | --- |
| TC-124 | FR-DEVINFO-040 | Unit (repo scan) | Given the new tests and the README. When scanned. Then every IMEI, ICCID, number and fingerprint is an obvious example (`000000000000000`, `8900000000000000000`, `+1555555xxxx`); no other 15-digit IMEI or real-looking fingerprint. | Scan of the diff, like the repo's existing docs tests. |
| TC-125 | SCOPE | Unit (log scan) | Given a reply is sent with IMEI, ICCID and number set. When the app's log fake and the stored state (queue files, preferences) are inspected. Then neither contains `000000000000000`, `8900000000000000000` or `+15555550101`: the locator keeps no copy of the SIM data and does not log it. | The done-commands record keeps only the id and status. |
| TC-126 | FR-DEVINFO-013 | Unit (doc) | `apps/locator/README.md` is read. Then it mentions that the app answers `REQUEST_DEVICE_INFO` with `POST /device-info/{device}/replies`, what it sends (battery, network, operator, SIM, IMEI), that it answers only when asked, and the ack rule (`ok` only when the server took the reply). | Documentation of the command next to the other commands. |

## Coverage

| Requirement or use case | Cases |
| --- | --- |
| FR-DEVINFO-002 | TC-106, TC-107, TC-108 |
| FR-DEVINFO-003 | TC-105 |
| FR-DEVINFO-013 | TC-101, TC-123, TC-126 |
| FR-DEVINFO-014 | TC-102, TC-103, TC-114 |
| FR-DEVINFO-016 | TC-105, TC-109, TC-110, TC-117, TC-121 |
| FR-DEVINFO-018 | TC-110 |
| FR-DEVINFO-019 | TC-107, TC-111 |
| FR-DEVINFO-020 | TC-111, TC-115, TC-116 |
| FR-DEVINFO-021 | TC-111, TC-112, TC-113, TC-114, TC-122 |
| FR-DEVINFO-022 | TC-119, TC-120 |
| FR-DEVINFO-023 | TC-118 |
| FR-DEVINFO-040 | TC-124 |
| UC-DEVINFO-003 | TC-102, TC-103 |
| UC-DEVINFO-004 | TC-108, TC-110 |
| UC-DEVINFO-005 | TC-111, TC-112 |
| Contract (command, reply, status table) | TC-101, TC-104, TC-105 to TC-107, TC-109 to TC-111 |

User flow, integration level: TC-102 plus TC-105 (command in, reply out, ack) and TC-110/TC-111 (server answer to ack).

Existing tests that must stay green: `CommandChannel` tests for `REQUEST_LOCATION`, `LOCK`, `UPDATE_CALL_POLICY` and
`RELOAD_ANTI_THEFT` (the new optional `request_id` in `WireCommand` must not change them), and the repo's secrets scan.

# Test cases: hacer sonar y parar la alarma desde el panel, parte `locator` (issue #260, part of #199)

Component: `locator` (`apps/locator/`). This is the device side of `docs/specifications/anti-theft-alarm/contract.md`.
The server's own cases (TC-001 to TC-054) are in
`docs/changes/2026-12-31-0827-issue-199-142-hacer-sonar-y-parar-la-alarma-desde/testcases.md` and belong to `server`.
The siren and the PIN are the next use cases of #142 (`functional.md`, Exclusiones); this change gives the locator the
command and report plumbing only. The locator receives `SOUND_ALARM` / `STOP_ALARM`, hands each to an alarm handler
(a port, faked by the tests), acks the command with what the handler answers, and sends `STOPPED` / `PIN_FAILED`
reports. Without a handler the commands are acked `error`, which is the behaviour the contract's compatibility note
promises to the server.

Level: every case is JVM-unit with the component's public behaviour and real OkHttp against `MockWebServer` (device
API) and its WebSocket, as in `CommandChannelTest`; there is no device or emulator and no browser, so no
end-to-end level exists for this component. The user flow of the whole feature is proved by the server's browser cases
plus the contract cases below, which are the other half of the same wire. Fake data only: device `dev-a`, command ids
`12`/`13`, alarm id `3`, times in the `1700000000000` family. Test class names are the test stage's choice; "contract"
marks a case derived from an example of `contract.md`.

Requirements covered here (device side): FR-ALARM-007, 010, 011, 012, 022, 023, 024, 025, 026, 027, 028, 029, 030, 031,
032, 033, 049. Use cases: UC-ALARM-001, 002, 003, 004, 005. The server-only requirements (routes, persistence, page,
retention) are proved by the server cases.

## Receiving the commands (consumer)

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-101 | FR-ALARM-030, FR-ALARM-031, FR-ALARM-007, FR-ALARM-010, UC-ALARM-001 | unit (contract) | Given enrolled `dev-a`, an alarm handler that carries out sounding, and `GET /commands/dev-a` answering the contract example `{"commands":[{"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"sent","created_at":1700000001000}]}`. When the command connection opens. Then the handler is asked to sound alarm `3` exactly once and the locator posts to `/commands/dev-a/ack` the body `{"id":12,"status":"ok"}`. | Pending command found by the HTTP list after a dropped connection; `alarm_id` read as a number, `status` `sent` and `created_at` ignored. |
| TC-102 | FR-ALARM-030, FR-ALARM-031, FR-ALARM-007, UC-ALARM-001 | unit (contract) | Given the command WebSocket open. When the server sends the frame `{"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"sent","created_at":1700000001000}`. Then the handler is asked to sound alarm `3` and the ack `{"id":12,"status":"ok"}` goes back over the same socket, with no HTTP ack. | Socket closed before the ack: the ack goes by `POST /commands/dev-a/ack` instead. |
| TC-103 | FR-ALARM-030, FR-ALARM-017, UC-ALARM-002 | unit (contract) | Given the same setup and a frame `{"id":13,"type":"STOP_ALARM","alarm_id":3,"status":"sent","created_at":1700000300000}`. When it arrives by WebSocket, and in another run by `GET /commands/dev-a`. Then the handler is asked to stop alarm `3` once and `{"id":13,"status":"ok"}` is acked. | Both channels; stop acked `ok` only after the handler returns. |
| TC-104 | FR-ALARM-011, FR-ALARM-017, UC-ALARM-001, UC-ALARM-002 | unit | Given a handler that answers "could not" (sound), and separately "could not" (stop), and a handler that throws. When each command arrives. Then each is acked `{"id":…,"status":"error"}`; the locator does not crash and answers the next command normally. | Failure returned vs exception. |
| TC-105 | FR-ALARM-011, FR-ALARM-031 | unit | Given no alarm handler installed. When `SOUND_ALARM` id 12 and `STOP_ALARM` id 13 arrive. Then both are acked `error`, nothing else happens (no SMS, no call, no sound, no notification). | Compatibility with the server's note about an old locator. |
| TC-106 | FR-ALARM-031, FR-ALARM-012 | unit | Given `SOUND_ALARM` id 12 already carried out and acked `ok`. When the same command arrives again (WebSocket after the HTTP list, or the list after a reconnection) and when its first ack never reached the server. Then the handler runs once only and the ack is repeated with the same status `ok`; an ack answered `404` or `409` by the server is not retried. | Repeat delivery; lost ack resent when the connection opens; contradictory server answer ignored. |
| TC-107 | FR-ALARM-030, FR-ALARM-031 | unit | Given a `SOUND_ALARM` with no `alarm_id`, one with `"alarm_id":"3"`, `0`, `-1` and `1.5`. When each arrives. Then each is acked `error` and the handler is never called; the next valid command is still carried out. | Each invalid shape; locator tolerant of extra unknown keys (`ignoreUnknownKeys`). |
| TC-108 | FR-ALARM-030 | unit | Given a `REQUEST_LOCATION`, `LOCK`, `UPDATE_CALL_POLICY` and `RELOAD_ANTI_THEFT` command without `alarm_id` and one carrying a stray `alarm_id`. When they arrive. Then each runs its own handler as before, the alarm handler is never called, and each is acked as before. | Existing types untouched; `alarm_id` only matters for the two new types. |
| TC-109 | FR-ALARM-032, FR-ALARM-031 | unit | Given a `LOCK` still running (its handler suspended) when `SOUND_ALARM` id 12 and `STOP_ALARM` id 13 arrive, and a pending `RELOAD_ANTI_THEFT`. When all are released. Then every command is carried out and acked once, none is dropped because another is pending, and the alarm handler sees sound then stop in the order received. | Alarm commands do not block, and are not blocked by, other commands. |
| TC-110 | FR-ALARM-010, FR-ALARM-012, FR-ALARM-023, UC-ALARM-001 | unit (contract) | Given the ack example `POST /commands/dev-a/ack {"id":12,"status":"ok"}`. When the server answers `200 {"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"ok","created_at":1700000001000}`, then `404`, then `409`, then `503`. Then the first three count as taken (nothing kept, nothing resent) and `503` and a network failure keep the ack for the next connection. | The response body with `alarm_id` is never an error; terminal-alarm ack answers need no special handling. |
| TC-111 | FR-ALARM-031, FR-ALARM-022, UC-ALARM-003 | unit | Given `SOUND_ALARM` id 12 never delivered (the server annulled it) and a `STOP_ALARM` that arrives for alarm `3` after the handler already stopped it itself. When the stop arrives. Then the handler is asked to stop and answers "nothing was ringing"; the locator acks `ok` (stopped is the wanted state) and does not report anything. | Stop on a siren that already ended: acked as done; the answer of the handler maps to `ok`, not `error`. |

## Reporting to the server (producer)

The report route is `POST /anti-theft-alarm/{device}/reports` on the device API, with the same mutual TLS client as every
device route (ADR 0003); there is no `Authorization` header and no cookie.

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-112 | FR-ALARM-024, FR-ALARM-027, UC-ALARM-005 | unit (contract) | Given enrolled `dev-a` and the server answering `200 {"alarm_id":3,"status":"stopped"}`. When the alarm handler tells the locator that alarm `3` stopped by `timeout`. Then exactly one request `POST /anti-theft-alarm/dev-a/reports` with `Content-Type: application/json` and a body that parses to exactly the keys `type` `"STOPPED"`, `alarm_id` 3, `reason` `"timeout"`, no other key, no `Authorization`, no cookie; the answer is read as alarm `3` `stopped` and the report is done. | Body well under 64 KiB. |
| TC-113 | FR-ALARM-026, FR-ALARM-027, UC-ALARM-005 | unit (contract) | Given the server answering `200 {"alarm_id":3,"status":"ringing"}`. When the handler tells the locator of a wrong PIN at device time `1700000100000`. Then one `POST` whose body parses to exactly `type` `"PIN_FAILED"`, `alarm_id` 3, `at` 1700000100000; the answer is read as status `ringing` and the report is done. | `at` of `0` is sent as `0`, not dropped; `at` is the device clock value given, not the send time (a report sent a minute later keeps the original `at`). |
| TC-114 | FR-ALARM-024, FR-ALARM-027, UC-ALARM-005 | unit | Given the handler reports the end of alarm `3` by each of: its 15 min timer, a correct PIN, the mode ending. When each is reported on a separate alarm. Then the bodies carry `reason` `timeout`, `pin` and `mode_ended` respectively; a stop caused by the panel's `STOP_ALARM` (acked `ok`) sends no `STOPPED` report at all, and nothing ever carries `panel` or `expired_undelivered`. | Mapping complete; a panel stop is told only by the ack. |
| TC-115 | FR-ALARM-025, FR-ALARM-026, FR-ALARM-028, UC-ALARM-005 | unit (contract: the 400 and 404 report examples) | Given the server answering a report `400 invalid report`, `404 alarm not found`, or `409 status conflict`. When a `STOPPED` or `PIN_FAILED` report is sent. Then the report is dropped, not resent, and the next report is sent normally; the locator does not crash or loop. | Three codes, both types; the server will never take them, so retrying would loop. |
| TC-116 | FR-ALARM-029, FR-ALARM-025, UC-ALARM-005 | unit | Given the server answering `401`, then `503 database unavailable`, then a connection failure, then `200`. When a `STOPPED` `pin` report is sent. Then it is kept after each failure and resent when the command connection opens or the network returns, the same body each time, and removed after the `200`. | Retry until taken; the server treats a repeated `STOPPED` as `200` unchanged (first reason wins). |
| TC-117 | FR-ALARM-026, UC-ALARM-005 | unit | Given three `PIN_FAILED` reports with `at` 1700000100000, 1700000050000 and 1700000100000 again, while the server is unreachable. When it becomes reachable. Then they are sent in the order produced, all three bodies identical to what was produced; no report is merged or dropped by the locator (the server drops the duplicate `(alarm_id, at)`). | Duplicates and order are the server's business; offline queue keeps all. |
| TC-118 | FR-ALARM-029, UC-ALARM-005 | unit | Given a locator not enrolled (no device id or no client certificate). When the handler reports `STOPPED` `timeout`. Then no request is made, the report is kept, and it is sent after enrolment completes. | No `{device}` guess; no fallback to another route. |
| TC-119 | FR-ALARM-024, FR-ALARM-025 | unit | Given a report for alarm `3` kept in the queue and the app process restarted (new objects over the same storage). When the locator starts again and the network is up. Then the report is still sent once. | Restart durability; if reports are in memory only, this case is a deliberate change of the test stage to match the ack rule of `CommandHttp` (kept in memory): in that case the case asserts that nothing is sent and nothing crashes. |

## Privacy and boundaries

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-120 | FR-ALARM-033, UC-ALARM-001, UC-ALARM-002 | unit | Given fakes for the SMS sender, the dialer, the anti-theft alert engine, the location source and the camera/audio. When `SOUND_ALARM`, a `PIN_FAILED`, a `STOP_ALARM` and a `STOPPED` run end to end. Then no SMS is sent, no call placed, no alert recorded, no fix requested and nothing captured; the only requests to the server are the acks and the reports above, and no body contains a location, a phone number, a contact or a message text. | Whole sequence; body keys compared to an explicit allow-list. |
| TC-121 | FR-ALARM-033 | unit | Given the anti-theft mode section of the status screen showing "Modo antirrobo: activo hasta 14:05". When an alarm command arrives and is acked. Then that line and the anti-theft state are unchanged; no `RELOAD_ANTI_THEFT` query is issued by the locator because of the alarm command. | Existing anti-theft behaviour intact. |
| TC-122 | FR-ALARM-049 | unit | Given the new test files and the `apps/locator/README.md` section. When a test scans them. Then ids are `dev-*`, times are the `1700000000000` family and no real-looking fingerprint, hostname, phone number or coordinates appear. | Fake-data hygiene. |

## Documentation

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-123 | FR-ALARM-030, FR-ALARM-024, FR-ALARM-031 | unit | Given `apps/locator/README.md`. When a test reads it. Then it mentions `SOUND_ALARM`, `STOP_ALARM`, `alarm_id`, `POST /anti-theft-alarm/{device}/reports`, `STOPPED`, `PIN_FAILED`, the reasons `timeout`, `pin`, `mode_ended`, that without a siren the commands are acked `error`, and that the alarm sends no SMS or call. | Presence of each term. |

# Test cases: hacer sonar y parar la alarma desde el panel, component `server` (issue #259, part of #199)

This is the `server` part of `docs/changes/2026-12-31-0827-issue-199-142-hacer-sonar-y-parar-la-alarma-desde/testcases.md`.
The whole change is server-only, so every case of that catalogue applies here with its ID, its FR- and UC- coverage and
its Given / When / Then unchanged. Read that file for the full text. This file lists what the server tests implement and
adds the contract tests.

Conventions (as in the parent file): integration = both routers in process, real SQLite in a temporary file, real
handlers, controlled clock. Browser = panel page in headless Chrome. Fake data only: `dev-a`/`dev-b`, `fp-a`/`fp-b`,
`T0 = 1700000000000`. The command ack route is `POST /commands/{device}/ack` with body `{"id":<int>,"status":"ok"|"error"}`
(the contract and `server/src/lib.rs`). Where the parent text writes `/commands/{device}/{id}/ack`, use that route.

## Cases implemented by the server (from the parent catalogue)

| TC | Covers | Level | Subject |
|---|---|---|---|
| TC-001..TC-006 | FR-ALARM-001..006, UC-ALARM-001 | integration | Sound: create, idempotent, closed-activation blocking, inactive `409`, new after `stopped`/`error`, concurrency |
| TC-007..TC-015 | FR-ALARM-007..012, 023, 030, 031, UC-ALARM-001, 003 | integration | Delivery, 15 min expiry (instant included, job, restart), ack effects, late and repeated acks |
| TC-016..TC-022 | FR-ALARM-013..018, 022, 023, UC-ALARM-002 | integration | Stop: undelivered stop, `STOP_ALARM` once, `409` texts, ack order, voided commands |
| TC-023..TC-029 | FR-ALARM-019..023, 033, 040, UC-ALARM-004 | integration | Mode closing: `mode_ended`, server `STOP_ALARM`, atomicity, expiry without `ANTI_THEFT_CHANGED`, terminal immutability |
| TC-030..TC-035 | FR-ALARM-024..029, UC-ALARM-005 | integration | Device reports `STOPPED` / `PIN_FAILED`: effects, idempotency, validation, `404`, `401` before body |
| TC-036..TC-038 | FR-ALARM-031..033, 039, UC-ALARM-001, 002 | integration | Independence from other commands, no SMS/calls/events, device isolation |
| TC-039..TC-043 | FR-ALARM-034..038, 040, UC-ALARM-001, 006 | integration | Queries, ordering, `stop_request` latest, unknown/revoked devices, `503` atomicity |
| TC-044..TC-046 | FR-ALARM-041..043, UC-ALARM-008, 009 | integration | Listener separation, purge vs delete |
| TC-047..TC-052 | FR-ALARM-044..047, UC-ALARM-001..005, 007 | browser | Block «Alarma» of `/anti-theft-mode/{device}`: buttons, texts, polling, errors |
| TC-053, TC-054 | FR-ALARM-048, 049, UC-ALARM-008 | integration | README content, fake-data hygiene |

## Contract tests (provider side), derived from `docs/specifications/anti-theft-alarm/contract.md`

All run in process at integration level with `dev-a` active, `fp-a` as its fingerprint and the clock set as stated. The
expected values are the literals of the contract examples. The words "contract" in the name of each test identify them.

| TC | Covers | Level | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-055 contract: alarm object shape | FR-ALARM-001, FR-ALARM-002, UC-ALARM-001 | integration | Given `dev-a` active with activation id A, no alarms, clock `1700000001000`. When panel `POST /anti-theft/dev-a/alarm/sound`. Then `201` and the body is exactly the object of the contract example: keys in the order `id, activation_id, status, requested_by, requested_at, started_at, ends_at, ended_at, stop_reason, stop_request, pin_failures` with values `"pending"`, `"panel"`, `1700000001000`, four `null`s and `[]`. | Key order and count: exactly the 11 keys the contract lists (the parent catalogue says "10 fields" in prose but lists 11 keys; the contract's list wins). |
| TC-056 contract: sound command listed | FR-ALARM-007, FR-ALARM-031, UC-ALARM-001 | integration | Given the alarm of TC-055. When `GET /commands/dev-a` with `fp-a`. Then `200` `{"commands":[{"id":<n>,"type":"SOUND_ALARM","alarm_id":<alarm id>,"status":"sent","created_at":1700000001000}]}`, fields in that order. A non-alarm command (`LOCK`) in the same list has no `alarm_id` key. | `alarm_id` only on the two new types. |
| TC-057 contract: sound ack | FR-ALARM-010, UC-ALARM-001 | integration | Given the command of TC-056. When `POST /commands/dev-a/ack` `{"id":<n>,"status":"ok"}` at `1700000005000`. Then `200` `{"id":<n>,"type":"SOUND_ALARM","alarm_id":<alarm id>,"status":"ok","created_at":1700000001000}`; `GET /anti-theft/dev-a/alarm` shows `status` "ringing", `started_at` 1700000005000, `ends_at` 1700000905000. | Ack body field order. |
| TC-058 contract: PIN_FAILED report | FR-ALARM-024, FR-ALARM-026, UC-ALARM-005 | integration | Given the ringing alarm of TC-057 (id N). When device `POST /anti-theft-alarm/dev-a/reports` `{"type":"PIN_FAILED","alarm_id":N,"at":1700000100000}` with `fp-a`, twice. Then each `200` `{"alarm_id":N,"status":"ringing"}`; `pin_failures` is `[{"at":1700000100000}]`. | Repeat stores once. |
| TC-059 contract: STOPPED report | FR-ALARM-024, FR-ALARM-025, UC-ALARM-005 | integration | Given the alarm of TC-058. When `{"type":"STOPPED","alarm_id":N,"reason":"timeout"}` is posted, then posted again. Then each `200` `{"alarm_id":N,"status":"stopped"}`; alarm `stop_reason` "timeout". | Repeat harmless. |
| TC-060 contract: report `reason` "panel" | FR-ALARM-027, UC-ALARM-005 | integration | Given an alarm N. When `{"type":"STOPPED","alarm_id":N,"reason":"panel"}` is posted. Then `400` with body exactly `invalid report\n`; alarm unchanged. | Body text byte for byte. |
| TC-061 contract: report on unknown alarm | FR-ALARM-028, UC-ALARM-005 | integration | When `{"type":"STOPPED","alarm_id":99,"reason":"pin"}` is posted and no alarm 99 exists; and when an alarm of `dev-b` is named. Then `404` with body exactly `alarm not found\n`, both identical. | Body text. |
| TC-062 contract: other report errors | FR-ALARM-027, FR-ALARM-025, FR-ALARM-029, FR-ALARM-040, UC-ALARM-005 | integration | When: a `STOPPED` on an alarm in `error`; a `PIN_FAILED` on a pending alarm with undelivered order; an unknown `type`; no fingerprint header; a database failure. Then `409` `status conflict\n`, `409` `status conflict\n`, `400` `invalid report\n`, `401` as `POST /telemetry/dev-a` with the same fault, `503` `database unavailable\n`. | Every error row of the contract table. |
| TC-063 contract: report size limit | FR-ALARM-027, UC-ALARM-005 | integration | When a valid-looking report body of 65536 bytes (padded with whitespace) and one of 65537 bytes are posted. Then the first is processed normally (`200`), the second is rejected and nothing changes (status `400` `invalid report\n` or `413`: the test asserts only that the alarm is unchanged and the status is a `4xx`). | 64 KiB boundary. |
| TC-064 contract: panel routes errors | FR-ALARM-004, FR-ALARM-016, FR-ALARM-038, FR-ALARM-040, UC-ALARM-001, 002, 006 | integration | When panel routes are called for an inactive device (sound, stop), a device with no alarm (stop), the unknown device `ghost` (all four) and with a database failure (all four). Then `409` `el modo antirrobo no está activo\n`; `409` `no hay alarma que parar\n`; `404` `device not found\n`; `503` `database unavailable\n`, each byte for byte. | Exact texts of the contract. |
| TC-065 contract: sound idempotent status | FR-ALARM-003, UC-ALARM-001 | integration | When sound is called twice on an active device. Then first `201`, second `200`, same object. When stop is called on a pending alarm with undelivered order: `200` object `stopped` with `stop_reason` "panel". When stop is called on a ringing alarm twice: both `200`, one `STOP_ALARM`. | Matches the success column. |
| TC-066 contract: undelivered order expiry | FR-ALARM-008, UC-ALARM-003 | integration | Given a pending undelivered alarm requested at T0. When the clock is `T0+899999` and `T0+900000` and the device acks the command at the second instant. Then at the first the command is deliverable; at the second the command is gone and the ack returns `404`. | Boundary instant included. |
| TC-067 contract: ack effects table | FR-ALARM-011, FR-ALARM-017, FR-ALARM-012, UC-ALARM-001, 002 | integration | Given: `SOUND_ALARM` acked `error`; `STOP_ALARM` acked `ok`; `STOP_ALARM` acked `error`; any ack on a terminal alarm. Then alarm `error`; alarm `stopped`; alarm unchanged; alarm unchanged. | One case per row of "Ack effects". |
| TC-068 contract: both listeners | FR-ALARM-041, FR-ALARM-042, UC-ALARM-008 | integration | When the four panel alarm routes are called on the device router and the report route on the panel router. Then `404` each. | "These routes do not exist on the device listener". |

Contract tests as consumer: this component only provides these routes, so it consumes nothing from the contract.

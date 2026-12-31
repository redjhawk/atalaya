# Contract: anti-theft alarm (sound and stop from the panel)

Issue #199 (part of #142). Only the `server` component changes. The device side (locator app siren, Magisk agent) is a
later use case and builds against this contract. All values are fake examples. Details of behaviour: `functional.md`,
`technical.md` (this folder).

## Alarm object

JSON, fields in this order.

| Field | Type | Notes |
| --- | --- | --- |
| `id` | integer | Unique, never reused. |
| `activation_id` | integer | Anti-theft activation that was in force when requested. |
| `status` | string | `pending`, `ringing`, `stopped`, `error`. |
| `requested_by` | string | Always `panel`. |
| `requested_at` | integer | Epoch ms. |
| `started_at` | integer or null | Epoch ms of the device `ok` ack of `SOUND_ALARM`. |
| `ends_at` | integer or null | `started_at + 900000`; null while `started_at` is null. |
| `ended_at` | integer or null | Epoch ms when it became `stopped`/`error`. |
| `stop_reason` | string or null | `panel`, `timeout`, `pin`, `mode_ended`, `expired_undelivered`; null unless `stopped`. |
| `stop_request` | object or null | `{"by": "panel"\|"server", "at": integer, "status": "pending"\|"sent"\|"ok"\|"error"}`. |
| `pin_failures` | array | `[{"at": integer}]`, ascending, no duplicates. |

## Panel listener (port 8081)

No request body or header is read. Unknown device: `404` text `device not found\n`. Database failure: `503`
`database unavailable\n`. These routes do not exist on the device listener (`404`).

| Route | Success | Errors |
| --- | --- | --- |
| `POST /anti-theft/{device}/alarm/sound` | `201` alarm object (new); `200` alarm object when one is already `pending`/`ringing` (idempotent) | `409` `el modo antirrobo no está activo\n`; `404`; `503` |
| `POST /anti-theft/{device}/alarm/stop` | `200` alarm object. Alarm `pending` with undelivered order: stopped at once (`panel`). Otherwise a `STOP_ALARM` is created once (repeat calls change nothing) | `409` `el modo antirrobo no está activo\n`; `409` `no hay alarma que parar\n`; `404`; `503` |
| `GET /anti-theft/{device}/alarm` | `200` `{"alarm": <alarm object or null>}` (latest by `requested_at`, `id`) | `404`; `503` |
| `GET /anti-theft/{device}/alarms` | `200` `{"alarms": [<alarm object>]}` newest first | `404`; `503` |

## Device listener (port 8080), identity by client certificate fingerprint (ADR 0003)

### Commands

Delivered by the existing `GET /commands/{device}`, the command WebSocket and acknowledged by
`POST /commands/{device}/ack` with `{"id": <int>, "status": "ok"|"error"}`. Two new `type` values: `SOUND_ALARM` and
`STOP_ALARM`. Command JSON fields: `id` (integer), `type` (string), `alarm_id` (integer, present only for these two
types), `status` (`pending`, `sent`, `ok`, `error`), `created_at` (integer epoch ms). Other command types do not get
`alarm_id`.

Ack effects: `SOUND_ALARM` `ok` and alarm `pending` → `ringing`, `started_at` = ack time; `SOUND_ALARM` `error` →
alarm `error`; `STOP_ALARM` `ok` → alarm `stopped`; `STOP_ALARM` `error` → alarm unchanged; any ack of a terminal alarm
leaves it unchanged. An undelivered `SOUND_ALARM` is deleted 15 min (900000 ms, instant included) after `requested_at`;
a later ack of it is `404`. When the anti-theft mode closes, an active alarm gets a `STOP_ALARM` (or, if undelivered,
is stopped with `mode_ended`).

### Report: `POST /anti-theft-alarm/{device}/reports`

Request, JSON, at most 64 KiB, one of:

```json
{"type": "STOPPED", "alarm_id": 3, "reason": "timeout"}
{"type": "PIN_FAILED", "alarm_id": 3, "at": 1700000100000}
```

| Field | Type | Rule |
| --- | --- | --- |
| `type` | string | `STOPPED` or `PIN_FAILED`. |
| `alarm_id` | integer | `>= 1`. |
| `reason` | string | `STOPPED` only: `timeout`, `pin`, `mode_ended`. |
| `at` | integer | `PIN_FAILED` only: epoch ms, `>= 0`. |

Response `200`: `{"alarm_id": <integer>, "status": "<alarm status after>"}`.

| Status | Body | Cause |
| --- | --- | --- |
| `400` | `invalid report\n` | Not JSON, unknown `type`, missing or mistyped field, other `reason`, `alarm_id < 1`, `at < 0`. |
| `401` | as every device route | Identity missing, unknown or not enrolled; checked before the body is read. |
| `404` | `alarm not found\n` | Unknown alarm or an alarm of another device (identical). |
| `409` | `status conflict\n` | `STOPPED` on an alarm in `error` or `pending` with the order still undelivered; `PIN_FAILED` on `pending` with the order undelivered. |
| `503` | `database unavailable\n` | Database error, rolled back. |

Idempotency: `STOPPED` on a `ringing` alarm (or `pending` with the order delivered) → `stopped` with that reason, `200`;
on an already `stopped` alarm → `200`, unchanged. `PIN_FAILED` is stored once per `(alarm_id, at)`; a repeat is `200`
with no change.

## Examples

```text
POST /anti-theft/dev-a/alarm/sound -> 201
{"id":3,"activation_id":7,"status":"pending","requested_by":"panel","requested_at":1700000001000,
 "started_at":null,"ends_at":null,"ended_at":null,"stop_reason":null,"stop_request":null,"pin_failures":[]}

GET /commands/dev-a (fp-a) -> 200
{"commands":[{"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"sent","created_at":1700000001000}]}

POST /commands/dev-a/ack {"id":12,"status":"ok"} at 1700000005000 -> 200
{"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"ok","created_at":1700000001000}
alarm: status "ringing", started_at 1700000005000, ends_at 1700000905000

POST /anti-theft-alarm/dev-a/reports {"type":"PIN_FAILED","alarm_id":3,"at":1700000100000}
 -> 200 {"alarm_id":3,"status":"ringing"}
POST /anti-theft-alarm/dev-a/reports {"type":"STOPPED","alarm_id":3,"reason":"timeout"}
 -> 200 {"alarm_id":3,"status":"stopped"}
POST /anti-theft-alarm/dev-a/reports {"type":"STOPPED","alarm_id":3,"reason":"panel"} -> 400 invalid report
POST /anti-theft-alarm/dev-a/reports {"type":"STOPPED","alarm_id":99,"reason":"pin"} -> 404 alarm not found
```

# Contract: device information (`REQUEST_DEVICE_INFO`)

Shared by `server` (implements) and `locator` (consumes, in the next use case of #143). The `agent` module takes no part:
it never talks to the network. All values are fake examples. Times are Unix ms of the server clock. Error bodies are
plain text ending in `\n`.

## Command `REQUEST_DEVICE_INFO`

Delivered like any command: `GET /commands/{device}`, the command WebSocket, and the answer of
`POST /commands/{device}/ack` (existing routes, unchanged).

| Field | Type | Notes |
| --- | --- | --- |
| `id` | integer | command id |
| `type` | string | `"REQUEST_DEVICE_INFO"` |
| `request_id` | integer >= 1 | id of the information request; echo it in the reply |
| `status` | string | `pending` or `sent` |
| `created_at` | integer | Unix ms |

```json
{"id":12,"type":"REQUEST_DEVICE_INFO","request_id":9,"status":"sent","created_at":1700000000000}
```

Other command types do not carry `request_id`. Ack: `ok` leaves the request `pending`; `error` sets it `error`.
Ack rules (`200`, `404`, `409`) are those of the existing ack route. An undelivered command is voided (ack `404`) once
the request is answered.

## `POST /device-info/{device}/replies` (device listener, port 8080)

Identity: client certificate fingerprint header, as `POST /telemetry/{device}`. Request body (JSON object, max 64 KiB):

| Field | Type | Rule |
| --- | --- | --- |
| `request_id` | integer | required, >= 1 |
| `battery` | object or null | optional |
| `battery.level` | integer or null | 0..=100 |
| `battery.charging` | boolean or null | |
| `network` | object or null | optional |
| `network.type` | string or null | `wifi` or `mobile` |
| `network.generation` | string or null | `2G`, `3G`, `4G`, `5G`; only with `type` `mobile` |
| `operator` | string or null | 1..=64 characters |
| `sim` | object or null | optional |
| `sim.inserted` | boolean or null | |
| `sim.iccid` | string or null | 1..=32 characters; null/absent if `inserted` is `false` |
| `sim.number` | string or null | 1..=32 characters; null/absent if `inserted` is `false` |
| `imei` | string or null | 1..=32 characters |

Absent equals `null`. Unknown fields are ignored.

Response body (`201` and `200`), the stored reply:

| Field | Type |
| --- | --- |
| `id` | integer |
| `request_id` | integer |
| `activation_id` | integer or null |
| `received_at` | integer |
| `battery` | `{level: integer\|null, charging: boolean\|null}` |
| `network` | `{type: string\|null, generation: string\|null}` |
| `operator` | string or null |
| `sim` | `{inserted: boolean\|null, iccid: string\|null, number: string\|null}` |
| `imei` | string or null |

| Status | Case | Body |
| --- | --- | --- |
| `201` | request `pending`: reply stored, request becomes `answered` | the reply |
| `200` | request already `answered` (first reply wins, body data ignored) | the stored reply |
| `400` | invalid body (checked before the request look-up) | `invalid reply\n` |
| `401` | identity failure (identical to telemetry, before the body is read) | as telemetry |
| `404` | unknown request or another device's (identical) | `request not found\n` |
| `409` | request in `error` | `status conflict\n` |
| `503` | database failure, nothing stored | `database unavailable\n` |

Idempotency: retrying the same reply is safe (`200`, first wins). The reply does not touch `last_contact`, status,
samples or fixes. The route never exists on the panel listener.

Example:

```text
POST /device-info/dev-a/replies   (fingerprint fp-a)
{"request_id":9,"battery":{"level":57,"charging":true},"network":{"type":"mobile","generation":"4G"},
 "operator":"Operador de ejemplo","sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},
 "imei":"000000000000000"}
-> 201 {"id":4,"request_id":9,"activation_id":7,"received_at":1700000060000,"battery":{"level":57,"charging":true},
        "network":{"type":"mobile","generation":"4G"},"operator":"Operador de ejemplo",
        "sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},"imei":"000000000000000"}
{"request_id":9}                       -> 200 the same stored reply
{"request_id":9,"battery":{"level":101}} -> 400 invalid reply
{"request_id":99999}                   -> 404 request not found
```

## Panel routes (panel listener, port 8081; no locator involvement)

| Route | Success | Errors |
| --- | --- | --- |
| `POST /anti-theft/{device}/device-info/request` | `201` request (new) or `200` request (already `pending`) | `409` `el modo antirrobo no está activo\n`, `404 device not found\n`, `503` |
| `GET /anti-theft/{device}/device-info` | `200` `{"request": Request\|null, "reply": Reply\|null}` | `404`, `503` |
| `GET /anti-theft/{device}/device-info/replies` | `200` `{"replies": [Reply]}` newest first | `404`, `503` |

`Request`: `{"id":9,"status":"pending","requested_by":"server","requested_at":1700000000000,"ended_at":null}` with
`id` integer, `status` `pending|answered|error`, `requested_by` `server|panel`, `requested_at` integer, `ended_at`
integer or null (null only while `pending`). `Reply` is the response body above.

Ordering: one `pending` request per device at most; created on a new activation and by the panel route; never expires.

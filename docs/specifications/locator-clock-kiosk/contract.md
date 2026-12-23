# Contract: locator clock kiosk

The locator consumes the server API of #127 (`../lock-schedules/`). The server is not changed by this issue; this file
fixes the shapes the locator depends on, so each side can be tested against it. Device API listener (port 8080), device
identified by the client certificate (ADR 0003); there is no bearer token.

## 1. `GET /lock-schedules/{device_id}`

Path parameter `device_id`: string (example `device-test-1`).

Response `200`, `Content-Type: application/json`:

| Field | Type | Rules |
| --- | --- | --- |
| `schedules` | array of schedule | May be empty (no schedules). |
| `schedules[].days` | array of string | Non-empty; each one of `mon`,`tue`,`wed`,`thu`,`fri`,`sat`,`sun`. |
| `schedules[].start` | string | `HH:MM`, 24 h, `00:00`..`23:59`, device local time. |
| `schedules[].end` | string | Same format; different from `start`. `start > end` means the slot ends the next day. |
| `schedules[].enabled` | boolean | `false` produces no boundary. |

Example response:

```json
{"schedules": [{"days": ["mon", "tue"], "start": "22:00", "end": "07:00", "enabled": true}]}
```

Empty set: `{"schedules": []}`. Unknown extra fields are ignored.

Errors: any status other than `200`, a transport error, or a body that does not parse to exactly this shape (invalid
day, bad time, `start == end`, empty `days`, not JSON) is a failed fetch for the locator: stored schedules and order are
left untouched, and no error is shown to the person. The request is idempotent and read-only; the locator never retries
on its own beyond the next service start or `RELOAD_LOCK_SCHEDULES`.

## 2. Command messages (WebSocket text frame and `GET /commands/{device_id}` items)

| Field | Type | Rules |
| --- | --- | --- |
| `id` | integer | Unique per command; used for ack and de-duplication. |
| `type` | string | `LOCK`, `UNLOCK`, `RELOAD_LOCK_SCHEDULES` (plus existing types). |
| `reason` | string, optional | Only on `LOCK`/`UNLOCK`: `schedule` or `manual`. Absent or unknown behaves the same. |
| `status` | string | `sent`. |
| `created_at` | integer | Unix milliseconds. |

Examples:

```json
{"id": 7, "type": "LOCK", "reason": "manual", "status": "sent", "created_at": 1767600000000}
{"id": 8, "type": "UNLOCK", "reason": "schedule", "status": "sent", "created_at": 1767600000000}
{"id": 9, "type": "RELOAD_LOCK_SCHEDULES", "status": "sent", "created_at": 1767600000000}
```

Behaviour: `LOCK` / `UNLOCK` set a persisted order that lasts until the next schedule boundary; `RELOAD_LOCK_SCHEDULES`
fetches section 1 and replaces the stored set. Unknown fields are ignored.

## 3. Ack (unchanged)

Sent after the command is applied, over the WebSocket, falling back to HTTP:

```json
{"id": 7, "status": "ok"}
{"id": 7, "status": "error"}
```

`error` when the kiosk could not be shown (overlay permission missing, Android refuses the start), when the fetch of
`RELOAD_LOCK_SCHEDULES` fails, or when the handler is absent. A command already done (same `id`) is acked again with the
recorded result and not applied twice. Commands apply in arrival order; a later `LOCK`/`UNLOCK` replaces an earlier one.

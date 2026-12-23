# Contract: call policy as consumed by the locator

Origin: issue #133. The server side already exists on `main` (issue #131). This change adds no endpoint and changes no
server behaviour. The locator is the only component built; this file fixes what it depends on, so that the locator
tests can be written against it alone.

Both routes are on the device listener (port 8080). The device is identified by the client certificate fingerprint the
edge forwards (ADR 0003); there is no token, and the locator sends no extra header, query or body.

## GET /policies/{device}/call

`{device}` is the device id of the enrolment (string, path segment).

Response `200`, `Content-Type: application/json`:

| Field | Type | Rules |
| --- | --- | --- |
| `mode` | string | One of `OFF`, `ALL_CONTACTS`, `EXPLICIT_LIST`. |
| `allowed_numbers` | array of string | At most 1000 items; each a valid E.164 number (`+`, 2 to 15 digits, first digit not `0`). May be empty. |
| `default_region` | string | Exactly two ASCII uppercase letters (e.g. `ES`). |

Unknown extra fields are ignored by the locator.

Example response:

```json
{"mode": "EXPLICIT_LIST", "allowed_numbers": ["+34600000001", "+15555550101"], "default_region": "ES"}
```

```json
{"mode": "OFF", "allowed_numbers": [], "default_region": "ES"}
```

Locator behaviour by outcome (idempotent, safe to repeat; a read only):

| Outcome | Locator result |
| --- | --- |
| `200` and a body with the shape above | The policy is saved and put in force. |
| `200` with an invalid body (not JSON, empty, wrong type, missing field, bad number, bad region, unknown mode) | Treated as a failure: the saved policy is kept. |
| Any other status (`4xx`, `5xx`), timeout or network error | Failure: the saved policy is kept. |

The locator never retries by itself; the next fetch is the next service start or the next `UPDATE_CALL_POLICY`.

## Command `UPDATE_CALL_POLICY`

Delivered over the existing command channel (WebSocket, or pending commands on connect), as the other commands:

| Field | Type | Rules |
| --- | --- | --- |
| `id` | string | Command id, unique per command. |
| `type` | string | `UPDATE_CALL_POLICY`. |

The command carries no policy: the locator reacts by doing the `GET` above.

Example: `{"id": "cmd-0001", "type": "UPDATE_CALL_POLICY"}`

## Ack

The existing ack, unchanged: `{"id": "<command id>", "status": "ok" | "error"}`.

| Situation | `status` |
| --- | --- |
| The `GET` succeeded and, if the mode is not `OFF`, the call-screening role is held | `ok` |
| The `GET` failed or returned an invalid body (policy unchanged) | `error` |
| The `GET` succeeded, the mode is not `OFF`, and the role is not held (the policy is saved anyway) | `error` |

Ordering and idempotency: the locator persists each handled `id` with its status. A repeated `id` is not applied again
and is acked again with the stored status, `ok` or `error`. Commands are handled one at a time, in arrival order.

Examples: `{"id": "cmd-0001", "status": "ok"}`, `{"id": "cmd-0002", "status": "error"}`

# Contract: lock page of the panel

The only component that changes is `server`. This file fixes the panel HTTP contract the lock page uses, so that the
page and the server can be tested against it. All routes are on the panel listener (port 8081); none exists on the
device listener, where each answers `404`. Times are Unix milliseconds (integer). `{device}` is the device id,
percent-encoded in the URL.

## `GET /lock/{device}`

Response `200`, `Content-Type: text/html; charset=utf-8`, same headers and CSP as `/map/{device}`. Served for any id.
Assets: `GET /static/lock.js`, `GET /static/lock.css` (`200`). Idempotent.

## `GET /policies/{device}/lock-schedules`

Response `200` `application/json`:

```json
{ "schedules": [ { "days": ["mon", "tue"], "start": "22:00", "end": "06:00", "enabled": true } ] }
```

Fields: `days` array of string (`mon`,`tue`,`wed`,`thu`,`fri`,`sat`,`sun`, week order), `start` string `HH:MM`,
`end` string `HH:MM`, `enabled` boolean. Empty set: `{"schedules": []}`. `404` unknown device. `503` database fault.

## `PUT /policies/{device}/lock-schedules`

Request `application/json`: the same body as the `200` above (`{"schedules": [...]}`; the empty list clears).
Response `200`: the saved set, same shape. `400` with a text body for an invalid set. `404` unknown device. `503`
database fault. Idempotent: the same body gives the same stored set.

## `POST /policies/{device}/lock` and `POST /policies/{device}/unlock`

No request body. Response `201` (new command) or `200` (existing command reused) with the command:

```json
{ "id": 9, "type": "LOCK", "reason": "manual", "status": "sent", "created_at": 1700000000000 }
```

Fields: `id` integer, `type` `LOCK`|`UNLOCK`, `reason` `manual`|`schedule`, `status`
`pending`|`sent`|`ok`|`error`, `created_at` integer. `status` `sent` means delivered to the connected device;
`pending` means queued until it connects. `404` unknown device. `503` database fault. These routes are unchanged by
this change.

## `GET /policies/{device}/lock-state` (changed)

Response `200` `application/json`, `Cache-Control` as before. Fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `state` | `"LOCKED"` or `"NORMAL"` | Confirmed state. |
| `origin` | `"SCHEDULE"`, `"MANUAL"` or `null` | Origin of the confirmed lock; `null` if never confirmed. |
| `since` | integer or `null` | Time of the confirmation; `null` with `origin`. |
| `desired` | `"LOCKED"` or `"NORMAL"` | Desired state. |
| `last_command` | object or `null` (new, always present) | Last `LOCK`/`UNLOCK` command, any reason and status; `null` if none. |

`last_command` fields (all always present): `id` integer, `type` `"LOCK"`|`"UNLOCK"`, `reason`
`"manual"`|`"schedule"`, `status` `"pending"`|`"sent"`|`"ok"`|`"error"`, `created_at` integer, `acked_at` integer or
`null`. `acked_at` is the server time of the ack that moved the command to `ok` or `error`; `null` for `pending`,
`sent` and for rows acked before this change. A repeated or rejected ack does not change it.

Example with a command:

```json
{ "state": "LOCKED", "origin": "MANUAL", "since": 1700000005000, "desired": "LOCKED",
  "last_command": { "id": 9, "type": "LOCK", "reason": "manual", "status": "ok",
                    "created_at": 1700000000000, "acked_at": 1700000005000 } }
```

Example without commands:

```json
{ "state": "NORMAL", "origin": null, "since": null, "desired": "NORMAL", "last_command": null }
```

Example, command sent and not acked:

```json
{ "state": "NORMAL", "origin": null, "since": null, "desired": "LOCKED",
  "last_command": { "id": 10, "type": "LOCK", "reason": "schedule", "status": "sent",
                    "created_at": 1700000100000, "acked_at": null } }
```

Errors: `404` unknown device, `503` database fault (also for an unknown stored command value). Read-only and
idempotent. Compatibility: one added field; clients that ignore unknown fields are unaffected.

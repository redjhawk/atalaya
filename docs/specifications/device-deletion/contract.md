# Contract: delete a device from the panel (issue #117)

Parties: the panel server (`server`, panel listener, port 8081) and the panel page it serves (`server/static/devices.js`).
The device API (port 8080) takes no part. No Android app change is needed: the change is one component, `server`.

## `GET /devices` (panel listener) — changed

Response `200`, header `Cache-Control: no-store`, `Content-Type: application/json`:

| Field | Type | Meaning |
| --- | --- | --- |
| `devices` | array of device | ordered by name ignoring ASCII case, then id (unchanged) |
| `devices[].id` | string | device id |
| `devices[].name` | string | device name |
| `devices[].revoked` | boolean | fingerprint is null |
| `devices[].last_contact` | integer or null | Unix ms of the last accepted batch |
| `devices[].deletable` | boolean | new: true when `now - COALESCE(last_contact, created_at) > 7 days` (604800000 ms, strictly greater) |

`now` is the server clock, read once per request. A fingerprint is never returned. Error: `503` body `database unavailable\n`.

Example:

```json
{"devices":[{"id":"dev-a","name":"Phone A","revoked":false,"last_contact":1700000000000,"deletable":true}]}
```

## `POST /devices/{device}/delete` (panel listener only) — new

- Path parameter `device`: string, percent-encoded device id.
- Request: no body, no required headers, no fingerprint header. Body and headers are ignored.
- The route does not exist on the device listener: any request there answers `404`.
- Atomic: the check and the deletion run in one write transaction (`BEGIN IMMEDIATE`).
- Deletes, in order, rows of `fixes`, `samples`, `commands` (acks included) for the device, then the `devices` row. Nothing
  is kept. After the commit the device's open command connection is closed.
- Idempotency: not idempotent by status. The first success answers `204`; a repeat answers `404`.

| Status | Body | Cause |
| --- | --- | --- |
| `204 No Content` | empty | device existed, was deletable, was deleted |
| `404 Not Found` | `device not found\n` | no such device, already deleted, or undecodable id |
| `409 Conflict` | `device not deletable\n` | device exists with last contact (else creation) 7 days ago or less; nothing written |
| `503 Service Unavailable` | `database unavailable\n` | any database error; the transaction is rolled back, nothing deleted |

Examples:

```
POST /devices/dev-a/delete HTTP/1.1          -> 204 (empty body)
POST /devices/dev-a/delete HTTP/1.1          -> 404 device not found
POST /devices/dev-recent/delete HTTP/1.1     -> 409 device not deletable
```

## Page behaviour against the contract

- Button **Suprimir** only for `deletable === true`. After the confirmation the page sends `POST /devices/<encodeURIComponent(id)>/delete`.
- `204` → reload `GET /devices`. Any other status or network failure → message «No se ha podido suprimir el device.» and reload.

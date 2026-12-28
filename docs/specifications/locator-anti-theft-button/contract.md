# Contract: anti-theft status and activation on the device API (issue #150)

Shared by `server` (provides both routes) and `locator` (calls both). Only the device API listener (port 8080, behind
the edge) serves these routes; the panel listener answers `404` for them. Identity is ADR 0003: the client certificate
fingerprint that the edge forwards in the configured request header; the locator sends no other credential, no body and
no extra header. `{device}` is the device id (path segment, percent-encoded by the client). All timestamps are Unix
epoch milliseconds (JSON integers). Ids and values below are fake examples.

The server never has a route for the device to deactivate or renew: `POST /anti-theft-status/{device}/deactivate` and
`POST /anti-theft-status/{device}/renew` answer `404` on the device API. The locator never calls them.

## Object

Both routes answer success with the same object, exactly these two fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `active` | boolean | `true` when the device has a current activation at the server's clock |
| `ends_at` | integer or `null` | end of the current activation (ms); `null` if and only if `active` is `false` |

`ends_at` is always present (never omitted). `Content-Type: application/json`.

## `GET /anti-theft-status/{device}`

Request: no body. Idempotent, writes nothing, does not update the device's last contact.

| Status | Body | Cause |
| --- | --- | --- |
| `200 OK` | the object | identity accepted |
| `401 Unauthorized` | same bytes as `POST /telemetry/{device}` for the same case | no fingerprint header, unknown fingerprint, fingerprint of another device, unknown `{device}`, revoked device |
| `503 Service Unavailable` | plain text ending in `\n` | database failure |

Examples:

```
GET /anti-theft-status/device-example-1
-> 200 {"active":false,"ends_at":null}
-> 200 {"active":true,"ends_at":1893499500000}
```

## `POST /anti-theft-status/{device}/activate`

Request: no body needed; a body, if sent, is ignored. Not retried by the locator.

| Status | Body | Cause |
| --- | --- | --- |
| `201 Created` | the object with `active` `true` | no current activation: one was created (ends 1 hour after the request), one event `ACTIVATED` with `by` `device` |
| `200 OK` | the object with `active` `true` | an activation already current (from the panel or the device): nothing created, extended or logged; `ends_at` is the current one |
| `401 Unauthorized` | as above | same five identity cases; nothing is created |
| `503 Service Unavailable` | plain text ending in `\n` | database failure; nothing half-done |

Idempotency and ordering: repeating `activate` while the activation is current answers `200` with the same `ends_at`
and never extends it. Two simultaneous activations (from the device and the panel, or two from the device) leave one
activation: exactly one answer is `201`, the others `200`, all with the same `ends_at`. A later `GET` returns the same
`active` and `ends_at` as the `201`/`200` answer, until the activation ends or the panel deactivates it.

Examples:

```
POST /anti-theft-status/device-example-1/activate        (no current activation, clock 1893495900000)
-> 201 {"active":true,"ends_at":1893499500000}

POST /anti-theft-status/device-example-1/activate        (10 minutes later)
-> 200 {"active":true,"ends_at":1893499500000}

POST /anti-theft-status/device-example-1/activate        (no fingerprint header)
-> 401 (identical to POST /telemetry/device-example-1 without header)
```

## Client rules (locator)

- Success is only `200` (query), and `201` or `200` (activation), with a body that parses as the object and whose
  fields are consistent (`active` `true` needs an integer `ends_at`; `active` `false` needs `null`). Any other status,
  a timeout (15 s for the whole call), a connection failure or an unparseable or inconsistent body is a failure.
- A failure is never retried automatically and is never stored for later.

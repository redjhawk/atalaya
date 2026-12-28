# Contract: anti-theft alerts, device API (server ↔ locator)

Origin: issue #151. Functional rules: `functional.md` (this folder; `FR-ANTIALERT`). Both components are built against
this file only; every value in the examples is fake. The panel routes and the panel page are internal to the `server`
component and are not part of this contract.

Common rules:

- Listener: the device API only (ADR 0003). On the panel listener both routes answer `404 Not Found`.
- Identity: the edge forwards the client certificate fingerprint in the configured header; the server resolves it to the
  device and requires it to be the `{device}` of the path. Any failure (no header, unknown fingerprint, another device's
  fingerprint, device gone) is `401 Unauthorized` with the plain-text body `unauthorized\n`, identical to
  `POST /telemetry/{device}`.
- Database failure: `503 Service Unavailable`, body `database unavailable\n`, nothing changed.
- Times are integers: Unix ms. `at` of an event is server clock; `at` inside `sms`/`call` is device clock.
- Plain-text bodies end in `\n`. JSON bodies are UTF-8, `Content-Type: application/json`. Responses carry no field not
  listed here; requests may not carry fields not listed (`400`).
- Numbers are E.164, Spain `^\+34[6-9][0-9]{8}$` or France `^\+33[1-9][0-9]{8}$`.
- An event is identified by `(activation_id: integer, type: string, at: integer)`; `type` is one of `ACTIVATED`,
  `RENEWED`, `DEACTIVATED`, `EXPIRED`.

## 1. `GET /anti-theft-alerts/{device}`

Request: no body, no query. Does not change anything (not even the last contact).

`200 OK`:

| Field | Type | Meaning |
| --- | --- | --- |
| `device_name` | string | Name given at enrolment. |
| `activation_id` | integer or `null` | Id of the vigente activation; `null` without one. |
| `active` | boolean | `true` with a vigente activation. |
| `ends_at` | integer or `null` | End of the vigente activation; `null` without one. |
| `numbers` | array of `{name: string, number: string}` | The alert numbers, in call order; `[]` if none. |
| `pending` | array of `{activation_id: integer, type: string, at: integer}` | Events with at least one recipient for which no result was accepted yet, ordered by `at` then registration order. |

```json
{ "device_name": "Móvil de ejemplo", "activation_id": 7, "active": true, "ends_at": 1700003900000,
  "numbers": [ { "name": "Ejemplo A", "number": "+34600000000" },
               { "name": "Ejemplo B", "number": "+33600000000" } ],
  "pending": [ { "activation_id": 7, "type": "ACTIVATED", "at": 1700000000000 } ] }
```

Without activation and numbers:

```json
{ "device_name": "Móvil de ejemplo", "activation_id": null, "active": false, "ends_at": null,
  "numbers": [], "pending": [] }
```

Errors: `401`, `503`.

## 2. `POST /anti-theft-alerts/{device}/results`

Request body (at most 64 KiB):

| Field | Type | Rule |
| --- | --- | --- |
| `activation_id` | integer | With `type` and `at`, the event of this device. |
| `type` | string | One of the four types. |
| `at` | integer | The event's `at`. |
| `results` | array of result, 1 to 20 elements | Two elements may not have the same `number`. |

Result element, exactly these keys, with at least one of `sms` and `call`:

| Field | Type | Rule |
| --- | --- | --- |
| `name` | string | 1 to 50 characters after trimming; stored trimmed. |
| `number` | string | E.164 as above. |
| `sms` | status object, optional | |
| `call` | status object, optional | |

Status object, exactly `status`, `at`, `reason`:

| `status` | `at` | `reason` | Applies to |
| --- | --- | --- | --- |
| `sent` | integer, device time the SMS was handed to the network | `null` | `sms` only |
| `done` | integer, device time dialing started | `null` | `call` only |
| `failed` | integer, device time of the attempt | one of `no_service`, `radio_off`, `no_permission`, `error` | `sms` and `call` |
| `not_sent_offline` | `null` | `null` | `sms` and `call` |

`pending` is never accepted. `at` must be an integer ≥ 0 where an integer is required, and `null` where `null` is
required.

Semantics:

- The event must exist for this device, else `404`. An accepted request sets, for each `number` of `results`, the state
  of the keys it brings (`sms`, `call` or both) and leaves the other key as it was; repeating a request leaves the same
  state; a later different result for the same number replaces the earlier one.
- A `number` that is not a recipient of the event is appended last to the event's recipients with the received `name`
  and `pending` in the key it did not bring (FR-ANTIALERT-034). A `number` that is a recipient keeps the name it was
  registered with.
- Once the request is accepted, the event leaves `pending` of route 1 for good, even if other recipients are still
  `pending`.
- All or nothing: a rejected request changes nothing.

`200 OK`: the event as the panel shows it (FR-ANTIALERT-023), with exactly `type`, `at` and `recipients`; each recipient
exactly `name`, `number`, `sms`, `call`, and each of the two exactly `status`, `at`, `reason` as above (`pending` has
`at` and `reason` `null`).

Request:

```json
{ "activation_id": 7, "type": "ACTIVATED", "at": 1700000000000,
  "results": [ { "name": "Ejemplo A", "number": "+34600000000",
                 "sms": { "status": "sent", "at": 1700000004000, "reason": null } },
               { "name": "Ejemplo B", "number": "+33600000000",
                 "sms":  { "status": "failed", "at": 1700000005000, "reason": "no_service" },
                 "call": { "status": "done", "at": 1700000006000, "reason": null } } ] }
```

Response:

```json
{ "type": "ACTIVATED", "at": 1700000000000,
  "recipients": [
    { "name": "Ejemplo A", "number": "+34600000000",
      "sms":  { "status": "sent", "at": 1700000004000, "reason": null },
      "call": { "status": "pending", "at": null, "reason": null } },
    { "name": "Ejemplo B", "number": "+33600000000",
      "sms":  { "status": "failed", "at": 1700000005000, "reason": "no_service" },
      "call": { "status": "done", "at": 1700000006000, "reason": null } } ] }
```

Offline example (an older event not alerted):

```json
{ "activation_id": 7, "type": "RENEWED", "at": 1700000300000,
  "results": [ { "name": "Ejemplo A", "number": "+34600000000",
                 "sms":  { "status": "not_sent_offline", "at": null, "reason": null },
                 "call": { "status": "not_sent_offline", "at": null, "reason": null } } ] }
```

Errors:

| Code | Body | Cause |
| --- | --- | --- |
| `400` | `invalid result: <cause>\n` | Not JSON of this shape, a missing, extra or wrongly typed key, a bad `type`, an empty or more-than-20 `results`, a repeated `number`, a number or name that is not valid, a status/`at`/`reason` combination not in the table, `pending`, body over 64 KiB. Nothing changed. |
| `401` | `unauthorized\n` | Identity. |
| `404` | `event not found\n` | No event with that `(activation_id, type, at)` in this device (another device's event included). |
| `503` | `database unavailable\n` | Database failure. |

The locator treats `200` as stored; `404` as "the server has not registered that event (yet)", to retry later
(FR-ANTIALERT-052); `400` as final for that body (drop it); `401`, `503`, a network failure or any other code as "try
again later".

## 3. Command `RELOAD_ANTI_THEFT`

Created by the server for the device on every registered event (activate, from the panel or the device; renew; deactivate; expiry) and on every
accepted `PUT` of the alert numbers, unless the device already has one in `pending`. It travels as any command: listed
by `GET /commands/{device}`, sent over `/ws/{device}`, confirmed with the ack of `POST /commands/{device}/ack`. It has
exactly `id` (integer), `type` (`"RELOAD_ANTI_THEFT"`), `status` (`pending`, `sent`, `ok` or `error`) and `created_at`
(integer, no `reason`):

```json
{ "id": 42, "type": "RELOAD_ANTI_THEFT", "status": "sent", "created_at": 1700000001000 }
```

The locator answers it by querying route 1 and acks `{"id": 42, "status": "ok"}` after a `200` answer, `"error"`
otherwise. A locator that does not know the type acks `error` (as for any unknown type).

Ordering and idempotency: `pending` is the only source of what the locator has to alert; the command only prompts a
query. Querying twice is harmless; results are idempotent (route 2).

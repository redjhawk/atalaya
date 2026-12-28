# Contract: anti-theft notice, state and tracking state (#146)

Shared by the `server` and `locator` components. The server side is in `../anti-theft-mode/technical.md` and
`../tracking-status/technical.md`; the locator side in `technical.md` (this folder). Each side is built and tested
against this file only. All values below are obvious examples (ids, times, device name). Times are Unix ms.
Everything not listed here is unchanged (`GET /commands/{device}`, the command connection, acks, the batch).

Identity of every device route (ADR 0003): the device listener, the client certificate fingerprint the edge forwards.
A failure of identity is `401` with the body `unauthorized\n`, as for telemetry.

## 1. `GET /anti-theft-status/{device}` (device listener, exists since #145)

Request: no body, no query. `{device}` is the enrolled device name.

| Status | Body | When |
| --- | --- | --- |
| `200` | JSON object, exactly the two fields below, `Content-Type: application/json` | identity accepted |
| `401` | `unauthorized\n` | identity rejected (also a path `{device}` that is not the identity's device) |
| `503` | `database unavailable\n` | database fault |

Fields of the `200` body:

| Field | Type | Meaning |
| --- | --- | --- |
| `active` | boolean | `true` when the device has a vigente activation at the server's clock |
| `ends_at` | integer or `null` | server time (Unix ms) when the activation ends; `null` exactly when `active` is `false`; always present |

Examples:

```json
{"active": true, "ends_at": 1800003600000}
```

```json
{"active": false, "ends_at": null}
```

The locator treats the answer as valid only when it is `200` and the body is a JSON object with a boolean `active` and
an `ends_at` that is an integer or `null`. Anything else (another status, a missing key, a wrong type, a body that is
not JSON, a network error) is a failed query. The query is idempotent and has no side effect on the server: it does not
update the device's last contact and creates no command.

## 2. Command `ANTI_THEFT_CHANGED`

A command like any other (`id`, `type`, `status`, `created_at`), delivered by the existing channels:

- over the command connection (`/ws/{device}`) as one text message, within 1 s of its creation when the connection is
  open, and then it is `sent`;
- otherwise, when the connection opens (the pending ones) or in the list of `GET /commands/{device}`, in `sent`.

Exactly four fields, in this order, and no others (no `reason`, no `active`, no `ends_at`):

| Field | Type | Value |
| --- | --- | --- |
| `id` | integer >= 1 | command id, unique in the server |
| `type` | string | `ANTI_THEFT_CHANGED` |
| `status` | string | `sent` when delivered (`pending` is never seen by the device) |
| `created_at` | integer | server time (Unix ms) of its creation |

Message example (connection) and list example (HTTP):

```json
{"id": 7, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000000000}
```

```json
{"commands": [{"id": 8, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000100000}]}
```

When the server creates it: when the panel or the device (`POST /anti-theft-status/{device}/activate`, #150) activates and
a new activation is created (`201`), and when the panel renews (`200`) or deactivates (`200`). Not when an activate
answers `200` with the existing one, not on a rejected request
(`404`, `409`, `503`), not on a panel read, not when an activation expires (also the one the server records at start),
and not on the device's query. The server creates none while the device already has an `ANTI_THEFT_CHANGED` in
`pending`: a device that was offline for several changes receives one. A command confirmed (`ok` or `error`) or `sent`
does not count: the next change creates a new one with a new `id`.

The command carries no state: the device asks for it (section 1) after receiving it.

## 3. Ack of `ANTI_THEFT_CHANGED`

The device confirms the command with the existing ack, once per `id`, over the connection or, when the connection is not
open, by `POST /commands/{device}/ack`:

```json
{"id": 7, "status": "ok"}
```

- `ok`: the device obtained a valid answer to section 1 with `200` and applied it.
- `error`: the query failed (section 1).

The server's ack rules are unchanged: only a `sent` command takes an ack; the same status again is accepted without
change; the other final status is `409`; an unknown id is `404`. The locator answers a command it already answered with
the same `id` by repeating its first ack, without a new query.

## 4. Tracking state `anti_theft` in a sample

`samples[].tracking.state` of `POST /telemetry/{device}` admits a fifth value, `anti_theft` (case-sensitive), with no
`since`. The values are `moving`, `still`, `reduced`, `no_permission`, `anti_theft`. Rules unchanged: `since` only with
`still`; a `since` with `anti_theft`, or a `state` outside the five values (also `ANTI_THEFT`, `stealth`), makes the
whole batch invalid: `400`, nothing stored (no fix, no sample).

Request example (a batch with a point of the high-frequency tracking and the sample of entering it):

```json
{
  "fixes": [{"id": "fx-0001", "lat": 10.0, "lon": 20.0, "acc": 5.0, "ts": 1800000030000, "prov": "fused"}],
  "samples": [{
    "id": "sm-0001", "ts": 1800000000000,
    "battery": {"level": 80, "charging": false},
    "network": {"type": "wifi", "signal": -60},
    "tracking": {"state": "anti_theft"}
  }]
}
```

Response: `200` with the confirmation of the ids, as today: `{"fixes": ["fx-0001"], "samples": ["sm-0001"]}`.

Invalid example (`400`, nothing stored): `"tracking": {"state": "anti_theft", "since": 1800000000000}`.

`GET /status/{device}` (panel listener) returns the state of the latest sample as stored:
`{"last_contact": 1800000031000, "sample": {…, "tracking": {"state": "anti_theft"}}}`; `tracking` has no `since` and is
absent when the latest sample has none (unchanged rule).

## 5. Fixes of the high-frequency tracking

No contract change: each point is a normal fix of the batch (`fixes[]`, own `id`, no sample for it), stored in `fixes`
and returned by `GET /locations/{device}?from&to` in order of `ts`, also when several are at the same place.

## 6. Ordering and idempotency summary

| Rule | Detail |
| --- | --- |
| Command then state | The server commits the change and its command together, then pushes the command; a query made after receiving it sees the committed state. |
| No state in the command | The device never infers `ends_at` from a command; only section 1 gives it. |
| Query repeatable | Any number of queries gives the same answer until the next change or the end. |
| One pending | At most one `ANTI_THEFT_CHANGED` `pending` per device; it never blocks another command type, and no other type blocks it. |
| Expiry silent | The end of an activation creates no command; the device leaves by its own clock (`ends_at`). |

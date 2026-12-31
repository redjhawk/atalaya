# Atalaya Server

Rust/Axum API and web interface backed by SQLite.

Component responsibilities:

- telemetry and location persistence,
- command queue and acknowledgements,
- WebSocket delivery,
- map and device status UI,
- signed package release metadata.

The release target is `x86_64-unknown-linux-musl` for the T310.

## Current state

The server starts, creates and migrates its SQLite database, and answers a health check. The operator enrols a device from the command line, and the enrolled device stores batches of fixes and battery and network samples through `POST /telemetry/{device}`, without duplicates on a resend, authenticated by its certificate fingerprint (ADR 0003). The panel's root lists the enrolled devices, each opening its map. The panel lists a device's fixes by time range and shows them on a map: the last position of a day, its accuracy and time, and the day's trace. From the panel, a fresh fix can be requested with the map's «Actualizar ahora» button: it becomes a command that reaches the device at once over its command connection (a WebSocket) when it is connected, or waits until the device connects or takes it with `GET /commands/{device}`; the device confirms it with an ack, and the map shows the new fix when it arrives.

It runs two listeners, both on the loopback interface only:

- the **device API**, reached through the hostname that requires mTLS;
- the **panel**, reached through the hostname behind an interactive login.

They are separate because the certificate fingerprint header is only trusted on the device listener (ADR 0003). The server refuses to start if both are given the same port.

`GET /healthz` on either listener returns `200` when the database answers a query and `503` when it does not.

## Device enrolment

Enrolment is manual and on site: there is no enrolment route on any listener. The same binary, with arguments, changes the database at `ATALAYA_DATABASE_PATH` (created and migrated when missing) and exits; it never opens a listener. A running server sees the change on its next request, without a restart.

```sh
atalaya-server device add phone-1 "Móvil de ejemplo" aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
atalaya-server device set-fingerprint phone-1 bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
atalaya-server device revoke phone-1
```

- **id**: 1 to 64 characters `a-z`, `0-9` or `-`, not starting with `-`.
- **name**: 1 to 100 characters, not only spaces.
- **fingerprint**: the SHA-256 of the client certificate, 64 hex digits without separators. Stored lowercase, the form the edge forwards. One fingerprint belongs to one device; a revoked one is free again.

`set-fingerprint` and `revoke` keep the device's name, fixes and last contact. A revoked device is rejected until it gets a fingerprint again.

To re-enrol a device that lost its identity (its key and certificate are destroyed when the locator is uninstalled), replace its key on the device and run `set-fingerprint`, not `add`: it keeps the device's history. Step by step: `docs/OPERATIONS.md`, section 2, "Re-enrolar".

Exit codes: `0` with one confirmation line on stdout; `2` for wrong arguments (the usage is printed) or invalid values; `1` for an existing id, an unknown id, a fingerprint taken by another device, or a configuration or database error.

## Telemetry intake: POST /telemetry/{device}

Device listener only; the panel has no telemetry route (`404`). This section is the contract the locator follows to empty its offline queue. The body is a batch with two lists, `fixes` and `samples`; an absent list is an empty one. Every item carries an `id` chosen by the device.

```json
{
  "fixes": [
    { "id": "fix-0001", "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }
  ],
  "samples": [
    {
      "id": "sample-0001",
      "ts": 1700000000000,
      "battery": { "level": 72, "charging": false },
      "network": { "type": "mobile", "signal": -90 },
      "tracking": { "state": "still", "since": 1699999400000 }
    }
  ]
}
```

The values of the example are fake.

| Field | Rule |
| --- | --- |
| `fixes`, `samples` | Lists of 0 to 500 items each. Optional, but the batch has at least one fix or one sample. |
| `id` (fix and sample) | 1 to 64 characters `A-Z`, `a-z`, `0-9`, `-` or `_`. Case-sensitive. Not repeated within the same list. |
| `lat` | Number in [-90, 90]. |
| `lon` | Number in [-180, 180]. |
| `acc` | Number ≥ 0, metres. |
| `ts` (fix and sample) | Integer > 0: Unix ms, device clock, when the reading was taken. |
| `prov` | `gps`, `fused` or `network`. |
| `battery` | Object with `level`, an integer in [0, 100] (percent), and `charging`, `true` or `false`. |
| `network` | Object with `type`: `wifi`, `mobile` or `none`; and `signal`, an integer in [-150, 0] dBm, optional with `wifi` and `mobile`. With `none`, `signal` must be absent: a `null` counts as present. |
| `tracking` (sample) | Optional; older locators omit it. Object with `state`: `moving`, `still`, `reduced`, `no_permission` or `anti_theft` (case-sensitive); and `since`, an integer > 0 (Unix ms, device clock, when the device stopped), required with `still` and absent with every other state. |

Every field is required unless the table says otherwise. Unknown fields, at any level, are ignored and not stored. The body is at most 1 MiB.

Idempotency: an `id` already received for the device is not stored again and keeps its first values and reception time; fix ids and sample ids are independent of each other, and each device has its own. They stay known after a fingerprint change or a restart, but only while their row is not purged by the retention: a resent id whose row was purged is stored again. A batch whose ids were partly received stores only the new ones.

| Status | When |
| --- | --- |
| `200` | The fingerprint header is exactly the one enrolled for `{device}` and the batch is valid. New items are stored with the reception time, which also becomes the device's last contact. The body is `{"fixes":[…],"samples":[…]}` (`application/json`): every `id` of the batch in request order, new and already received alike; drop them from the queue. An identical batch gets an identical body. |
| `400` | Right fingerprint, but the body is not valid: not JSON, over 1 MiB, no items, a repeated `id` or a broken rule. The text body is `invalid batch: <first problem>`, naming the field with its position, as in `fixes[1].lat` or `samples[0].tracking.since`. |
| `401` | No header, unknown fingerprint, another device's fingerprint, unknown or revoked device. Always the same body, and checked before the body. |
| `503` | The database fails; nothing of the batch is stored. |

Every accepted request sets the device's last contact to its reception time, also when every `id` of the batch was already received. A rejected request stores nothing of the batch and leaves the last contact unchanged.

- A `401` or `503` batch may be resent unchanged later.
- A `400` batch must not be resent: the same body is always rejected with the same message, so drop it from the queue.

## Burst intake: POST /bursts/{device} and PUT /bursts/{device}/{burst}/{file}

Device listener (port 8080) only; the panel has neither route and answers `404`. Identity is the same as telemetry: the fingerprint header the edge forwards must be exactly the one enrolled for `{device}`, and it is checked before anything else. An anti-theft burst is sent in two steps: register it first with its fix, then upload each of its files.

Register, `POST /bursts/{device}` (JSON, at most 64 KiB):

```json
{
  "id": "burst-0001",
  "ts": 1700000000000,
  "fix": { "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }
}
```

The values of the example are fake.

| Field | Rule |
| --- | --- |
| `id` | 1 to 64 characters `A-Z`, `a-z`, `0-9`, `-` or `_`. Case-sensitive; each device has its own ids. |
| `ts` | Integer > 0: Unix ms, device clock, when the burst was taken. |
| `fix` | Object with `lat`, `lon`, `acc`, `ts` and `prov`, with the rules of a telemetry fix (no `id`). |

Every field is required; unknown fields are ignored and not stored. The burst fix is not part of the trace: it never shows on the map nor in the fixes.

Upload, `PUT /bursts/{device}/{burst}/{file}`: the body is the raw file, from 1 byte to 10 MiB (10 485 760 bytes).

| `{file}` | `Content-Type` |
| --- | --- |
| `front_photo` | `image/jpeg` |
| `back_photo` | `image/jpeg` |
| `audio` | `audio/mp4` |

Both routes answer `200` with the burst state, `{"id": "burst-0001", "files": ["front_photo", "audio"]}`: `files` lists the files already received, always in the order `["front_photo", "back_photo", "audio"]`. A repeated accepted request changes nothing (the first values and bytes are kept) and answers the current state. An accepted request sets the last contact; a rejected one stores nothing.

| Status | When |
| --- | --- |
| `400` | Registration body not JSON, over 64 KiB or breaking a rule (`invalid burst: <first problem>`), or an empty file. Do not repeat it unchanged. |
| `401` | No header, unknown fingerprint, another device's fingerprint, unknown or revoked device; same body as telemetry. Repeat later. |
| `404` | `{burst}` is not registered for the device, or `{file}` is unknown. Register the burst, then repeat the upload. |
| `413` | File over 10 MiB. Do not repeat it. |
| `415` | Missing `Content-Type`, or not the one of `{file}`. Do not repeat it unchanged. |
| `503` | The database fails; nothing of the request is stored. Repeat later. |

## Fixes by range: GET /locations/{device}

Panel listener only; the device API has no such route (`404`). The panel has no login of its own: the edge's interactive login protects it, so the panel listener must only be reachable through that hostname.

```sh
curl -i 'http://127.0.0.1:8081/locations/phone-1?from=1700000000000&to=1700086400000'
```

Query parameters, both required: `from` (included) and `to` (excluded), decimal integers ≥ 0 in Unix ms, the unit of a fix's `ts`. Other parameters are ignored.

```json
{ "fixes": [ { "lat": 0.001, "lon": -0.002, "acc": 12.5, "ts": 1700000001000, "prov": "gps" } ] }
```

The fixes of `{device}` with `from <= ts < to`, ordered by `ts` and, on equal `ts`, by reception. Each fix has exactly `lat`, `lon`, `acc`, `ts` and `prov`, as the device sent them. The route changes no data, ignores the fingerprint header, and answers with `cache-control: no-store`.

| Status | When |
| --- | --- |
| `200` | The device is enrolled (or revoked). `{"fixes":[…]}` (`application/json`); `{"fixes":[]}` when the range has none. |
| `400` | `from` or `to` is missing, empty, not only digits `0-9` (`-1`, `1.5`, `abc`), too large, or `to <= from`. Checked before the device, so an unknown device with a bad range is `400`. Body `invalid range`. |
| `404` | Valid range, but no device has that id. Body `unknown device`. |
| `503` | The database fails. Body `database unavailable`. |

## Stops by range: GET /locations/{device}/stops

Served on the panel listener only; the device API has no such route (`404`).

```sh
curl -i 'http://127.0.0.1:8081/locations/phone-1/stops?from=1700000000000&to=1700086400000'
```

Query parameters as for `/locations/{device}`: `from` (included) and `to` (excluded), both required, decimal integers ≥ 0 in Unix ms.

Only the fixes of `{device}` with `from <= ts < to` count, taken in `ts` order (then reception). A stop is a run of consecutive fixes all within 100 m (great-circle distance; `acc` is ignored) of the first fix of the run, with more than 10 min between the first and the last fix (exactly 10 min is not a stop). The search starts at the first fix; after a stop it continues at the fix after the stop's last fix, otherwise at the next fix, so two stops never share a fix. A stop starts at its first fix's `ts`, ends at its last fix's `ts` in the range (also when it is still going on), and is placed at its first fix's `lat`/`lon`.

```json
{ "stops": [ { "from": 1700000000000, "to": 1700001200000, "lat": 0.001, "lon": -0.002 } ] }
```

Stops are ordered by `from`; each has exactly `from`, `to`, `lat` and `lon`. The route changes no data, ignores the fingerprint header, and answers with `cache-control: no-store`.

| Status | When |
| --- | --- |
| `200` | The device is enrolled (or revoked). `{"stops":[…]}`; `{"stops":[]}` when the range has no stop. |
| `400` | Invalid `from` or `to`, as for `/locations/{device}`, checked before the device. Body `invalid range`. |
| `404` | Valid range, but no device has that id (body `unknown device`); or the request reached the device API, which has no such route. |
| `503` | The database fails. Body `database unavailable`. |

## Device status: GET /status/{device}

Panel listener only; the device API has no such route (`404`). The panel has no login of its own: the edge's login protects it, as for `/locations/`.

```sh
curl -i http://127.0.0.1:8081/status/dev-ejemplo-1
```

```json
{
  "last_contact": 1700000300000,
  "sample": {
    "ts": 1700000000000,
    "battery": { "level": 72, "charging": false },
    "network": { "type": "mobile", "signal": -90 },
    "tracking": { "state": "still", "since": 1699999400000 }
  }
}
```

- `last_contact`: Unix ms, server clock, when the server last accepted a `POST /telemetry/{device}` of the device; `null` when it never did. It does not depend on the stored fixes.
- `sample`: the device's sample with the highest `ts` (on equal `ts`, the last stored), with the values the device sent: `ts` (Unix ms, device clock), `battery.level`, `battery.charging`, `network.type` (`wifi`, `mobile` or `none`) and `network.signal` (dBm), present only when the sample had one; and `tracking`, present only when that same sample had one, with `state` and, only with `still`, `since`. `null` when the device has no sample.

The route changes no data, ignores the fingerprint header, and answers with `cache-control: no-store`.

| Status | When |
| --- | --- |
| `200` | The device is enrolled (or revoked). `{"last_contact":…,"sample":…}` (`application/json`); `{"last_contact":null,"sample":null}` for a device that never reported. |
| `404` | No device has that id. Body `unknown device`. |
| `503` | The database fails. Body `database unavailable`. |

## Command queue

The panel asks a device for a fresh fix by leaving a command for it; the device takes its commands over HTTP and confirms each one with an ack. This is the fallback path that works without WebSocket, and these sections are the contract the locator follows. Commands are never deleted or expired: a command delivered without an ack stays `sent`. Neither the query nor the ack changes the device's last contact.

### Request a fresh fix: POST /locations/{device}/refresh

Panel listener only; the device API has no such route (`404`). The body, if any, and the fingerprint header are ignored.

```sh
curl -i -X POST http://127.0.0.1:8081/locations/phone-1/refresh
```

The response is a command, a JSON object with exactly these four fields:

```json
{ "id": 7, "type": "REQUEST_LOCATION", "status": "pending", "created_at": 1700000000000 }
```

| Field | Meaning |
| --- | --- |
| `id` | Integer ≥ 1 chosen by the server, unique among all commands and never reused. |
| `type` | The order; always `REQUEST_LOCATION` for now. |
| `status` | `pending` (not delivered yet), `sent` (delivered over the command connection or by a query), `ok` or `error` (acked by the device). |
| `created_at` | Unix ms, server clock, when the command was created. |

Transitions: `pending` → `sent` when the command connection or a query delivers it; `sent` → `ok` or `error` with an ack. There are no others.

When the device has its command connection open, the command (new or already pending) is sent over it before the response, which then has `"status": "sent"`; otherwise, or when that send fails, `"status": "pending"`. The status codes do not change.

| Status | When |
| --- | --- |
| `201` | The device is enrolled (or revoked) and had no pending `REQUEST_LOCATION` command: one is created, in `pending`, and returned. |
| `200` | The device already has a pending `REQUEST_LOCATION` command: it is returned unchanged and no other is created, so simultaneous requests leave one. A command already `sent`, `ok` or `error` does not count: the next refresh creates a new one (`201`). |
| `404` | No device has that id. Body `device not found`. Nothing is created. |
| `503` | The database fails. Body `database unavailable`. Nothing is created. |

### Query commands: GET /commands/{device}

Device listener only; the panel has no such route (`404`). Identity as for `POST /telemetry/{device}`: the fingerprint header must be exactly the one enrolled for `{device}`.

```json
{ "commands": [ { "id": 7, "type": "REQUEST_LOCATION", "status": "sent", "created_at": 1700000000000 } ] }
```

Every `pending` command of the device, ordered by `created_at` and then `id`, each already with `status` `sent`: the same request marks them `sent`, so a command is delivered once and a later query does not return it again, even with simultaneous queries. Only commands of `{device}` appear.

| Status | When |
| --- | --- |
| `200` | `{"commands":[…]}` (`application/json`); `{"commands":[]}` when nothing is pending. |
| `401` | No header, unknown fingerprint, another device's fingerprint, unknown or revoked device. Body `unauthorized`, the same as telemetry's. No command changes. |
| `503` | The database fails. Body `database unavailable`. No command is marked `sent`. |

### Ack a command: POST /commands/{device}/ack

Device listener only; the panel has no such route (`404`). Identity as for the query, checked before the body and the command id.

```json
{ "id": 7, "status": "ok" }
```

- `"id"`: JSON integer ≥ 1, the command's `id`.
- `"status"`: `"ok"` or `"error"`.
- Other fields are ignored and not stored. The body is at most 64 KiB.

| Status | When |
| --- | --- |
| `200` | The command was `sent` and is now in the given status, or it already had that status (a retry). The body is the command (`application/json`) with its current status. |
| `400` | The body is not JSON, lacks `id` or `status`, has an `id` that is not an integer ≥ 1 (`"7"`, `7.5`, `0`) or a `status` other than `ok` and `error`. Body `invalid ack`. No command changes. |
| `401` | As for the query. Body `unauthorized`. No command changes. |
| `404` | No command of `{device}` has that `id`: unknown ids and other devices' ids get the same answer. Body `command not found`. |
| `409` | The command is still `pending` (not delivered), or it already has the other final status. Body `status conflict`. The command does not change. |
| `503` | The database fails. Body `database unavailable`. No command changes. |

### Command connection: GET /ws/{device}

Device API listener only; on the panel listener the route does not exist (`404`). A WebSocket over which the server sends the device its commands as soon as they exist, and the device may send its acks. The HTTP query and ack above keep working alongside it.

Identity as for `POST /telemetry/{device}`: the `X-Client-Cert-Sha256` header (the configured `ATALAYA_FINGERPRINT_HEADER`) must be exactly the fingerprint enrolled for `{device}`. It is checked before the upgrade, and again before every command sent and every ack applied: if the device has been revoked or its fingerprint changed, the server closes the connection, the command stays `pending` and the ack is not applied.

| Status | When |
| --- | --- |
| `101` | The connection is open. |
| `401` | No header, unknown fingerprint, another device's fingerprint, unknown or revoked device. Body `unauthorized`, the same as telemetry's, also when the request is not a WebSocket upgrade. |
| `400` | Identity correct, but the request is not a valid WebSocket upgrade. Body `not a websocket upgrade`. |
| `404` | On the panel listener. |
| `503` | The database fails (`database unavailable`), or the server is stopping (`shutting down`). |

A rejected opening changes no command and does not touch an open connection.

Server → device, one text message per command, with the four fields of the command object and `status` `sent`:

```json
{ "id": 7, "type": "REQUEST_LOCATION", "status": "sent", "created_at": 1700000000000 }
```

On opening, the server sends every `pending` command of the device, ordered by `created_at` and then `id`, ascending; after that, each new command at once. Each one becomes `sent` as it is sent. A command is never sent twice, counting the connection and `GET /commands/{device}`; only commands of `{device}` are sent.

Device → server, one text message per ack, with the body and the rules of `POST /commands/{device}/ack`:

```json
{ "id": 7, "status": "ok" }
```

An ack over the connection gets no response, whatever its outcome, and the connection stays open. Binary messages and text that is not a valid ack are ignored; a message above 64 KiB closes the connection. A command sent over the connection may be acked over HTTP, and the other way round.

- The server sends a WebSocket ping every 30 seconds, and closes the connection after 60 seconds without receiving anything (a pong or any other message).
- A device has at most one connection: a new accepted opening replaces the previous one, which the server closes.
- While the device has no connection, new commands stay `pending` until the next connection or `GET /commands/{device}`.
- Opening the connection, its messages and its acks do not change the device's last contact.
- On Ctrl-C or `SIGTERM` the server closes every connection; `pending` commands stay `pending`.

The edge must forward WebSocket upgrades on `/ws/*` with the fingerprint header, with an idle timeout above 30 seconds.

## Latest fix: GET /locations/{device}/latest

Panel listener only; the device API has no such route (`404`). The fix the server received last for the device, whatever its `ts`:

```json
{ "fix": { "lat": 0.001, "lon": -0.002, "acc": 12.5, "ts": 1700000001000, "prov": "gps", "received_at": 1700000002000 } }
```

`received_at` is Unix ms, server clock, when the server stored the fix. The route changes no data, ignores the fingerprint header, and answers with `cache-control: no-store`.

| Status | When |
| --- | --- |
| `200` | The device is enrolled (or revoked). `{"fix":{…}}`, or `{"fix":null}` when it has no fix. |
| `404` | No device has that id. Body `unknown device`. |
| `503` | The database fails. Body `database unavailable`. |

## Device list: GET / and GET /devices

Panel listener only (#65). `GET /devices` returns every enrolled device, ordered by name (case-insensitive), then id:

```json
{"devices": [
  {"id": "phone-1", "name": "Móvil de ejemplo", "revoked": false, "last_contact": 1700000300000, "deletable": true},
  {"id": "phone-2", "name": "Otro", "revoked": true, "last_contact": null, "deletable": false}
]}
```

Exactly these five fields: `revoked` is `true` for a device whose fingerprint was revoked (its data is kept),
`last_contact` is its last contact, as `GET /status/{device}` reports it: the server time, in Unix ms, of its last
accepted batch, or `null`, and `deletable` is `true` when the device may be deleted now (see below). No fingerprint
is ever listed. The answer is `no-store`; `503` when the database does not answer.

`GET /`, the panel's root, is the list page. Each device shows its name, id, «Revocado» when revoked and its last
contact, and links to its map, `/map/{device}`. A deletable device also shows a **Suprimir** button: after a
confirmation it sends the deletion and reloads the list; on any failure it shows «No se ha podido suprimir el
device.» and reloads. The map page links back to the list with «← Devices». Like the map, the page and its files are
compiled into the binary, with the same content security policy. Neither route exists on the device API.

## Delete a device: POST /devices/{device}/delete

Panel listener only (port 8081, #117); the route does not exist on the device API, which answers `404`. No body,
no required header and no fingerprint: body and headers are ignored.

A device is deletable when more than 7 days have passed since its last contact, or, when it never had one, since
its enrolment (`devices.created_at`, server clock). Exactly 7 days is not enough. The check and the deletion run in
one write transaction: the device's rows in `contacts`, `call_policies`, `fixes`, `samples`, `commands` (acks
included), `lock_schedules`, `lock_state` and `lock_control` and then its `devices` row are deleted, all or nothing;
nothing is kept. After the commit its open command connection is closed. The
certificate is not revoked at the edge: see «Retirar un device» in `docs/OPERATIONS.md`. The same id can be enrolled
again with `device add`.

```
POST /devices/dev-a/delete        -> 204 (empty body)
POST /devices/dev-a/delete        -> 404 device not found
```

| Status | Meaning |
| --- | --- |
| `204` | Deleted. Empty body. |
| `404` | No such device, already deleted, or an id that does not decode. Body `device not found`. |
| `409` | The device had contact (else enrolment) 7 days ago or less; nothing written. Body `device not deletable`. |
| `503` | The database fails; the transaction is rolled back. Body `database unavailable`. |

## Contact photo: POST /contacts/{device}/sync

Device listener only (port 8080, #131); the panel answers `404`. Identity is checked first, exactly as for telemetry
(ADR 0003). The body is the device's whole contact list, which replaces the stored contact photo of that device in one
transaction; an empty list empties it. Each accepted sync also stores its server time (`synced_at`). Only the panel
reads the photo (`GET /contacts/{device}`), and the server keeps no call log: no call, attempt or duration is ever
stored.

```
POST /contacts/dev-a/sync
{"contacts":[{"name":"Ana Ejemplo","number":"+15555550101"}]}
-> 200 {"contacts":1}
```

Rules: `contacts` is an array of at most 5000 objects; each `name` is a string of 1 to 100 characters, not only
whitespace; each `number` is E.164 (`+`, then 2 to 15 digits, the first not `0`). Other fields are ignored.
Duplicates are stored as sent. One invalid contact rejects the whole body. Body limit 1 MiB.

| Status | Meaning |
| --- | --- |
| `200` | Stored. Body `{"contacts": N}`. |
| `400` | Invalid body; nothing written. Body `invalid contacts`. |
| `401` | Identity failure, same response as telemetry. |
| `503` | The database fails; the old photo is kept. Body `database unavailable`. |

## Call policy: GET and PUT /policies/{device}/call

The policy has three fields: `mode` (`OFF`, `ALL_CONTACTS` or `EXPLICIT_LIST`), `allowed_numbers` (at most 1000
E.164 numbers, order kept) and `default_region` (two uppercase letters). A device without a stored policy has the
default `{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}` (`OFF`, no numbers, region `ES`).

`GET /policies/{device}/call`: on both listeners; writes nothing. On the device API, identity as telemetry (`401` on
failure). On the panel (#135), headers are ignored and any enrolled or revoked device answers. `200` with the policy;
`404` on the panel for no such device; `503` when the database fails.

`PUT /policies/{device}/call`: panel listener only; headers are ignored. The body is a policy (other fields
ignored), which replaces the stored one. When it differs from the current policy (mode, numbers or their order, or
region) and the device has no pending `UPDATE_CALL_POLICY` command, one is created in the same transaction and sent at
once over an open command connection; the command carries no policy, and the device then reads it with `GET`.

```
PUT /policies/dev-a/call
{"mode":"EXPLICIT_LIST","allowed_numbers":["+15555550101"],"default_region":"ES"}
-> 200 {"mode":"EXPLICIT_LIST","allowed_numbers":["+15555550101"],"default_region":"ES"}
```

| Status | Meaning |
| --- | --- |
| `200` | Stored; body is the policy. |
| `400` | Invalid policy; nothing written. Body `invalid policy`. |
| `404` | No such device. Body `device not found`. |
| `503` | The database fails; neither policy nor command is written. Body `database unavailable`. |

## Call policy page: GET /call-policy/{device}

Panel listener only (#135), linked from the map page as «Política de llamadas». The page loads
`GET /policies/{device}/call`, `GET /contacts/{device}` and `GET /policies/{device}/call-state`, lets the panel choose
the mode, tick contacts of the photo or add other E.164 numbers, set the default region, and saves with
`PUT /policies/{device}/call`. It shows the application state, the last contact sync and the last ack, read when the
page opens and after a save. The panel cannot change the device's agenda, and the server keeps no call log.

### Application state: GET /policies/{device}/call-state

Only on the panel listener (port 8081; the device API answers `404`); headers are ignored; writes nothing.

```
GET /policies/dev-a/call-state -> 200 {"state":"PENDING","last_ack":{"status":"ok","at":1700000000000}}
```

- `state`, from the device's latest `UPDATE_CALL_POLICY` command (by `created_at`, then `id`): `NONE` when there is
  none, `PENDING` when it is `pending` or `sent`, `APPLIED` when acked `ok`, `ERROR` when acked `error`.
- `last_ack`: the most recent `ok`/`error` ack of an `UPDATE_CALL_POLICY`, with `status` and `at` (server time in Unix
  ms when the ack was applied); `null` when there is none with a known time (acks before #135 have none). A repeated
  or rejected ack does not change it.

| Status | Meaning |
| --- | --- |
| `200` | Body as above. |
| `404` | No such device. Body `device not found`. |
| `503` | The database fails. Body `database unavailable`. |

### Contact photo read: GET /contacts/{device}

Only on the panel listener (port 8081; the device API answers `404`); `GET` only; headers are ignored; writes nothing.

```
GET /contacts/dev-a -> 200 {"synced_at":1700000000000,"contacts":[{"name":"Ana Ejemplo","number":"+15555550101"}]}
```

- `synced_at`: server time in Unix ms of the last accepted `POST /contacts/{device}/sync` (also with an empty list);
  `null` when there is none since #135.
- `contacts`: the photo, as sent and in order; `[]` when the device never synced or sent an empty list.

| Status | Meaning |
| --- | --- |
| `200` | Body as above. |
| `404` | No such device. Body `device not found`. |
| `503` | The database fails. Body `database unavailable`. |

## Lock schedules, manual locks and lock state

Routes (#127). The panel routes exist only on the panel listener (port 8081) and ignore the fingerprint header; the
device route exists only on the device API (port 8080). On the other listener each one answers `404`.

| Route | Listener | Purpose |
| --- | --- | --- |
| `GET /policies/{device}/lock-schedules` | panel, 8081 | The device's schedule set. |
| `PUT /policies/{device}/lock-schedules` | panel, 8081 | Replaces the whole set. |
| `POST /policies/{device}/lock` | panel, 8081 | Manual `LOCK` order. Body ignored. |
| `POST /policies/{device}/unlock` | panel, 8081 | Manual `UNLOCK` order. Body ignored. |
| `GET /policies/{device}/lock-state` | panel, 8081 | Lock state and desired state. |
| `GET /lock-schedules/{device}` | device API, 8080 | The device's own set, with the identity check of telemetry. |

A schedule set is `{"schedules": [...]}` (at most 50 schedules, body at most 64 KiB), returned in the order stored:

```json
{"schedules": [{"days": ["mon", "tue"], "start": "22:00", "end": "07:00", "enabled": true}]}
```

- `days`: non-empty list of distinct days among `mon` … `sun`; the days on which the schedule **starts**.
- `start`, `end`: local `HH:MM` from `00:00` to `23:59`, different. When `start` is after `end` the schedule crosses
  midnight: the example locks Monday 22:00 to Tuesday 07:00 and Tuesday 22:00 to Wednesday 07:00. `end` is excluded.
- `enabled`: boolean; a disabled schedule is stored but never locks.
- Other fields are ignored and not stored. An instant is covered when at least one enabled schedule covers it.

Hours are read in the zone of `ATALAYA_TIMEZONE` (default `Europe/Madrid`), with its daylight-saving changes. A local
time skipped by the spring change counts as the instant the clock jumps to; one repeated in autumn counts once, the
first time.

Commands. `LOCK` and `UNLOCK` carry a fifth field `reason`: `schedule` (created by the server) or `manual` (asked in
the panel). `RELOAD_LOCK_SCHEDULES` (four fields, no `reason`) tells the device to read its schedules again.

```json
{"id": 9, "type": "LOCK", "reason": "manual", "status": "sent", "created_at": 1700000000000}
```

All are delivered, pushed over the command connection and acked like `REQUEST_LOCATION`. A device has at most one
`LOCK`/`UNLOCK` pending: creating one annuls (deletes) a pending one of the other kind, whose ack then gets `404`, and
reuses a pending one of the same kind. Sent, `ok` or `error` commands are never annulled.

Desired state (`desired`): the type of the manual order in force (`LOCKED` for `LOCK`, `NORMAL` for `UNLOCK`), else
`LOCKED` when the instant is covered and `NORMAL` otherwise. A manual order is in force from the request until the
first slot change after it (a start or an end of an enabled schedule) or the next accepted `PUT`; it survives a
restart. The server creates a `LOCK`/`UNLOCK` with `reason` `schedule` whenever the desired state changes: at an
accepted `PUT` and, checking every 30 seconds without any request, at a slot change. After a manual order, the first
slot change creates a command only if the schedules' state differs from the order. At start-up, missed slot changes
give at most one command per device. A failed check is written to stderr and retried by the next one. Every accepted
`PUT` also creates a `RELOAD_LOCK_SCHEDULES`, unless one is pending.

Lock state (`state`, `origin`, `since`): what the device confirmed. Only an `ok` ack of a `LOCK` (`LOCKED`) or
`UNLOCK` (`NORMAL`) changes it; `origin` becomes `SCHEDULE` or `MANUAL` from the command's `reason`, and `since` the
server time of the ack when `state` changed. A late ack of a command older than the one that last set the state
changes nothing. Before any such ack the state is `NORMAL`, `null`, `null`.

Last command (`last_command`, #130, always present): the newest `LOCK`/`UNLOCK` of the device by `created_at` (then
`id`), any `reason` and `status`, or `null` when there is none. Its fields are `id`, `type`, `reason`, `status`,
`created_at` and `acked_at`: the server time of the ack that moved it to `ok` or `error`. `acked_at` is `null` for a
`pending` or `sent` command and for commands acked before this change; a repeated or rejected ack keeps it.

```
GET /policies/dev-a/lock-state -> 200 {"state":"LOCKED","origin":"SCHEDULE","since":1700000000000,"desired":"LOCKED","last_command":{"id":9,"type":"LOCK","reason":"schedule","status":"ok","created_at":1699999990000,"acked_at":1700000000000}}
```

| Status | Meaning |
| --- | --- |
| `200` | `GET` of a set or a lock state; accepted `PUT` (body: the stored set); manual order that found a pending command of the same kind (now `manual`). |
| `201` | Manual order that created its command; `status` is `sent` when pushed over an open command connection, else `pending`. |
| `400` | `PUT` body invalid; text naming the first problem (e.g. `invalid schedules: schedules[0].days ...`). Nothing changes. |
| `401` | `GET /lock-schedules/{device}`: identity failure, as on telemetry. Body `unauthorized`. |
| `404` | Panel route for a device that does not exist (before the body is checked). Body `device not found`. |
| `503` | The database fails; nothing is half written. Body `database unavailable`. |

## Anti-theft mode

Routes (#145). The panel routes exist only on the panel listener (port 8081) and ignore the fingerprint header; the
device route exists only on the device API (port 8080). On the other listener each one answers `404`. Bodies and
headers of the panel routes are never read.

| Route | Listener | Purpose |
| --- | --- | --- |
| `POST /anti-theft/{device}/activate` | panel, 8081 | Activates for one hour; returns the vigente one unchanged if any. |
| `POST /anti-theft/{device}/renew` | panel, 8081 | Moves the end of the vigente activation to one hour from now. |
| `POST /anti-theft/{device}/deactivate` | panel, 8081 | Closes the vigente activation now. |
| `GET /anti-theft/{device}` | panel, 8081 | `{"activation": {...}}` with the vigente activation, or `{"activation": null}`. |
| `GET /anti-theft/{device}/history` | panel, 8081 | `{"activations": [...]}`, newest `started_at` first. |
| `GET /anti-theft-status/{device}` | device API, 8080 | `{"active": bool, "ends_at": int or null}`, with the identity check of telemetry. |
| `POST /anti-theft-status/{device}/activate` | device API, 8080 | The device activates its own mode (#150); see below. |

An activation (times in Unix ms of the server clock):

```json
{"id": 7, "started_at": 1700000000000, "ends_at": 1700003600000, "ended_at": null, "end_reason": null,
 "events": [{"type": "ACTIVATED", "by": "panel", "at": 1700000000000}]}
```

- Rule of one hour: `ends_at` is always one hour after the activation or the last renewal. It is vigente while
  `ended_at` is `null` and the server clock is before `ends_at`; at `ends_at` exactly it is no longer vigente.
- `end_reason`: `DEACTIVATED` (closed from the panel, `ended_at` is that time, `ends_at` unchanged) or `EXPIRED`
  (reached its end, `ended_at` = `ends_at`); `null` while open.
- `events`: `ACTIVATED` (`by` `panel` or `device`), `RENEWED`, `DEACTIVATED` (`by` `panel`) and `EXPIRED` (`by` `server`, `at` = `ends_at`), in
  the order they happened. An activation has at most one closing event.
- Expiry: the server checks every 30 seconds without any request, and once at start-up, so an end reached while the
  server was stopped is recorded at its end after a restart. A failed check is written to stderr and retried; every
  answer already shows the activation closed from its end.
- The device sees only its own state: `GET /anti-theft-status/dev-a -> 200 {"active":true,"ends_at":1700003600000}`.
  Reading it does not change the last contact.
- Deleting a device removes its activations and events; the retention purge keeps them.

| Status | Meaning |
| --- | --- |
| `200` | Read; activate that found a vigente activation; renew; deactivate (body: the closed activation). |
| `201` | Activate that created a new activation. |
| `401` | `GET /anti-theft-status/{device}`: identity failure, as on telemetry. Body `unauthorized`. |
| `404` | Panel route for a device that does not exist. Body `device not found`. |
| `409` | Renew or deactivate without a vigente activation. Body `no hay activación vigente`. |
| `503` | The database fails; nothing is half written. Body `database unavailable`. |

### Device activation: POST /anti-theft-status/{device}/activate

Device API only (port 8080, #150); the panel listener answers `404`. Identity is the client certificate fingerprint
header, checked as on telemetry; the body is never read. The answer is `{"active": true, "ends_at": int}`.

- `201`: no vigente activation; one is created for one hour with one event `ACTIVATED` `by` `device`.
- `200`: one is already vigente (from the panel or the device); nothing is created, extended or logged, and `ends_at`
  is the current one. Simultaneous activations create exactly one.
- `401`: identity failure, same body as telemetry (`unauthorized`); nothing is created.
- `503`: the database fails; nothing is half written. Body `database unavailable`.

The device cannot renew or deactivate: `POST /anti-theft-status/{device}/renew` and
`POST /anti-theft-status/{device}/deactivate` answer `404`; deactivation from the device arrives with #140. Only the
panel renews or deactivates, also a device activation. Activating does not change the last contact.

### Notice to the device: ANTI_THEFT_CHANGED

Each change of the mode leaves one `ANTI_THEFT_CHANGED` command for the device (#146), in the same transaction as the
change (a database fault is `503` with neither), and pushes it over the command connection after the commit:

- Created by: activate that creates a new activation (`201`, from the panel or the device), renew (`200`) and
  deactivate (`200`).
- Not created by: an activate that answers `200` with the vigente one, a rejected request (`404`, `409`, `503`), a panel
  read, the device's `GET /anti-theft-status/{device}`, or an expiry (also the one recorded at start-up).
- Not duplicated: while the device has one in `pending`, no other is created, so a device offline for several changes
  receives one. A `sent`, `ok` or `error` one does not count. It never blocks another command type, nor is blocked by one.
- Shape: exactly `id`, `type`, `status`, `created_at`; it carries no state. After receiving it the device reads
  `GET /anti-theft-status/{device}`.
- Delivery: over `/ws/{device}` when open, at the handshake, or in `GET /commands/{device}`; acked like any command
  (`ok` when the device applied the state, `error` when its query failed).

## Anti-theft alerts

Each anti-theft event (activate, renew, deactivate, expiry) is alerted by the locator with an SMS and a call to the
device's alert numbers (#151, ADR 0008). The server keeps the numbers, records the recipients of each event, tells the
device with `RELOAD_ANTI_THEFT` and stores the results the device sends. Panel routes exist only on the panel listener
(port 8081), device routes only on the device API (port 8080); on the other listener each one answers `404`, with or
without the fingerprint header. The contract with the locator is `docs/specifications/anti-theft-alerts/contract.md`.

| Route | Listener | Purpose |
| --- | --- | --- |
| `GET /anti-theft/{device}/alert-numbers` | panel, 8081 | `{"numbers": [{"name", "number"}]}` in call order; `{"numbers": []}` without numbers. |
| `PUT /anti-theft/{device}/alert-numbers` | panel, 8081 | Replaces the whole list with the body's, in its order; answers the stored list. |
| `GET /anti-theft/{device}/alerts` | panel, 8081 | The alerts of the most recent activation (vigente or closed). |
| `GET /anti-theft-mode/{device}` | panel, 8081 | The anti-theft mode page (HTML). |
| `GET /anti-theft-alerts/{device}` | device API, 8080 | What the device has to alert, with the identity check of telemetry. |
| `POST /anti-theft-alerts/{device}/results` | device API, 8080 | The device's results of one event, with the identity check of telemetry. |

### Alert numbers

At most 5 per device, each with a `name` of 1 to 50 characters after trimming (stored trimmed) and a Spanish or French
`number`, stored and returned in E.164 (`+34` and 9 digits starting `6`-`9`, or `+33` and 9 digits starting `1`-`9`).
Spaces, dots and dashes are ignored; the conversion is:

- 9 digits, no prefix: Spanish, `600 000 000` -> `+34600000000`;
- 10 digits starting `0`, no prefix: French without that `0`, `06 00 00 00 00` -> `+33600000000`;
- `+34` or `0034`, `+33` or `0033` and the 9 digits: `+34 600 000 000` -> `+34600000000`,
  `0033 6 00 00 00 00` -> `+33600000000`.

Any other form (another country, another count of digits, letters or other signs, a `0` after the prefix) is invalid.
Two entries with the same E.164 are repeated. Every accepted `PUT` creates a `RELOAD_ANTI_THEFT`. Only the panel changes
the numbers; the device API only reads them. Deleting a device removes its numbers and alert results; the retention
purge keeps them.

| Status | Meaning |
| --- | --- |
| `200` | Read, or the list stored. |
| `400` | `PUT` body rejected; nothing changes. Body `invalid alert numbers: <cause>` in Spanish, naming the position and the typed text: `número 2 no válido: «…»`, `nombre 1 vacío o de más de 50 caracteres: «…»`, `más de 5 números`, `número 2 repetido: «…»`, `cuerpo no válido`. |
| `404` | The device does not exist; nothing is created. Body `device not found`. |
| `503` | The database fails; the list is never half written. Body `database unavailable`. |

### Alerts of the most recent activation

Every registered event gets as `recipients` the alert numbers stored at that moment, in order, each with `sms` and
`call` in `pending`; changing the list later does not change them. An event registered with no numbers has
`"recipients": []`. Nothing in a request skips the alerts.

```json
{"activation_id": 7,
 "events": [
   {"type": "ACTIVATED", "at": 1700000000000,
    "recipients": [{"name": "Ejemplo A", "number": "+34600000000",
                    "sms": {"status": "sent", "at": 1700000004000, "reason": null},
                    "call": {"status": "done", "at": 1700000006000, "reason": null}}]},
   {"type": "RENEWED", "at": 1700000300000, "recipients": []}]}
```

- `sms.status`: `pending`, `sent`, `failed` or `not_sent_offline`; `call.status`: `pending`, `done`, `failed` or
  `not_sent_offline`. `at` is the device time of `sent`, `done` or `failed`, `null` otherwise. `reason` is set only with
  `failed`: `no_service`, `radio_off`, `no_permission` or `error`.
- Events in `at` order; recipients a result added (a number not among them) come last.
- No activation: `{"activation_id": null, "events": []}`. `404` for an unknown device, `503` on a database failure.

### Device query: GET /anti-theft-alerts/{device}

```json
{"device_name": "Móvil de ejemplo", "activation_id": 7, "active": true, "ends_at": 1700003600000,
 "numbers": [{"name": "Ejemplo A", "number": "+34600000000"}, {"name": "Ejemplo B", "number": "+33600000000"}],
 "pending": [{"activation_id": 7, "type": "ACTIVATED", "at": 1700000000000}]}
```

`active`, `ends_at` and `activation_id` are those of `GET /anti-theft-status/{device}` (`false`, `null`, `null`
without a vigente activation). `pending` lists, by `at`, the events with at least one recipient for which no result was
accepted yet. Reading changes nothing, not even the last contact. `401` (body `unauthorized`) on any identity failure,
as on telemetry; `503` (`database unavailable`) on a database failure.

### Device results: POST /anti-theft-alerts/{device}/results

```json
{"activation_id": 7, "type": "ACTIVATED", "at": 1700000000000,
 "results": [{"name": "Ejemplo A", "number": "+34600000000",
              "sms": {"status": "sent", "at": 1700000004000, "reason": null}}]}
```

Body of at most 64 KiB with exactly these keys. `results` has 1 to 20 elements, no two with the same `number` (E.164),
each with `name` (1 to 50 characters, trimmed), `number` and at least one of `sms` and `call`, each exactly `status`,
`at` and `reason`: `sent` (SMS) or `done` (call) with an integer `at` >= 0 and `reason` `null`; `failed` with `at` and
a reason; `not_sent_offline` with both `null`. `pending` is never accepted. An accepted request sets the keys it brings
for each number and leaves the other key as it was; repeating it changes nothing more. A number that is not a recipient
is appended last with the received name; a recipient keeps its registered name. From then on the event is no longer in
`pending`. The answer is the event as in the alerts view (`type`, `at`, `recipients`).

| Status | Meaning |
| --- | --- |
| `200` | Stored; body the event. |
| `400` | Body `invalid result: <cause>`: not JSON of this shape, a missing, extra or wrongly typed key, an unknown `type`, empty or more than 20 `results`, a repeated or invalid number, an invalid name, a status/`at`/`reason` combination not allowed, `pending`, a body over 64 KiB. Nothing changes. |
| `401` | Identity failure, as on telemetry. Body `unauthorized`. |
| `404` | No event with that `activation_id`, `type` and `at` on this device. Body `event not found`. |
| `503` | The database fails; nothing is half written. Body `database unavailable`. |

### Command RELOAD_ANTI_THEFT

Created in the same transaction as every registered event (activate from the panel or the device, renew, deactivate,
expiry, also at start-up) and every accepted `PUT` of the numbers, unless the device already has one in `pending`; a
`sent`, `ok` or `error` one does not count. It is independent of `ANTI_THEFT_CHANGED`. Exactly `id`, `type`, `status`
and `created_at`; delivered, sent and acked like any command. The device answers it by reading
`GET /anti-theft-alerts/{device}`.

### Anti-theft mode page: GET /anti-theft-mode/{device}

Panel listener only. Each device of the list and the map page link to it («Modo antirrobo»); it links back to the map.
It shows «Activo hasta HH:MM» or «Inactivo», the buttons «Activar», «Renovar» and «Desactivar» (all disabled while one
request is in flight), the alert numbers as a form (edit, «Subir», «Bajar», «Quitar», «Añadir número» up to 5, sent
whole by «Guardar números»), a notice while the saved list is empty, and the alerts of the most recent activation per
event and number. State and alerts are read again every 10 s while the tab is visible; the form is never reloaded.
The page, `anti_theft.js` and `anti_theft.css` are compiled into the binary.

## Alarma del modo antirrobo

While the anti-theft mode of a device is vigente, the panel makes the phone ring at full volume (the alarm) and stops
it (#199). The server never assumes the alarm rings or stopped until the device says so, except when the sound order
was never delivered. The alarm sends no SMS and makes no call to the alert numbers; it creates no
`ANTI_THEFT_CHANGED`, no `RELOAD_ANTI_THEFT` and no event of the mode.

| Route | Listener |
| --- | --- |
| `POST /anti-theft/{device}/alarm/sound` | panel (port 8081) only |
| `POST /anti-theft/{device}/alarm/stop` | panel (port 8081) only |
| `GET /anti-theft/{device}/alarm` | panel (port 8081) only: `{"alarm": <alarm or null>}`, the current alarm |
| `GET /anti-theft/{device}/alarms` | panel (port 8081) only: `{"alarms": [...]}`, newest first |
| `POST /anti-theft-alarm/{device}/reports` | device API (port 8080) only, identity as on telemetry |

Each route answers `404` on the other listener. The panel routes read no body and no fingerprint header.

Alarm object, fields in this order:

```json
{"id":3,"activation_id":7,"status":"ringing","requested_by":"panel","requested_at":1700000001000,
 "started_at":1700000005000,"ends_at":1700000905000,"ended_at":null,"stop_reason":null,
 "stop_request":{"by":"panel","at":1700000300000,"status":"sent"},"pin_failures":[{"at":1700000100000}]}
```

- `status`: `pending` (the sound order exists, not yet confirmed), `ringing` (the device acked `ok`), `stopped`, or
  `error` (the device acked `error` to the sound order). A `stopped` or `error` alarm never changes again, except for
  new PIN failures.
- `stop_reason` (only with `stopped`): `panel`, `timeout`, `pin`, `mode_ended`, `expired_undelivered`.
- `ends_at` is `started_at` + 15 minutes: the siren lasts 15 minutes, counted by the device.
- `stop_request`: the latest stop order, `by` `panel` or `server`, with the status of its `STOP_ALARM`.

Commands `SOUND_ALARM` and `STOP_ALARM` are delivered and acked like any command, with exactly `id`, `type`, `alarm_id`,
`status` and `created_at`. An `ok` ack of `SOUND_ALARM` makes the alarm `ringing`; an `error` ack makes it `error`. An
`ok` ack of `STOP_ALARM` makes it `stopped` (`panel`, or `mode_ended` when the server asked); an `error` ack leaves it
unchanged. A `SOUND_ALARM` still undelivered 15 minutes after `requested_at` (the instant included, also across a
restart) is annulled and never delivered (its ack gets `404`); the alarm becomes `stopped` with `expired_undelivered`
and `ended_at` = `requested_at` + 15 minutes. When an alarm stops, its pending alarm commands are annulled.

When the activation closes (deactivation or expiry), an undelivered sound order is annulled and the alarm is `stopped`
with `mode_ended`; a ringing or delivered alarm gets a `STOP_ALARM` from `server`.

Sound: `201` with a new `pending` alarm and its `SOUND_ALARM`; `200` with the current alarm when it is already
`pending` or `ringing`. Stop: `200`; an undelivered alarm is stopped at once (`panel`), otherwise one `STOP_ALARM` is
created (a repeat while it is `pending` or `sent` creates nothing).

Reports from the device (JSON, at most 64 KiB):

```json
{"type": "STOPPED", "alarm_id": 3, "reason": "timeout"}
{"type": "PIN_FAILED", "alarm_id": 3, "at": 1700000100000}
```

`STOPPED` takes `reason` `timeout`, `pin` or `mode_ended`; `PIN_FAILED` is stored once per `at`. The answer is
`200 {"alarm_id": 3, "status": "stopped"}` with the alarm status after the report. Example:
`POST /anti-theft-alarm/dev-a/reports` with the header of `fp-a`.

| Code | Cause |
| --- | --- |
| `200` | Sound with an active alarm, stop, queries, and an accepted or repeated report. |
| `201` | Sound created a new alarm. |
| `400` | Report body `invalid report`: not JSON, unknown `type`, missing or mistyped field, other `reason`, `alarm_id < 1`, `at < 0`. |
| `401` | Report identity failure, as on telemetry, before the body is read. |
| `404` | Panel: `device not found`. Report: `alarm not found` (unknown or another device's alarm). |
| `409` | Sound or stop: `el modo antirrobo no está activo`; stop: `no hay alarma que parar`; report: `status conflict` (`STOPPED` on `error`, or any report on an undelivered alarm). |
| `503` | `database unavailable`; nothing is half written. |

## Lock page: GET /lock/{device}

Panel listener only (port 8081, #130); it does not exist on the device API. Open
`http://127.0.0.1:8081/lock/phone-1`. Each device of the list and the map page link to it; it links back to the map.
The page shows the device's lock schedules (days, `HH:MM – HH:MM`, «(día siguiente)» when the slot crosses midnight,
enabled or not) and an editor to add, change and remove them; nothing is sent until «Guardar franjas», which replaces
the whole set with `PUT /policies/{device}/lock-schedules` and shows the server's text when it is rejected.
«Bloquear ahora» and «Desbloquear ahora» send the manual order and say whether it reached the device or stays pending.
The page shows the confirmed state, its origin and time, the desired state, whether the policy is applied, pending or
not applied (error ack), and the last lock command with its ack time. While the tab is visible it reads
`GET /policies/{device}/lock-state` again every 10 s (at once when the tab is shown again); it never reloads the
schedules or touches the editor. An unknown device shows only that it does not exist. The page, `lock.js` and
`lock.css` are compiled into the binary.

## Map page: GET /map/{device}

Panel listener only. Open `http://127.0.0.1:8081/map/phone-1` in a browser. The page selects today (the browser's local calendar day, 23 or 25 hours on a clock change), loads its fixes from `/locations/{device}`, and shows on the map:

- the last fix of the day with a marker, a circle of radius `acc` metres, its local time (`HH:MM:SS`) and its `acc`;
- the day's trace as a line through the fixes in `ts` order (no line with one fix);
- the map fitted to the trace and the circle;
- one orange ring per stop of the day (from `/locations/{device}/stops`); clicking it shows «parado de HH:MM a HH:MM»;
- one clickable point per fix of the day; clicking it (or the last-position marker) shows «HH:MM:SS · ±N m», its local time and its `acc` rounded to the metre.

Times use the browser's time zone. If loading the fixes or the stops fails, the page shows the load error and draws nothing.

A date picker and the previous- and next-day buttons change the day. The page says so when it is loading, when the day has no fixes, when the device does not exist and when loading fails.

With today selected and the tab visible, the map is live: 30 seconds after the day loads (and after each answer), the page asks `/locations/{device}` for the fixes after the last one shown until the end of today, adds them to the trace and moves the marker, without a reload. It does not ask while the tab is hidden (it asks at once when the tab is shown again), on another day, or for an unknown device. A failed request leaves the map as it was and shows no message; the next one asks for the same fixes.

The «Actualizar ahora» button (absent for an unknown device) sends `POST /locations/{device}/refresh`. While the request is in flight the button is disabled; then the page says whether the request was sent to the device, stays pending until the device connects, or failed. After a sent or pending request, the page checks `/locations/{device}/latest` every 2 seconds for a fix the server received after the press (server time): later than the fix `/latest` returned when the button was pressed, and not before the command's `created_at`; when one arrives, it selects today, shows the day with the new fix and says at what time the fix was taken. It waits while the page is open, also when another day is chosen; a reload stops the wait, and the command stays on the server.

Between the controls and the map, a status block shows the device's battery ("72 %", "cargando" / "sin cargar"), network ("WiFi", "Datos móviles" or "Sin red", with the signal in dBm or "señal desconocida"), tracking state of the latest sample ("Rastreo: en movimiento", "parado desde HH:MM" in local time, "reducido (batería baja)", "sin permiso de ubicación" or "antirrobo"; no line when the sample has none) and last seen ("hace N min", rounded down to minutes, hours or days). It is loaded once from `/status/{device}` when the page opens, does not follow the selected day, and the elapsed time updates every second without asking the server again. It says so while loading, when the device never reported, when it has no samples, and when loading fails; for an unknown device it is hidden.

The page, its script and stylesheet and Leaflet 1.9.4 (`static/leaflet/`, BSD-2-Clause, unmodified) are compiled into the binary and served under `/static/`; nothing is read from disk, so the binary alone is enough. Map tiles come from `https://tile.openstreetmap.org` without an API key, with the attribution "© OpenStreetMap contributors"; the browser requests them, not the server. A content security policy allows scripts, styles and fetches from the panel only and images from the panel and the tile server.

## Schema

Migrations in `migrations/`, applied on startup and by every subcommand:

- `devices`: `id`, `name`, `fingerprint` (unique, lowercase, `NULL` when revoked), `last_contact` (Unix ms, `NULL` until the first accepted telemetry request).
- `fixes`: `device_id`, `client_id` (the device's `id`, unique per device; `NULL` on fixes stored before batches), `lat`, `lon`, `acc`, `ts` (device clock), `prov`, `received_at` (server clock). Indexed by `(device_id, ts)` for range reads.
- `samples`: `device_id`, `client_id` (unique per device), `ts` (device clock), `battery_level`, `battery_charging`, `network_type`, `network_signal` (dBm, `NULL` when absent), `tracking_state` (`NULL` when absent), `tracking_since` (Unix ms, only with `still`), `received_at` (server clock). Indexed by `(device_id, ts)` for the latest sample.
- `commands`: `id`, `device_id`, `type`, `status` (`pending`, `sent`, `ok` or `error`), `created_at` (server clock). Indexed by `(device_id, status)`.
- `contacts`: `device_id`, `position` (order as sent, from 0), `name`, `number` (E.164). The contact photo.
- `call_policies`: `device_id` (primary key), `mode`, `allowed_numbers` (JSON array, order kept), `default_region`.
- `commands`: `id`, `device_id`, `type`, `reason` (`schedule` or `manual`, `LOCK`/`UNLOCK` only), `status` (`pending`, `sent`, `ok` or `error`), `created_at` (server clock), `acked_at` (server clock of the ack to `ok` or `error`, `NULL` before it and for rows acked before migration `20261223100000_command_acked_at`). Indexed by `(device_id, status)`.
- `devices.contacts_synced_at`: server clock of the last accepted contact sync, `NULL` before.
- `lock_schedules`: `device_id`, `position`, `days`, `start`, `end`, `enabled`.
- `lock_state`: per device, the confirmed `state`, `origin`, `since` and the command that set them.
- `lock_control`: per device, the manual order in force and the last desired state.
- `bursts`: `device_id`, `id` (the device's id, unique per device), `ts` (device clock), the fix `lat`, `lon`, `acc`, `fix_ts`, `prov`, and `received_at` (server clock).
- `anti_theft_alert_numbers`: `device_id`, `position` (call order from 0), `name`, `number` (E.164).
- `anti_theft_event_recipients`: `event_id`, `position`, `name`, `number`, `sms_status`, `sms_at`, `sms_reason`,
  `call_status`, `call_at`, `call_reason`. `anti_theft_events.results_received` is `1` once a result was accepted.
- `burst_files`: `device_id`, `burst_id`, `name` (`front_photo`, `back_photo` or `audio`), `content` (the bytes as received). One row per file and burst.

## Configuration

Environment variables, all optional:

| Variable | Default | Meaning |
| --- | --- | --- |
| `ATALAYA_DEVICE_PORT` | `8080` | Port of the device API listener. |
| `ATALAYA_PANEL_PORT` | `8081` | Port of the panel listener. |
| `ATALAYA_DATABASE_PATH` | `atalaya.db` | SQLite file. Created on startup when missing. |
| `ATALAYA_FINGERPRINT_HEADER` | `x-client-cert-sha256` | Request header carrying the client certificate fingerprint, read on the device listener only. |
| `ATALAYA_RETENTION_HOURS` | `168` | Hours a fix or sample is kept (7 days by default): a whole number from `1` to `87600`. Read by the server only; the device commands ignore it. |
| `ATALAYA_TIMEZONE` | `Europe/Madrid` | IANA time zone name (e.g. `Europe/Madrid`, `UTC`, `America/New_York`) in which lock schedules are read. Empty or unknown names stop the server before it listens. Read by the server only; the device commands ignore it. |

The server exits with an error message when a value is invalid.

## Retention

The server deletes every fix and sample whose age is strictly greater than `ATALAYA_RETENTION_HOURS`, for every device, revoked ones included. The age counts from the row's `ts` (device clock), not its reception time; a row exactly at the limit, or with a `ts` in the future, is kept. Devices, their enrolment and `last_contact`, and commands are never deleted. The purge runs once at startup, before either listener serves a request, and then every hour while the server runs. A failed purge writes `atalaya-server: retention purge failed: <error>` to stderr, changes nothing, and is retried at the next purge; the server keeps serving. Deleted data cannot be recovered: back up the database before lowering the retention.

## Build, test and run

The toolchain version is pinned in `rust-toolchain.toml`; `rustup` installs it on first use. The static build also needs the musl C compiler (`musl-tools` on Debian and Ubuntu), because SQLite is compiled from source.

```sh
cd server
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-unknown-linux-musl
```

Run it locally and check it:

```sh
ATALAYA_DATABASE_PATH=/tmp/atalaya-dev.db cargo run
curl -i http://127.0.0.1:8080/healthz
curl -i http://127.0.0.1:8081/healthz
```

The server stops cleanly on Ctrl-C or `SIGTERM`.

## Tests

Tests exercise public behavior at the HTTP boundary and the command line: the routers run in process against a temporary SQLite database, the CLI runs as a child process on the same file, and the end-to-end cases run the whole server over TCP. Shared helpers are in `tests/common/mod.rs`. The map page tests (`tests/map_browser.rs`) drive a headless Chromium through its DevTools pipe (`tests/browser/mod.rs`), in the `Europe/Madrid` time zone with a fixed clock and no external network: they need `chromium` or `google-chrome` on `PATH`, or `ATALAYA_TEST_BROWSER` set to the browser binary, and fail without one. The live map tests (`tests/live_map_browser.rs`) launch the browser with a manual clock: the page's `Date` and timers are replaced before it runs, the test advances time and sets the tab's visibility, so no test waits 30 seconds. Schema changes go in `migrations/` as `<version>_<name>.sql` files and are applied on startup.

## Production deployment on the T310

The T310 deployment is manual and requires human review. The server binary is copied to
`/opt/atalaya/bin/atalaya-server`, its SQLite file is kept in `/var/lib/atalaya/atalaya.db`, and both listeners
must remain bound to loopback only:

- `ATALAYA_DEVICE_PORT=8080`: API and WebSocket hostname protected by mTLS at Cloudflare.
- `ATALAYA_PANEL_PORT=8081`: panel hostname protected by Cloudflare Access login.

A systemd unit must set `Restart=always`, run as a dedicated user, and use
`/var/lib/atalaya/atalaya.db`. The tunnel routes one hostname to each loopback listener; it must not expose
any listener directly on the network. The complete checklist for verifying the existing `cloudflared`
service is in `docs/SETUP.md`, section 4; its `config.yml` is not copied or replaced.

Enrol a device manually after the certificate is issued:

```sh
sudo -u atalaya env ATALAYA_DATABASE_PATH=/var/lib/atalaya/atalaya.db \
  /opt/atalaya/bin/atalaya-server device add phone-1 "Móvil de prueba" \
  aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa

sudo -u atalaya env ATALAYA_DATABASE_PATH=/var/lib/atalaya/atalaya.db \
  /opt/atalaya/bin/atalaya-server device set-fingerprint phone-1 \
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
```

Without `sudo`, as root (for example after `su -`). The `atalaya` user has the `nologin` shell, so `su` needs
`-s /bin/sh`:

```sh
su -s /bin/sh -c 'ATALAYA_DATABASE_PATH=/var/lib/atalaya/atalaya.db /opt/atalaya/bin/atalaya-server device add phone-1 "Móvil de prueba" aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' atalaya
```

The values above are fake. Use the certificate's lowercase SHA-256 fingerprint without separators and never
store it or any private key in the repository.
The device prints the exact `device add` line, with its id and fingerprint, when its certificate is imported
(`apps/locator/README.md`, "Enrolment").

The smoke test is complete when: a request without a certificate returns `403` at the edge; a request with
the enrolled certificate returns `200` and stores a test fix; the panel redirects or challenges for login;
the service restarts after stopping and restarting; and no real hostname, certificate, private key or
location is in source control.

This is the final deployment configuration, not a disposable setup. The smoke test must run with the
same binary, database, loopback ports, systemd unit and Cloudflare Tunnel configuration that remain after
the test. A manual foreground process is only for isolated diagnosis, not for the smoke test or deployment.

## Release process

Server releases use UTC versions with the exact `YYYYMMDDHHMMSS` format, as decided in
`docs/adr/0004-server-release-versioning.md`. Example: `20261130230155`, with tag
`server-v20261130230155` and asset
`atalaya-server-x86_64-linux-20261130230155`.

The build runs on the operator's PC, never on the T310:

```sh
VERSION=20261130230155
TAG="server-v${VERSION}"
ASSET="atalaya-server-x86_64-linux-${VERSION}"

cargo test --manifest-path server/Cargo.toml --locked
cargo build --manifest-path server/Cargo.toml --release --locked \
  --target x86_64-unknown-linux-musl
cp "server/target/x86_64-unknown-linux-musl/release/atalaya-server" "$ASSET"
sha256sum "$ASSET" > SHA256SUMS
gh release create "$TAG" "$ASSET" SHA256SUMS \
  --repo redjhawk/atalaya \
  --title "Atalaya server $VERSION"
```

On the T310, the exact tag is downloaded and the SHA-256 is checked before `/opt/atalaya/bin/atalaya-server`
is replaced. `latest` is never used. The existing `cloudflared` service and its `config.yml` are not copied
or modified. The API hostname must route `/telemetry/*`, `/commands/*` and `/ws/*` to
`127.0.0.1:8080`; the panel hostname must route its panel paths to `127.0.0.1:8081`. mTLS and login
rules remain at the edge.

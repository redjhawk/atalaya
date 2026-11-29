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

The server starts, creates and migrates its SQLite database, and answers a health check. The operator enrols a device from the command line, and the enrolled device stores batches of fixes and battery and network samples through `POST /telemetry/{device}`, without duplicates on a resend, authenticated by its certificate fingerprint (ADR 0003). The panel lists a device's fixes by time range and shows them on a map: the last position of a day, its accuracy and time, and the day's trace. From the panel, a fresh fix can be requested: it waits as a command that the device takes with `GET /commands/{device}` and confirms with an ack.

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
      "network": { "type": "mobile", "signal": -90 }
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

Every field is required unless the table says otherwise. Unknown fields, at any level, are ignored and not stored. The body is at most 1 MiB.

Idempotency: an `id` already received for the device is not stored again and keeps its first values and reception time; fix ids and sample ids are independent of each other, and each device has its own. They stay known after a fingerprint change or a restart. A batch whose ids were partly received stores only the new ones.

| Status | When |
| --- | --- |
| `200` | The fingerprint header is exactly the one enrolled for `{device}` and the batch is valid. New items are stored with the reception time, which also becomes the device's last contact. The body is `{"fixes":[…],"samples":[…]}` (`application/json`): every `id` of the batch in request order, new and already received alike; drop them from the queue. An identical batch gets an identical body. |
| `400` | Right fingerprint, but the body is not valid: not JSON, over 1 MiB, no items, a repeated `id` or a broken rule. The text body is `invalid batch: <first problem>`, naming the field with its position, as in `fixes[1].lat`. |
| `401` | No header, unknown fingerprint, another device's fingerprint, unknown or revoked device. Always the same body, and checked before the body. |
| `503` | The database fails; nothing of the batch is stored. |

Every accepted request sets the device's last contact to its reception time, also when every `id` of the batch was already received. A rejected request stores nothing of the batch and leaves the last contact unchanged.

- A `401` or `503` batch may be resent unchanged later.
- A `400` batch must not be resent: the same body is always rejected with the same message, so drop it from the queue.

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
    "network": { "type": "mobile", "signal": -90 }
  }
}
```

- `last_contact`: Unix ms, server clock, when the server last accepted a `POST /telemetry/{device}` of the device; `null` when it never did. It does not depend on the stored fixes.
- `sample`: the device's sample with the highest `ts` (on equal `ts`, the last stored), with the values the device sent: `ts` (Unix ms, device clock), `battery.level`, `battery.charging`, `network.type` (`wifi`, `mobile` or `none`) and `network.signal` (dBm), present only when the sample had one. `null` when the device has no sample.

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
| `status` | `pending` (not delivered yet), `sent` (delivered by a query), `ok` or `error` (acked by the device). |
| `created_at` | Unix ms, server clock, when the command was created. |

Transitions: `pending` → `sent` when a query delivers it; `sent` → `ok` or `error` with an ack. There are no others.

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

## Map page: GET /map/{device}

Panel listener only. Open `http://127.0.0.1:8081/map/phone-1` in a browser. The page selects today (the browser's local calendar day, 23 or 25 hours on a clock change), loads its fixes from `/locations/{device}`, and shows on the map:

- the last fix of the day with a marker, a circle of radius `acc` metres, its local time (`HH:MM:SS`) and its `acc`;
- the day's trace as a line through the fixes in `ts` order (no line with one fix);
- the map fitted to the trace and the circle.

A date picker and the previous- and next-day buttons change the day. The page says so when it is loading, when the day has no fixes, when the device does not exist and when loading fails.

Between the controls and the map, a status block shows the device's battery ("72 %", "cargando" / "sin cargar"), network ("WiFi", "Datos móviles" or "Sin red", with the signal in dBm or "señal desconocida") and last seen ("hace N min", rounded down to minutes, hours or days). It is loaded once from `/status/{device}` when the page opens, does not follow the selected day, and the elapsed time updates every second without asking the server again. It says so while loading, when the device never reported, when it has no samples, and when loading fails; for an unknown device it is hidden.

The page, its script and stylesheet and Leaflet 1.9.4 (`static/leaflet/`, BSD-2-Clause, unmodified) are compiled into the binary and served under `/static/`; nothing is read from disk, so the binary alone is enough. Map tiles come from `https://tile.openstreetmap.org` without an API key, with the attribution "© OpenStreetMap contributors"; the browser requests them, not the server. A content security policy allows scripts, styles and fetches from the panel only and images from the panel and the tile server.

## Schema

Migrations in `migrations/`, applied on startup and by every subcommand:

- `devices`: `id`, `name`, `fingerprint` (unique, lowercase, `NULL` when revoked), `last_contact` (Unix ms, `NULL` until the first accepted telemetry request).
- `fixes`: `device_id`, `client_id` (the device's `id`, unique per device; `NULL` on fixes stored before batches), `lat`, `lon`, `acc`, `ts` (device clock), `prov`, `received_at` (server clock). Indexed by `(device_id, ts)` for range reads.
- `samples`: `device_id`, `client_id` (unique per device), `ts` (device clock), `battery_level`, `battery_charging`, `network_type`, `network_signal` (dBm, `NULL` when absent), `received_at` (server clock). Indexed by `(device_id, ts)` for the latest sample.
- `commands`: `id`, `device_id`, `type`, `status` (`pending`, `sent`, `ok` or `error`), `created_at` (server clock). Indexed by `(device_id, status)`.

## Configuration

Environment variables, all optional:

| Variable | Default | Meaning |
| --- | --- | --- |
| `ATALAYA_DEVICE_PORT` | `8080` | Port of the device API listener. |
| `ATALAYA_PANEL_PORT` | `8081` | Port of the panel listener. |
| `ATALAYA_DATABASE_PATH` | `atalaya.db` | SQLite file. Created on startup when missing. |
| `ATALAYA_FINGERPRINT_HEADER` | `x-client-cert-sha256` | Request header carrying the client certificate fingerprint, read on the device listener only. |

The server exits with an error message when a value is invalid.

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

Tests exercise public behavior at the HTTP boundary and the command line: the routers run in process against a temporary SQLite database, the CLI runs as a child process on the same file, and the end-to-end cases run the whole server over TCP. Shared helpers are in `tests/common/mod.rs`. The map page tests (`tests/map_browser.rs`) drive a headless Chromium through its DevTools pipe (`tests/browser/mod.rs`), in the `Europe/Madrid` time zone with a fixed clock and no external network: they need `chromium` or `google-chrome` on `PATH`, or `ATALAYA_TEST_BROWSER` set to the browser binary, and fail without one. Schema changes go in `migrations/` as `<version>_<name>.sql` files and are applied on startup.

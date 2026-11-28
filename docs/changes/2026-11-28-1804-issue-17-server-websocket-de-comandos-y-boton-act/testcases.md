# Test cases: conexión de comandos y «Actualizar ahora» (issue #17)

Specifications: `docs/specifications/command-websocket/functional.md` (`FR-WS`),
`docs/specifications/refresh-button/functional.md` (`FR-REFRESH`). Use cases: `UC-WS-001` to
`UC-WS-004`, `UC-REFRESH-001`, `UC-REFRESH-002`.

## Conventions

- **Example data** (obviously fake, never real):
  - Device `device-ejemplo`, fingerprint `FP_A` = `"a"` repeated 64 times.
  - Device `device-otro`, fingerprint `FP_B` = `"b"` repeated 64 times.
  - Replacement fingerprint `FP_C` = `"c"` repeated 64 times.
  - Fixes at fake coordinates: earlier fix `lat 10.0000, lon 20.0000, acc 15`; new fix
    `lat 10.0100, lon 20.0100, acc 8`.
- **Header**: the fingerprint travels in `X-Client-Cert-Sha256` (ADR 0003).
- **Integration level**: the device and panel routers are served on ephemeral loopback ports (as
  `Server::bind` / `axum::serve` in `server/tests/health.rs`) over a temporary SQLite database.
  Devices are enrolled, revoked and re-fingerprinted through the enrolment interface of #12
  (`device add`, `device revoke`, `device set-fingerprint`) against the same database. The test acts
  as the device with a WebSocket client over a real TCP connection, and as the panel with HTTP
  requests. Commands are created through `POST /locations/{device}/refresh` unless a case says it
  seeds rows.
- **Reading command state through the public interface** (never a direct query):
  - `pending`: `GET /commands/{device}` with the right identity returns it.
  - `sent`: `GET /commands/{device}` does not return it, and an HTTP ack `error` for it answers
    `200` with `"status":"error"` (an `ok`/`error` command would answer `200` only for its own
    status and `409` for the other).
  - `ok` (or `error`): an HTTP ack with the other final status answers `409 Conflict`.
- **"Receives nothing"** means no WebSocket text or binary message arrives within 1 second
  (pings are not messages).
- **"Still open"** means a later refresh for the device answers with `"status":"sent"` and its
  command arrives on that connection.
- **Time** (ping and idle timeout): the Tokio clock is paused and advanced (`start_paused`); time is
  the only thing mocked.
- **End-to-end level**: a browser on the running server, with the test or a script acting as the
  device client (WebSocket plus `POST /telemetry/{device}`). Network failures of the page are
  produced at the browser boundary (offline mode or request interception), never inside the page.

## Opening and identity

### TC-001: A device with its registered fingerprint opens the command connection

- Covers: FR-WS-001, FR-WS-007 · UC-WS-001 (main flow, A1)
- Level: integration
- Given `device-ejemplo` enrolled with `FP_A` and no commands.
- When the client sends `GET /ws/device-ejemplo` on the device API with `X-Client-Cert-Sha256: FP_A`
  and valid WebSocket upgrade headers.
- Then the response status is `101 Switching Protocols`, the client receives nothing, and the
  connection is still open.
- Corner cases: empty result (no pending commands).

### TC-002: Every invalid identity gets the same 401 as telemetry

- Covers: FR-WS-002 · UC-WS-001 (E1)
- Level: integration
- Given `device-ejemplo` with `FP_A`, `device-otro` with `FP_B`, and `device-revocado` enrolled and
  then revoked.
- When the client sends a valid WebSocket upgrade request to the device API in each case:
  1. `/ws/device-ejemplo` without the header;
  2. `/ws/device-ejemplo` with an empty header value;
  3. `/ws/device-ejemplo` with a fingerprint of no device (`"d"` × 64);
  4. `/ws/device-ejemplo` with `FP_B`;
  5. `/ws/device-inexistente` with `FP_A`;
  6. `/ws/device-revocado` with `FP_A` and with no header;
  7. `/ws/device-ejemplo` with `FP_A` in upper case (not exactly the registered value).
- Then every response is `401 Unauthorized`, no connection opens, and each response has the same
  status, headers relevant to the client (`content-type`) and body as `POST /telemetry/{device}`
  sent with the same path device and header in the same case.
- Corner cases: missing, empty, unknown, foreign and differently cased fingerprints; unknown and
  revoked devices.

### TC-003: Identity is checked before the upgrade

- Covers: FR-WS-003 · UC-WS-001 (E1)
- Level: integration
- Given the devices of TC-002.
- When the client sends each request of TC-002 as a plain `GET` with no upgrade headers, and again
  with only `Upgrade: websocket` (no `Sec-WebSocket-Key`).
- Then every response is `401 Unauthorized`, never `400`.
- Corner cases: invalid identity combined with an invalid upgrade request.

### TC-004: A valid identity without a WebSocket upgrade gets 400

- Covers: FR-WS-004, FR-WS-005 · UC-WS-001 (E2)
- Level: integration
- Given `device-ejemplo` with `FP_A` and one `pending` command created by a refresh (id kept as `X`).
- When the client sends `GET /ws/device-ejemplo` with `FP_A` (a) with no upgrade headers, (b) with
  `Upgrade: websocket` and `Connection: Upgrade` but no `Sec-WebSocket-Key`, (c) with
  `Sec-WebSocket-Version: 8`.
- Then each response is `400 Bad Request` and no connection opens; afterwards
  `GET /commands/device-ejemplo` with `FP_A` returns exactly one command, id `X`.
- Corner cases: incomplete and wrong-version upgrade headers.

### TC-005: Rejected openings change no command

- Covers: FR-WS-005 · UC-WS-001 (E1)
- Level: integration
- Given `device-ejemplo` with `FP_A` and `device-otro` with `FP_B`, each with one `pending` command
  (ids `X` and `Y`).
- When every rejected request of TC-002 is sent with upgrade headers.
- Then `GET /commands/device-ejemplo` with `FP_A` returns exactly `[X]` and
  `GET /commands/device-otro` with `FP_B` returns exactly `[Y]`, both with `"status":"sent"`.
- Corner cases: repeated rejected attempts.

## Sending commands

### TC-006: Pending commands are sent on opening, in order, and only once

- Covers: FR-WS-007, FR-WS-009 · UC-WS-001 (main flow, A3)
- Level: integration
- Given `device-ejemplo` with `FP_A` and seeded `REQUEST_LOCATION` commands: id 5
  `pending` `created_at 1700000002000`; id 4 `pending` `created_at 1700000001000`; id 3 `pending`
  `created_at 1700000001000`; id 6 `sent`; id 7 `ok`; id 8 `error`. (Seeded rows, because the
  refresh never leaves two pending commands of one device.)
- When the device opens the connection.
- Then it receives exactly three text messages, in this order:
  `{"id":3,"type":"REQUEST_LOCATION","status":"sent","created_at":1700000001000}`,
  `{"id":4,"type":"REQUEST_LOCATION","status":"sent","created_at":1700000001000}`,
  `{"id":5,"type":"REQUEST_LOCATION","status":"sent","created_at":1700000002000}`;
  then nothing; and `GET /commands/device-ejemplo` returns `{"commands":[]}`.
- Corner cases: equal `created_at` (tie broken by id); commands already in `sent`, `ok`, `error` not
  sent.

### TC-007: A connection only carries its own device's commands

- Covers: FR-WS-010 · UC-WS-001, UC-WS-002 (A3)
- Level: integration
- Given `device-ejemplo` (`FP_A`) and `device-otro` (`FP_B`); `device-otro` has one `pending`
  command `Y`.
- When `device-ejemplo` opens its connection, and then the panel refreshes `device-otro` again.
- Then `device-ejemplo` receives nothing; the refresh answers `200` with id `Y` and
  `"status":"pending"`; `GET /commands/device-otro` with `FP_B` returns exactly `[Y]`.
- Corner cases: another device connected while this one is not.

### TC-008: Refresh with the device connected delivers REQUEST_LOCATION at once

- Covers: FR-WS-008, FR-WS-012, FR-WS-009 · UC-WS-002 (main flow)
- Level: integration
- Given `device-ejemplo` connected, with no commands.
- When the panel sends `POST /locations/device-ejemplo/refresh`.
- Then the response is `201 Created` with `"type":"REQUEST_LOCATION"` and `"status":"sent"`; within
  1 second the device receives one text message whose `id`, `type`, `created_at` equal those of the
  response and whose `status` is `"sent"`; afterwards `GET /commands/device-ejemplo` returns
  `{"commands":[]}`.

### TC-009: Refresh with an existing pending command and the device connected sends it

- Covers: FR-WS-012 · UC-WS-002 (main flow, `200` branch)
- Level: integration
- Given `device-ejemplo` connected, and then a `pending` `REQUEST_LOCATION` id 9 seeded after the
  connection opened (so nothing pushed it).
- When the panel refreshes `device-ejemplo`.
- Then the response is `200 OK` with id `9` and `"status":"sent"`, the device receives id 9 within
  1 second, and `GET /commands/device-ejemplo` returns `{"commands":[]}`.

### TC-010: Refresh with the device disconnected stays pending and is delivered on connecting

- Covers: FR-WS-013, FR-WS-007, FR-WS-009, FR-WS-021 · UC-WS-002 (A1), UC-WS-001 (main flow)
- Level: integration (flow «Device desconectado» of the feature path)
- Given `device-ejemplo` with `FP_A`, never connected.
- When the panel refreshes it, and then the device opens the connection.
- Then the refresh answers `201` with `"status":"pending"`; on opening, the device receives that id
  with `"status":"sent"`; then `GET /commands/device-ejemplo` returns `{"commands":[]}`.

### TC-011: A command delivered by HTTP is not sent over the connection

- Covers: FR-WS-009 · UC-WS-001 (A3), UC-WS-002 (A4)
- Level: integration
- Given `device-ejemplo` disconnected with one `pending` command `X`.
- When the device calls `GET /commands/device-ejemplo` (receives `X`) and then opens the connection.
- Then the connection receives nothing.

### TC-012: Opening and polling at the same time deliver each command once

- Covers: FR-WS-009 · UC-WS-001 (A3)
- Level: integration
- Given `device-ejemplo` disconnected with one `pending` command `X`.
- When the device opens the connection and calls `GET /commands/device-ejemplo` concurrently
  (repeated 20 times with a fresh command each round).
- Then in every round, `X` appears exactly once in total across the connection messages and the HTTP
  response.
- Corner cases: concurrency.

### TC-013: Simultaneous refreshes with the device connected never duplicate a delivery

- Covers: FR-WS-008, FR-WS-009, FR-WS-012 · UC-WS-002
- Level: integration
- Given `device-ejemplo` connected.
- When the panel sends 5 refreshes concurrently.
- Then every response has `"status":"sent"`, every id in the responses arrives on the connection
  exactly once, and no id arrives twice.
- Corner cases: concurrency, repeated action.

## Re-checking identity on an open connection

### TC-014: Revoking a connected device closes the connection instead of sending

- Covers: FR-WS-006 · UC-WS-002 (E1), UC-WS-004 (A4)
- Level: integration
- Given `device-ejemplo` connected with `FP_A`.
- When `device revoke device-ejemplo` runs and then the panel refreshes `device-ejemplo`.
- Then the refresh answers `201` with `"status":"pending"`; the client receives no command message
  and sees the connection closed within 1 second; after `device set-fingerprint device-ejemplo FP_A`,
  `GET /commands/device-ejemplo` with `FP_A` returns that command.

### TC-015: Changing the fingerprint of a connected device closes the connection

- Covers: FR-WS-006 · UC-WS-002 (E1)
- Level: integration
- Given `device-ejemplo` connected with `FP_A`.
- When `device set-fingerprint device-ejemplo FP_C` runs and then the panel refreshes it.
- Then the refresh answers `"status":"pending"`; the connection closes without a command message;
  `GET /commands/device-ejemplo` with `FP_C` returns that command.

### TC-016: An ack after revocation is not applied and closes the connection

- Covers: FR-WS-006 · UC-WS-003 (E3)
- Level: integration
- Given `device-ejemplo` connected that received command `X` over the connection (`sent`).
- When `device revoke device-ejemplo` runs and the device sends `{"id":X,"status":"ok"}` over the
  connection.
- Then the connection closes; after `device set-fingerprint device-ejemplo FP_A`, an HTTP ack
  `{"id":X,"status":"error"}` answers `200` with `"status":"error"` (so `X` was still `sent`).

## Ack over the connection

### TC-017: A valid ack over the connection sets the final status

- Covers: FR-WS-014 · UC-WS-003 (main flow)
- Level: integration
- Given `device-ejemplo` connected that received `X` and `Z` over the connection.
- When the device sends `{"id":X,"status":"ok"}` and `{"id":Z,"status":"error"}`.
- Then the server sends nothing back; an HTTP ack `{"id":X,"status":"error"}` answers `409`; an HTTP
  ack `{"id":Z,"status":"ok"}` answers `409`; the connection is still open.
- Corner cases: both final statuses; extra fields in the ack (`{"id":X,"status":"ok","extra":1}`)
  behave the same.

### TC-018: Acks the HTTP ack would reject change nothing and keep the connection open

- Covers: FR-WS-015 · UC-WS-003 (E1)
- Level: integration
- Given `device-ejemplo` connected that received `X` (`sent`) and confirmed `W` as `ok`; a `pending`
  command `P` of `device-ejemplo` seeded after opening; `device-otro` with a `pending` command `Y`.
- When the device sends, one per message: `hola`; `{}`; `{"status":"ok"}`; `{"id":X}`;
  `{"id":"7","status":"ok"}`; `{"id":7.5,"status":"ok"}`; `{"id":0,"status":"ok"}`;
  `{"id":X,"status":"done"}`; `{"id":999999,"status":"ok"}`; `{"id":Y,"status":"ok"}`;
  `{"id":P,"status":"ok"}`; `{"id":W,"status":"error"}`.
- Then the server sends nothing in response to any of them; the connection is still open; `X` is
  still `sent` (HTTP ack `error` answers `200` with `"status":"error"`, checked last); `W` is still
  `ok` (HTTP ack `error` answers `409`); `GET /commands/device-otro` returns `[Y]`; the refresh that
  proves the connection open answers `200` with id `P` and `"status":"sent"`.
- Corner cases: invalid input, unknown id, other device's command, pending command, conflicting
  final status.

### TC-019: A repeated ack changes nothing

- Covers: FR-WS-016 · UC-WS-003 (A1)
- Level: integration
- Given `device-ejemplo` connected that received `X`.
- When it sends `{"id":X,"status":"ok"}` three times.
- Then the server sends nothing back, the connection is still open, an HTTP ack `ok` answers `200`
  with `"status":"ok"` and an HTTP ack `error` answers `409`.
- Corner cases: repeated action.

### TC-020: Other device messages are ignored

- Covers: FR-WS-017 · UC-WS-003 (E2)
- Level: integration
- Given `device-ejemplo` connected that received `X`.
- When it sends the text `{"type":"fix","lat":10.0,"lon":20.0}`, an empty text message, a binary
  message `[0x01, 0x02]`, and a binary message whose bytes are `{"id":X,"status":"ok"}`.
- Then the server sends nothing back, the connection is still open, and `X` is still `sent` (HTTP ack
  `error` answers `200` with `"status":"error"`).
- Corner cases: an ack carried in a binary message is not an ack.

### TC-021: Acks work across channels

- Covers: FR-WS-018 · UC-WS-003 (A2)
- Level: integration
- Given `device-ejemplo` connected that received `X` over the connection, and a command `H` seeded
  `pending` after the connection opened (so nothing pushed it) that the device then received through
  `GET /commands/device-ejemplo`.
- When the device acks `X` with HTTP `{"id":X,"status":"ok"}` and acks `H` over the connection with
  `{"id":H,"status":"ok"}`.
- Then the HTTP ack answers `200` with `"status":"ok"`, and an HTTP ack `{"id":H,"status":"error"}`
  answers `409`.

## Keeping alive and closing

### TC-022: The server pings at least every 30 seconds and keeps a responsive device connected

- Covers: FR-WS-019, FR-WS-020 · UC-WS-004 (main flow)
- Level: integration (paused clock)
- Given `device-ejemplo` connected, its client answering every ping with a pong.
- When 120 seconds of virtual time pass.
- Then the client receives a ping in every 30-second window (at least 4 pings), and the connection
  is still open at 120 seconds.

### TC-023: A silent device is disconnected after 60 seconds

- Covers: FR-WS-020, FR-WS-021 · UC-WS-004 (A2)
- Level: integration (paused clock)
- Given `device-ejemplo` connected, its client never answering pings nor sending anything.
- When virtual time advances.
- Then at 45 seconds the connection is still open; by 61 seconds the server has closed it; a refresh
  after the close answers `"status":"pending"`.
- Corner cases: a second client that sends no pongs but sends a text message (`hola`) every
  20 seconds is still open at 120 seconds ("any message" resets the silence).

### TC-024: When the device closes, new commands stay pending until it reconnects

- Covers: FR-WS-021, FR-WS-011 · UC-WS-004 (A1), UC-WS-001 (A4), UC-WS-002 (A2)
- Level: integration
- Given `device-ejemplo` connected.
- When the client sends a close frame and drops the socket, and then the panel refreshes.
- Then the refresh answers `201` with `"status":"pending"`; a new connection of the device receives
  that command; `GET /commands/device-ejemplo` afterwards returns `{"commands":[]}`.
- Corner cases: refresh immediately after the close (the send either finds no connection or fails;
  both leave the command `pending`).

### TC-025: A new connection replaces the previous one

- Covers: FR-WS-022 · UC-WS-001 (A2), UC-WS-004 (A3)
- Level: integration
- Given `device-ejemplo` connected through connection 1.
- When it opens connection 2, and then the panel refreshes twice (acking the first command over
  connection 2 between refreshes).
- Then connection 1 is closed by the server and receives no command; both commands arrive on
  connection 2 only; the closing of connection 1 does not disconnect connection 2 (the second refresh
  still answers `"status":"sent"`).
- Corner cases: repeated action; cleanup of the old connection must not remove the new one.

### TC-026: A rejected opening does not replace the open connection

- Covers: FR-WS-022, FR-WS-005 · UC-WS-001 (A2, E1, E2)
- Level: integration
- Given `device-ejemplo` connected with `FP_A`.
- When a `401` opening (`/ws/device-ejemplo` with `FP_B`) and a `400` opening (`FP_A`, no upgrade
  headers) are sent.
- Then the existing connection is still open and receives the next refresh's command.

### TC-027: Shutdown closes the connection quickly and keeps pending commands

- Covers: FR-WS-023 · UC-WS-004 (A5)
- Level: integration (`Server::bind` / `Server::run` with a shutdown future on a temporary database
  file)
- Given the server running, `device-ejemplo` connected, and `device-otro` (not connected) with a
  `pending` command `Y`.
- When the shutdown future completes.
- Then `run` returns within 5 seconds, the client sees its connection closed, and after starting a
  new server on the same database file `GET /commands/device-otro` with `FP_B` returns `[Y]`.

### TC-028: SIGTERM and Ctrl-C stop the binary with a connection open

- Covers: FR-WS-023 · UC-WS-004 (A5)
- Level: end-to-end (the built binary as a process)
- Given the server binary running on a temporary database with `device-ejemplo` connected.
- When the process receives `SIGTERM` (and, in a second run, `SIGINT`).
- Then the process exits within 5 seconds and the client sees the connection closed.

## Listeners and server errors

### TC-029: The panel has no command connection

- Covers: FR-WS-024 · UC-WS-001 (E3)
- Level: integration
- Given `device-ejemplo` with `FP_A` and one `pending` command `X`.
- When `GET /ws/device-ejemplo` is sent to the panel listener (a) with neither header, (b) with
  `FP_A`, (c) with upgrade headers, (d) with both.
- Then each response is `404 Not Found`, none is `101`, and `GET /commands/device-ejemplo` on the
  device API returns `[X]`.

### TC-030: Database failure when opening gives 503

- Covers: FR-WS-025 · UC-WS-001 (E4)
- Level: integration
- Given `device-ejemplo` enrolled with `FP_A`, and the database pool closed (as in
  `health_fails_when_the_database_is_unavailable`).
- When the device sends a valid upgrade request with `FP_A`.
- Then the response is `503 Service Unavailable` and no connection opens.

### TC-031: Database failure when sending leaves the command pending and unsent

- Covers: FR-WS-025, FR-WS-013, FR-WS-011 · UC-WS-001 (E5), UC-WS-002 (E2)
- Level: integration (fault injected in the real test database, e.g. a SQLite trigger that raises an
  error on the write that marks a command as `sent`)
- Given `device-ejemplo` connected and the fault installed.
- When the panel refreshes `device-ejemplo`; separately, with the device disconnected and one
  `pending` command, the device opens the connection with the fault installed.
- Then the refresh answers `201` with `"status":"pending"`; in both paths the client receives no
  command message; after removing the fault, `GET /commands/device-ejemplo` returns those commands.
- Corner cases: server error; a command never ends `sent` without being sent.

## Documentation

### TC-032: The README documents the command connection

- Covers: FR-WS-026 · UC-WS-001 to UC-WS-004 (contract the locator follows)
- Level: integration (a test reading `server/README.md`), plus review
- Given `server/README.md`.
- When it is read.
- Then it contains: `GET /ws/{device}` on the device API only; identity by `X-Client-Cert-Sha256`;
  `401`, `400`, `404` (panel) and `503` each with its cause; a server→device example message with
  `"type": "REQUEST_LOCATION"` and `"status": "sent"`; a device→server ack example
  `{ "id": 7, "status": "ok" }`; the order (`created_at`, then `id`, ascending); ping every
  30 seconds and close after 60 seconds of silence; that a new connection replaces the previous one;
  that an ack over the connection gets no response. Example fingerprints and ids are obviously fake.

## «Actualizar ahora» on the map

All cases in this section run end-to-end in a browser on the running server, with `device-ejemplo`
holding today's earlier fix (`10.0000, 20.0000`) and a script acting as the device.

### TC-040: The button appears on the map of an existing device only

- Covers: FR-REFRESH-001 · UC-REFRESH-001 (main flow step 1, E1)
- Level: end-to-end
- Given the map of `device-ejemplo` and of `device-inexistente`.
- When the page of `device-ejemplo` is shown with today selected, then with yesterday selected; and
  the page of `device-inexistente` is shown.
- Then the `device-ejemplo` page shows a button labelled «Actualizar ahora» on both days; the
  `device-inexistente` page shows the "device does not exist" message and no such button.
- Corner cases: narrow screen (360 px wide): the button is visible and usable without horizontal
  scrolling; keyboard: the button is reachable with Tab and activates with Enter and with Space.

### TC-041: While the request is in flight the button is disabled and the page says it is sending

- Covers: FR-REFRESH-002 · UC-REFRESH-001 (step 3)
- Level: end-to-end (refresh response delayed 3 seconds at the browser boundary)
- Given the map of `device-ejemplo`.
- When the button is pressed, and pressed again (click and Enter) while the response is delayed.
- Then during the delay the button is disabled and the indicator says the request is being sent;
  exactly one `POST /locations/device-ejemplo/refresh` is made.
- Corner cases: repeated action (double click).

### TC-042: Device connected: the page says the request was sent to the device

- Covers: FR-REFRESH-003, FR-REFRESH-006 · UC-REFRESH-001 (main flow), UC-WS-002
- Level: end-to-end
- Given `device-ejemplo` connected through the script.
- When the button is pressed.
- Then the indicator says the request was sent to the device and the page waits for the new fix; the
  script receives `REQUEST_LOCATION` with `"status":"sent"`; the button can be pressed again.

### TC-043: Device disconnected: the page says the request stays pending

- Covers: FR-REFRESH-004, FR-REFRESH-006 · UC-REFRESH-001 (A1), UC-WS-002 (A1)
- Level: end-to-end
- Given `device-ejemplo` not connected.
- When the button is pressed.
- Then the indicator says the device is not connected, the request stays pending and will be sent
  when it connects, and that the page waits for the new fix; the button can be pressed again.

### TC-044: A failed request is reported and the map does not change

- Covers: FR-REFRESH-005 · UC-REFRESH-001 (E2)
- Level: end-to-end (failures produced at the browser boundary)
- Given the map of `device-ejemplo` showing the earlier fix.
- When the button is pressed while the refresh (a) answers `404`, (b) answers `503`, (c) fails with
  the browser offline.
- Then in each case the indicator says the update could not be requested, the button can be pressed
  again, the marker stays at `10.0000, 20.0000`, and a fix the script sends afterwards does not
  appear within 15 seconds (the page is not waiting).
- Corner cases: server error, network error, unknown device.

### TC-045: A new press replaces the indicator

- Covers: FR-REFRESH-006 · UC-REFRESH-001 (A2)
- Level: end-to-end
- Given `device-ejemplo` connected, the button pressed once (indicator: sent to the device).
- When the script closes the connection and the button is pressed again.
- Then the page shows only the pending indicator; the "sent to the device" text is gone.
- Corner cases: repeated action.

### TC-046: Device connected: the new fix appears without reloading

- Covers: FR-REFRESH-007, FR-REFRESH-008 · UC-REFRESH-002 (main flow), UC-WS-002, UC-WS-003
- Level: end-to-end (flow «Device conectado» of the feature path)
- Given `device-ejemplo` connected, the map showing today's earlier fix.
- When the button is pressed; the script receives `REQUEST_LOCATION`, posts the fix
  `10.0100, 20.0100, acc 8` with `ts` 12:00:00 local time, and acks `ok` over the connection.
- Then within 10 seconds, without reloading, the marker is at `10.0100, 20.0100` with a circle of
  8 m and shows `12:00:00` and acc `8`; today's trace joins `10.0000, 20.0000` and
  `10.0100, 20.0100`; both are in view; the indicator says the new fix arrived at `12:00:00`; and the
  page makes no more checks for a new fix.

### TC-047: Device disconnected: the fix appears when the device connects later

- Covers: FR-REFRESH-007, FR-REFRESH-008, FR-REFRESH-009 · UC-REFRESH-002 (main flow, A2),
  UC-WS-001
- Level: end-to-end (flow «Device desconectado» of the feature path)
- Given `device-ejemplo` not connected.
- When the button is pressed, 2 minutes pass, then the script opens the connection, receives
  `REQUEST_LOCATION` and posts the new fix.
- Then the page is still waiting after 2 minutes, and within 10 seconds of the fix the map shows it
  as the last position and the indicator says it arrived.
- Corner cases: long wait with no time limit.

### TC-048: Viewing another day, the page switches to today when the fix arrives

- Covers: FR-REFRESH-007, FR-REFRESH-009 · UC-REFRESH-002 (A1)
- Level: end-to-end
- Given `device-ejemplo` connected and yesterday selected; in a second run, today selected and
  yesterday chosen after pressing.
- When the button is pressed and the script posts the new fix.
- Then within 10 seconds today is the selected day and the map shows the new fix as the last
  position.

### TC-049: Only a fix received after the press counts as the new fix

- Covers: FR-REFRESH-007, FR-REFRESH-008 · UC-REFRESH-002
- Level: end-to-end
- Given `device-ejemplo` not connected; the script posts a fix just before the button is pressed.
- When the button is pressed and nothing else is sent for 20 seconds; then the script posts a fix
  whose `ts` is 2 minutes before the press.
- Then for those 20 seconds the indicator still says it is waiting; after the second fix (received
  after the press) the indicator says the new fix arrived.
- Corner cases: empty result (no new fix yet); device clock behind the press.

### TC-050: Check failures keep the map and keep waiting

- Covers: FR-REFRESH-010 · UC-REFRESH-002 (E1)
- Level: end-to-end (the page's checks fail at the browser boundary)
- Given the page waiting for the new fix after a press.
- When for 30 seconds every check answers `503` (and in a second run the browser is offline), the
  script posts the new fix meanwhile, and then the checks work again.
- Then during the failures the map still shows the earlier fix and the indicator still says it is
  waiting; within 10 seconds of the checks working again the new fix is shown.
- Corner cases: server error, network error.

### TC-051: Reloading stops waiting but the command stays on the server

- Covers: FR-REFRESH-009 · UC-REFRESH-002 (A3)
- Level: end-to-end
- Given `device-ejemplo` not connected, the button pressed (pending).
- When the page is reloaded, and then the script opens the connection.
- Then the reloaded page shows no refresh indicator, and the script receives `REQUEST_LOCATION`.

## Coverage

| Requirement | Test cases |
|---|---|
| FR-WS-001 | TC-001 |
| FR-WS-002 | TC-002 |
| FR-WS-003 | TC-003 |
| FR-WS-004 | TC-004 |
| FR-WS-005 | TC-004, TC-005, TC-026 |
| FR-WS-006 | TC-014, TC-015, TC-016 |
| FR-WS-007 | TC-001, TC-006, TC-010 |
| FR-WS-008 | TC-008, TC-013 |
| FR-WS-009 | TC-006, TC-008, TC-010, TC-011, TC-012, TC-013 |
| FR-WS-010 | TC-007 |
| FR-WS-011 | TC-024, TC-031 |
| FR-WS-012 | TC-008, TC-009, TC-013 |
| FR-WS-013 | TC-010, TC-031 |
| FR-WS-014 | TC-017 |
| FR-WS-015 | TC-018 |
| FR-WS-016 | TC-019 |
| FR-WS-017 | TC-020 |
| FR-WS-018 | TC-021 |
| FR-WS-019 | TC-022 |
| FR-WS-020 | TC-022, TC-023 |
| FR-WS-021 | TC-010, TC-023, TC-024 |
| FR-WS-022 | TC-025, TC-026 |
| FR-WS-023 | TC-027, TC-028 |
| FR-WS-024 | TC-029 |
| FR-WS-025 | TC-030, TC-031 |
| FR-WS-026 | TC-032 |
| FR-REFRESH-001 | TC-040 |
| FR-REFRESH-002 | TC-041 |
| FR-REFRESH-003 | TC-042 |
| FR-REFRESH-004 | TC-043 |
| FR-REFRESH-005 | TC-044 |
| FR-REFRESH-006 | TC-042, TC-043, TC-045 |
| FR-REFRESH-007 | TC-046, TC-047, TC-048, TC-049 |
| FR-REFRESH-008 | TC-046, TC-047, TC-049 |
| FR-REFRESH-009 | TC-047, TC-048, TC-051 |
| FR-REFRESH-010 | TC-050 |

| Use case | Test cases |
|---|---|
| UC-WS-001 | TC-001 to TC-007, TC-010 to TC-012, TC-024 to TC-026, TC-029 to TC-031, TC-047 |
| UC-WS-002 | TC-007 to TC-010, TC-013 to TC-015, TC-024, TC-031, TC-042, TC-043, TC-046 |
| UC-WS-003 | TC-016 to TC-021, TC-046 |
| UC-WS-004 | TC-014, TC-022 to TC-025, TC-027, TC-028 |
| UC-REFRESH-001 | TC-040 to TC-045 |
| UC-REFRESH-002 | TC-046 to TC-051 |

User flows with an integration or end-to-end case: device connected (TC-008, TC-046), device
disconnected (TC-010, TC-047), ack over the connection (TC-017), keep-alive and closing (TC-022 to
TC-028).

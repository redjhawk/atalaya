# Technical specification: command connection over WebSocket

Functional specification: `functional.md` (this folder). Origin: issue #17 (parent #2). Use cases:
`docs/use-cases/command-websocket/`. Test cases:
`docs/changes/2026-11-28-1804-issue-17-server-websocket-de-comandos-y-boton-act/testcases.md`.
Decision: ADR 0003 (the device is identified by the forwarded certificate fingerprint, trusted on the
device listener only). Companion: `docs/specifications/refresh-button/technical.md` (the panel side of
the same change).

Sensitive change (AGENTS.md rule 6: device identification, a new authenticated channel): the PR needs
human approval. No schema migration.

## Prerequisites: #12, #16 and #14 merged first

This change extends code that is **not yet on `main` nor on this branch**:

- #12 (PR #36, branch `ai-dev/issue-12`): `devices` and `fixes` tables, `POST /telemetry/{device}`,
  `device add` / `set-fingerprint` / `revoke` CLI, `busy_timeout(5 s)`,
  `device_router(pool, fingerprint_header)`, the test helpers in `server/tests/common/mod.rs`
  (`Db`, `Cli`, `RunningServer`, `ServerProcess`, `send`, `request`, `fix_request`, `FP_A`, `FP_B`,
  `FP_C`, `HEADER`, `default_header`, `now_ms`, `DEADLINE`).
- #16 (branch `ai-dev/issue-16`, technical spec `docs/specifications/command-queue/technical.md`): the
  `commands` table, `identity.rs` (`DeviceState`, `Identity`, `authenticate`, `still_enrolled`,
  `unauthorized`, `database_unavailable`), `commands.rs` (`Command`, `CommandStatus`, `Ack`, `refresh`,
  `query`, `ack`) and its test helpers (`refresh_request`, `commands_request`, `ack_request`, `json`,
  `ids`, `send_full`, `seed_command`, `response_over_tcp`).
- #14 (branch `ai-dev/issue-14`, technical spec `docs/specifications/location-map/technical.md`): the
  map page, `locations.rs`, `panel_assets.rs`, `server/static/`, and the browser driver
  `server/tests/browser/mod.rs` (used by the refresh-button side only).

Before the tests stage, these three must be merged into `main` and `main` merged into this branch
(manual follow-up 1). If they are not, the tests stage writes `blocked.md` naming them; it never
re-creates their tables, routes or helpers. Every name above is the one in those specifications; if
their review renames one, the code stages use the merged name.

## Tiers

| Tier | Change |
| --- | --- |
| Server HTTP, device API | New `GET /ws/{device}` (WebSocket), behind the shared fingerprint check. |
| Server HTTP, panel | `POST /locations/{device}/refresh` (#16) delivers over the connection when one is open. New `GET /locations/{device}/latest` (see the refresh-button technical spec). |
| Server in-memory state | New registry of open command connections, shared by the two routers of one server. |
| Server persistence (SQLite) | Not affected in schema: no migration. Uses #16's `commands` table and #12's `devices`. |
| Server static files (`server/static/`) | The map page gains the button (refresh-button technical spec). |
| Locator app (`apps/locator/`) | Not affected: the client of the connection is a later change; `server/README.md` is its contract. |
| Agent (`agent/`) | Not affected. |

No new dependency. axum's `ws` feature is already enabled in `server/Cargo.toml`; tokio's `sync` and
`time` features cover the channels and timers. The tests use a minimal WebSocket client written over
`tokio::net::TcpStream` (see "Test files"), because no WebSocket client crate is a direct
dependency.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-WS-001 | FR-WS-001, FR-WS-002, FR-WS-003 | `GET /ws/{device}` is handled by `command_connection::open`, which takes the upgrade as `Result<WebSocketUpgrade, WebSocketUpgradeRejection>` and runs `identity::authenticate` **first**. A path rejection or any identity failure returns `identity::unauthorized()`, the same bytes as telemetry, whatever the upgrade headers. |
| TS-WS-002 | FR-WS-004, FR-WS-005 | After a successful identity check, any `WebSocketUpgradeRejection` (missing or wrong `Connection`/`Upgrade`, missing `Sec-WebSocket-Key`, version other than 13, a connection hyper cannot upgrade) returns `400`, `text/plain; charset=utf-8`, body `not a websocket upgrade\n`. A rejected opening touches neither the database nor the registry. |
| TS-WS-003 | FR-WS-025 | A database error during the identity check returns `identity::database_unavailable()` (`503`). |
| TS-WS-004 | FR-WS-022, FR-WS-021 | An accepted opening registers the connection in `Connections` **before** returning `101`, replacing (and so closing) the device's previous entry. The entry is removed when its connection ends, only if it is still the same connection (`conn_id` check). |
| TS-WS-005 | FR-WS-007, FR-WS-009, FR-WS-010 | The connection task first sends every `pending` command of its device, ordered by `created_at, id`, each through the delivery procedure (TS-WS-006). |
| TS-WS-006 | FR-WS-006, FR-WS-009, FR-WS-011, FR-WS-025 | Delivery of one command, by the connection task only: one `BEGIN IMMEDIATE` transaction that re-checks the opening fingerprint, marks the command `sent` only if it is still `pending` for this device, writes the message to the socket, and commits only after the write succeeded. Any failure before the commit rolls back, so the command stays `pending`. |
| TS-WS-007 | FR-WS-008, FR-WS-012, FR-WS-013 | After #16's refresh transaction commits, the refresh handler asks the device's open connection (if any) to deliver the command and waits for the outcome; the response `status` is `sent` when delivered, `pending` otherwise. Status codes `201`/`200` stay #16's. |
| TS-WS-008 | FR-WS-014, FR-WS-015, FR-WS-016, FR-WS-018 | A text message is parsed with #16's ack rules (`commands::parse_ack`) and applied with #16's ack logic (`commands::apply_ack`), the same code the HTTP ack uses. The outcome is never answered. |
| TS-WS-009 | FR-WS-006 | If `apply_ack` finds the opening fingerprint no longer enrolled, nothing is applied and the server closes the connection. |
| TS-WS-010 | FR-WS-017 | Binary messages, text that is not a valid ack, pings and pongs from the device change nothing. |
| TS-WS-011 | FR-WS-019, FR-WS-020 | The task sends a ping every `KeepAlive::ping_every` (default 30 s) and closes the connection when nothing has been received for `KeepAlive::silence_limit` (default 60 s). Every received frame resets the silence. |
| TS-WS-012 | FR-WS-023 | `Server::run` closes every command connection when the shutdown future completes, waits at most 1 s for them, and then closes the pool. New openings after that answer `503`. |
| TS-WS-013 | FR-WS-024 | `/ws/{device}` is added to `device_router` only. The panel answers `404` by construction. |
| TS-WS-014 | FR-WS-026 | `server/README.md` documents the connection (see "README"). |

## Components

### `server/src/command_connection.rs` (new)

Public items:

```rust
/// Keep-alive timing of a command connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepAlive {
    pub ping_every: Duration,     // default 30 s
    pub silence_limit: Duration,  // default 60 s
}
impl Default for KeepAlive { /* 30 s, 60 s */ }

/// The open command connections of one server, at most one per device.
#[derive(Clone)]
pub struct Connections { inner: Arc<Inner> }

impl Connections {
    pub fn new(keep_alive: KeepAlive) -> Self;
    /// Closes every open connection, refuses new ones, and waits until all
    /// have ended or 1 s has passed.
    pub async fn close_all(&self);
}
```

Crate-internal items:

- `struct Inner { keep_alive, entries: std::sync::Mutex<HashMap<String, Entry>>, next_id: AtomicU64,
  closing: watch::Sender<bool>, ended: tokio::sync::Notify }`. The mutex is never held across an
  `.await`.
- `struct Entry { conn_id: u64, requests: mpsc::Sender<Deliver> }` (channel capacity 32).
- `struct Deliver { command_id: i64, reply: oneshot::Sender<Delivery> }`.
- `pub(crate) enum Delivery { Sent, AlreadyDelivered(CommandStatus), NotSent }`.
- `pub(crate) async fn Connections::deliver(&self, device: &str, command_id: i64) -> Delivery`:
  clones the device's `requests` sender under the lock (none → `NotSent`), sends the request, awaits
  the reply. A closed channel or a dropped reply → `NotSent`.
- `struct Registration { connections, device, conn_id }` with `Drop` removing the entry if its
  `conn_id` still matches, then `ended.notify_waiters()`.
- `struct Session { requests: mpsc::Receiver<Deliver>, closing: watch::Receiver<bool>, keep_alive,
  _registration: Registration }`, returned by `Connections::register` (`None` once closing; the
  `closing` flag is set and read under the `entries` lock). Moved into the `on_upgrade` callback, so
  a failed upgrade (callback dropped by axum) also deregisters.
- `pub async fn open(State<DeviceState>, Result<Path<String>, PathRejection>, HeaderMap,
  Result<WebSocketUpgrade, WebSocketUpgradeRejection>) -> Response` (the handler).
- `async fn run(socket: WebSocket, identity: Identity, pool: SqlitePool, session: Session)` (the
  connection task).

`Connections::new` is the only constructor; `Connections` lives in `DeviceState` and `PanelState`.

### `server/src/identity.rs` (#16, extended)

`DeviceState` gains `pub connections: Connections`. Nothing else changes; telemetry and #16's handlers
ignore the field.

### `server/src/commands.rs` (#16, refactored)

- Extract from #16's `ack` handler, unchanged in behaviour:
  - `pub(crate) fn parse_ack(bytes: &[u8]) -> Option<Ack>`: `serde_json::from_slice` and `id >= 1`.
  - `pub(crate) async fn apply_ack(pool: &SqlitePool, identity: &Identity, ack: &Ack) ->
    Result<AckOutcome, sqlx::Error>` with `enum AckOutcome { NotEnrolled, NotFound, Applied(Command),
    Unchanged(Command), Conflict }`: #16's TS-COMMAND-006 transaction (`BEGIN IMMEDIATE`,
    `still_enrolled`, select by `id` and `device_id`, update only from `sent`).
  - The HTTP `ack` maps `NotEnrolled` → `401`, `NotFound` → `404`, `Applied`/`Unchanged` → `200`,
    `Conflict` → `409`, `Err` → `503`, as before.
- `refresh` takes `State<PanelState>` (it needs `connections`) and, after its transaction commits,
  calls `connections.deliver(&device, command.id)` and sets `command.status` from the outcome
  (TS-WS-007). Its status code (`201`/`200`) and its `404`/`503` paths are unchanged; on `404` and
  `503` nothing is delivered.
- `Command` keeps its field order `id, type, status, created_at`: `serde_json::to_string(&command)`
  is the exact server→device message (TC-006 compares strings).

### `server/src/lib.rs`

- `pub mod command_connection;` and `pub use command_connection::{Connections, KeepAlive};`.
- `#[derive(Clone)] pub struct PanelState { pub pool: SqlitePool, pub connections: Connections }`
  with `FromRef<PanelState> for SqlitePool`, so #14's handlers (`State<SqlitePool>`) compile
  unchanged.
- New:

  ```rust
  /// Both routers of one server, sharing one registry of command connections.
  pub struct Routers { pub device: Router, pub panel: Router, pub connections: Connections }

  pub fn routers(pool: SqlitePool, fingerprint_header: HeaderName, keep_alive: KeepAlive) -> Routers;
  ```

- `device_router(pool, fingerprint_header)` and `panel_router(pool)` keep their signatures and
  return the device / panel routes (private `device_routes(DeviceState)` and
  `panel_routes(PanelState)`, shared with `routers`) on a registry of their own.
  Built separately, a panel refresh never reaches a connection of another router (they answer
  `pending`). Existing tests that use them are unaffected.
- Device route: `.route("/ws/{device}", get(command_connection::open))`.
- `Server::run`: builds both routers with one `routers(..., KeepAlive::default())`. The task that
  awaits `shutdown` calls `connections.close_all().await` **and** drops `stop`, so the listeners'
  graceful shutdown and the closing of the connections start together. After `try_join!` it awaits
  `close_all()` once more (idempotent) before `pool.close()`.

  axum's graceful shutdown does not track upgraded connections: `on_upgrade` runs the callback in a
  detached `tokio::spawn`. Without `close_all`, `run` would return with the connection still open in
  the runtime (TC-027).

## Data flow

### Opening: `GET /ws/{device}` (device API)

1. `identity::authenticate(&state, device, &headers)` → `401` / `503` (TS-WS-001, TS-WS-003). This
   reads `devices` only; no command changes (FR-WS-005).
2. Upgrade rejection → `400 not a websocket upgrade\n` (TS-WS-002).
3. Registry closing (shutdown started) → `503 shutting down\n`.
4. Register: lock, `conn_id = next_id`, create `mpsc::channel(32)`, insert `Entry` for the device.
   The replaced entry's sender is dropped; its task sees its request channel closed and ends
   (step "Closing"). Unlock.
5. Configure the upgrade: `max_message_size(64 * 1024)`, `max_frame_size(64 * 1024)` (the HTTP ack's
   body limit).
6. `upgrade.on_upgrade(move |socket| run(socket, identity, pool, receiver, closing, keep_alive,
   registration))` → `101`.

Registering in step 4, before the response, means a refresh sent after the client saw `101` always
finds the new connection (TC-025). Requests queued before the task starts wait in the channel.

### Connection task

1. **Opening flush** (TS-WS-005): `SELECT id FROM commands WHERE device_id = ? AND status = 'pending'
   ORDER BY created_at, id`; for each id, the delivery procedure. A database error on this `SELECT`
   sends nothing and the task continues to step 2. Commands created after step 4 of the opening and
   before this `SELECT` are both in the flush and in a queued request; the request then finds them
   already `sent` (`AlreadyDelivered`), so nothing is sent twice.
2. **Loop**, `tokio::select!` over:
   - `socket.recv()` (cancel-safe): any `Some(Ok(_))` sets `last_heard = Instant::now()`, then
     - `Message::Text(t)` → `parse_ack(t.as_bytes())`; `None` → ignore; `Some(ack)` →
       `apply_ack(&pool, &identity, &ack)`: `NotEnrolled` → close (identity); anything else, including
       `Err`, → ignore.
     - `Binary`, `Ping`, `Pong` → ignore (tungstenite answers pings itself).
     - `Close(_)`, `None`, `Some(Err(_))` → end, no close frame of ours.
   - `requests.recv()`: `Some(Deliver { command_id, reply })` → delivery procedure, `reply.send(..)`;
     `None` (entry replaced) → close (normal).
   - `ping.tick()` (`interval_at(now + ping_every, ping_every)`, `MissedTickBehavior::Delay`) →
     send `Message::Ping(Bytes::new())` within `SEND_TIMEOUT`; failure → end.
   - `sleep_until(last_heard + silence_limit)` → close (silence).
   - `closing.changed()` → close (going away).
3. **Close**: send `Message::Close(Some(CloseFrame { code, reason: "" }))` within `SEND_TIMEOUT`,
   ignoring failure, then drop the socket. Codes: `1000` replaced, `1008` identity, `1000` silence,
   `1001` going away. The device only needs to see the connection end; codes are not part of the
   contract.
4. **End**: `requests` is dropped before the close frame is sent, so queued and later `deliver`
   calls return `NotSent` (their commands stay `pending`, FR-WS-011, FR-WS-021); dropping
   `Registration` at the end of the task removes the entry if it is still ours.

`SEND_TIMEOUT` is 1 s: a write that cannot reach the socket buffer in 1 s means a dead peer.

### Delivery procedure (connection task)

```
tx = pool.begin_with("BEGIN IMMEDIATE")
if !still_enrolled(tx, identity)               → rollback; close (identity); NotSent
row = UPDATE commands SET status = 'sent'
      WHERE id = ? AND device_id = ? AND status = 'pending'
      RETURNING type, created_at
if no row:
    status = SELECT status FROM commands WHERE id = ? AND device_id = ?
    rollback; AlreadyDelivered(status)          (no row at all → NotSent)
message = serde_json::to_string(&Command { id, kind, status: Sent, created_at })
if timeout(SEND_TIMEOUT, socket.send(Text(message))) fails → rollback; close/end; NotSent
commit                                           → Sent
any sqlx error before the send → rollback; NotSent; the connection stays open
```

- The `UPDATE … AND status = 'pending'` under the write lock is what makes delivery at most once
  across the connection and `GET /commands/{device}` (#16 also uses `BEGIN IMMEDIATE`), and scopes
  every command to its device (FR-WS-009, FR-WS-010).
- The update runs before the send, so a database fault on the write (TC-031's trigger) sends nothing.
- The commit runs after the send succeeded, so a failed send never leaves a command `sent`
  (FR-WS-011, FR-WS-025).
- Residual risk: a commit that fails after a successful send (disk full, I/O error) leaves a command
  the device received in `pending`; it may be sent again. A second `REQUEST_LOCATION` only costs one
  more fix. Recorded for review.
- The write lock is held at most `SEND_TIMEOUT` longer than the queries; other writers wait within
  #12's 5 s busy timeout.

### Refresh with the device connected (panel)

1. #16's refresh transaction: `201` new or `200` existing pending command, committed.
2. `connections.deliver(&device, command.id)`:
   - `Sent` → `status: "sent"`;
   - `AlreadyDelivered(s)` → `status: s` (a concurrent refresh or an HTTP query delivered it first;
     TC-013's five refreshes all answer `sent`);
   - `NotSent` → `status: "pending"`.
3. Response with #16's status code and the command.

The wait in step 2 is bounded by the task's own bounds (busy timeout plus `SEND_TIMEOUT`), so the
handler needs no timer of its own. FR-WS-008's 1 s holds while the database is not contended.

### Ack over the connection

`apply_ack` runs #16's ack transaction with the **opening** identity (`Identity { device,
fingerprint }` from step 1 of the opening). `Applied`, `Unchanged`, `NotFound`, `Conflict` and
database errors leave the connection open and send nothing (FR-WS-015, FR-WS-016). An ack for a
command delivered over HTTP works the same, and an ack over HTTP for a command delivered over the
connection is #16's route, unchanged (FR-WS-018).

## Errors

| Case | Result |
| --- | --- |
| Path not decodable, header missing/repeated/not visible ASCII, unknown or foreign fingerprint, unknown or revoked device | `401`, `unauthorized\n` (identical to telemetry) |
| Identity correct, not a valid WebSocket upgrade | `400`, `not a websocket upgrade\n` |
| Database error in the identity check | `503`, `database unavailable\n` |
| Server shutting down (after `close_all`) | `503`, `shutting down\n` |
| Accepted | `101 Switching Protocols` |
| `/ws/{device}` on the panel | `404` (axum default, no route) |
| Other method on `/ws/{device}` | `405` (axum default) |
| Fingerprint changed or revoked while open (at a send or an ack) | close `1008`; command stays `pending`; ack not applied |
| Database error while sending | command stays `pending`; connection stays open |
| Send fails or times out | command stays `pending`; connection ends |
| Message above 64 KiB | tungstenite protocol error; the connection ends |

Text bodies are `text/plain; charset=utf-8`.

## Concurrency and compatibility

- One registry per server, shared by `Arc`; its `std::sync::Mutex` guards only map operations.
- Each connection task serialises its own work: flush, deliveries and acks of one device run one at
  a time, in arrival order. Different devices' tasks run in parallel; SQLite serialises their writes.
- Replacement (FR-WS-022): the new entry is inserted before the old task ends, and the old task's
  `Registration` removes the entry only when `conn_id` matches, so the old cleanup never removes the
  new connection (TC-025).
- Concurrent HTTP query and opening flush (TC-012): both are `BEGIN IMMEDIATE` transactions with a
  `status = 'pending'` guard, so each command goes to exactly one of them.
- Last contact (#12, #15): opening, messages and acks over the connection never write
  `devices.last_contact`.
- Library API: additions only (`command_connection`, `Connections`, `KeepAlive`, `PanelState`,
  `Routers`, `routers`). `DeviceState` gains a field (crate-internal construction only). The
  signatures of `device_router`, `panel_router`, `Server::bind` and `Server::run` are unchanged.
- The panel listener never reads the fingerprint header; the device listener is the only one with
  `/ws/{device}`.
- Upgrades are HTTP/1.1 only (the edge forwards WebSocket over HTTP/1.1); an HTTP/2 extended CONNECT
  is not tested.
- Deviation for review: FR-WS-017 says any other device message is ignored and the connection stays
  open. A message above 64 KiB instead ends the connection, because tungstenite enforces the size
  limit as a protocol error. The limit protects the server's memory and matches the HTTP ack's body
  limit; the device then reconnects.

## Files to change

| File | Change |
| --- | --- |
| `server/src/command_connection.rs` | New: `KeepAlive`, `Connections`, `open`, the connection task, delivery. |
| `server/src/commands.rs` | Extract `parse_ack` and `apply_ack`; `refresh` uses `PanelState` and delivers. |
| `server/src/identity.rs` | `DeviceState.connections`. |
| `server/src/lib.rs` | Module, `PanelState`, `Routers`, `routers`, `/ws/{device}` route, shutdown of connections in `Server::run`. |
| `server/README.md` | Command connection section (below); update "Current state". |
| `server/tests/common/ws.rs` | New test helper module (declared `pub mod ws;` in `common/mod.rs`). |
| `server/tests/common/mod.rs` | `pub mod ws;`, and the helpers listed below. |
| `server/tests/ws_opening.rs`, `ws_delivery.rs`, `ws_identity_recheck.rs`, `ws_ack.rs`, `ws_keepalive.rs`, `ws_shutdown.rs`, `ws_readme.rs` | New test files. |

The refresh-button technical spec lists the panel-side files (`locations.rs`, `lib.rs` route,
`server/static/`).

## README

New section "Command connection" in `server/README.md` (FR-WS-026, TC-032):

- `GET /ws/{device}` on the device API only; on the panel it is `404`.
- Identity: the `X-Client-Cert-Sha256` header (the configured `ATALAYA_FINGERPRINT_HEADER`), checked
  before the upgrade and again before every command sent and every ack applied.
- Rejections: `401` (missing header, unknown or foreign fingerprint, unknown or revoked device; same
  as telemetry), `400` (identity correct but not a WebSocket upgrade), `404` (panel listener), `503`
  (database unavailable, or the server is stopping).
- Server→device example: `{ "id": 7, "type": "REQUEST_LOCATION", "status": "sent", "created_at":
  1700000000000 }`; on opening, every pending command in order of `created_at`, then `id`, ascending;
  then each new command at once.
- Device→server ack example: `{ "id": 7, "status": "ok" }`, same rules as `POST
  /commands/{device}/ack`, with no response; binary and other messages are ignored; messages above
  64 KiB close the connection.
- Ping every 30 seconds; close after 60 seconds without receiving anything.
- A new connection replaces the previous one; a closed connection leaves new commands `pending` until
  the next connection or `GET /commands/{device}`; a command is never sent twice.
- `POST /locations/{device}/refresh` answers `"status": "sent"` when the command went over the
  connection, `"pending"` otherwise.

Example ids and fingerprints are obviously fake (`device-ejemplo`, `aaaa…`).

## Test files

### Helpers

`server/tests/common/ws.rs`, a minimal RFC 6455 client over `tokio::net::TcpStream` (no crate):

- `WsClient::connect(addr, device, fingerprint: Option<&str>) -> Result<WsClient, (String, Vec<u8>)>`:
  sends `GET /ws/{device} HTTP/1.1` with `Host`, `Connection: Upgrade`, `Upgrade: websocket`,
  `Sec-WebSocket-Version: 13`, a fixed `Sec-WebSocket-Key` (`dGhlIHNhbXBsZSBub25jZQ==`) and the
  fingerprint header; reads the response head up to `\r\n\r\n`, keeping any following bytes as the
  start of the frame stream. Non-`101` → `Err((status line, body))`. `Sec-WebSocket-Accept` is not
  verified (no SHA-1 without a crate; the server is axum's).
- `raw_request(addr, method, path, headers) -> (String /* status line */, Option<String> /*
  content-type */, Vec<u8> /* body */)` for TC-002–TC-005, TC-026, TC-029 (#16's `response_over_tcp`
  may serve if it returns the content type).
- Frames: reads unmasked server frames (7-, 16- and 64-bit lengths); writes masked client frames with
  a fixed mask key. Opcodes text, binary, close, ping, pong.
- `next_message(timeout) -> Event` where `Event` is `Text(String)`, `Binary(Vec<u8>)`, `Ping`,
  `Closed` (close frame or EOF), `Timeout`. With `auto_pong` (default `true`) a ping is answered with a
  pong before being returned; `set_auto_pong(false)` for TC-023.
- `expect_nothing(Duration::from_secs(1))`: fails on any text or binary message; pings are skipped.
- `recv_command(timeout) -> serde_json::Value`, `send_text`, `send_binary`, `close()`, `wait_closed(timeout)`.
- `serve(router: Router) -> SocketAddr`: `axum::serve` on `127.0.0.1:0` in a spawned task.

`server/tests/common/mod.rs` gains:

- `Setup::new(keep_alive) -> Setup { db: Db, routers: Routers, device_addr: SocketAddr }`: a
  migrated `Db`, `routers(db.pool.clone(), default_header(), keep_alive)`, the device router served
  with `serve`. Panel and HTTP device requests go through `send`/`send_full` on
  `routers.panel`/`routers.device` (`oneshot` on the shared registry); only the WebSocket needs TCP.
- `refresh(&Setup, device) -> (StatusCode, Value)`.
- `install_send_fault(path)` / `remove_send_fault(path)` for TC-031: on a separate connection to the
  test database file, `CREATE TRIGGER fail_send BEFORE UPDATE OF status ON commands WHEN NEW.status =
  'sent' BEGIN SELECT RAISE(ABORT, 'injected fault'); END;` and `DROP TRIGGER fail_send;`. The
  trigger lives in the test database only.

### Mapping

| File | Test cases |
| --- | --- |
| `server/tests/ws_opening.rs` | TC-001, TC-002, TC-003, TC-004, TC-005, TC-026, TC-029, TC-030 |
| `server/tests/ws_delivery.rs` | TC-006, TC-007, TC-008, TC-009, TC-010, TC-011, TC-012, TC-013, TC-024, TC-025, TC-031 |
| `server/tests/ws_identity_recheck.rs` | TC-014, TC-015, TC-016 |
| `server/tests/ws_ack.rs` | TC-017, TC-018, TC-019, TC-020, TC-021 |
| `server/tests/ws_keepalive.rs` | TC-022, TC-023 |
| `server/tests/ws_shutdown.rs` | TC-027 (`Server::bind`/`run` in process, `RunningServer`-like with a shutdown future), TC-028 (the binary through #12's `ServerProcess`; `SIGTERM` with `terminate()`, `SIGINT` with the same `kill` helper and `-INT`) |
| `server/tests/ws_readme.rs` | TC-032 (reads `server/README.md` with `include_str!("../README.md")` and checks each listed item) |

Notes for the tests stage:

- TC-002: the reference response is `send_full(&routers.device, fix_request(device, fingerprint,
  VALID))` with the same path and header; compare status, `content-type` and body.
- TC-004 (b)/(c) and TC-003: build the raw request with exactly the listed headers; axum rejects them
  before the socket is touched.
- TC-006, TC-009, TC-018, TC-021: commands are seeded with #16's `seed_command`; "seeded after the
  connection opened" means after `WsClient::connect` returned and `expect_nothing` passed.
- TC-012, TC-013: `#[tokio::test(flavor = "multi_thread", worker_threads = 4)]`; TC-012 starts
  `WsClient::connect` and `send(&routers.device, commands_request(..))` with `tokio::join!`, then
  collects ids from both for 1 s.
- TC-014–TC-016: the CLI runs against `db.path` while the server holds the pool (WAL and the 5 s busy
  timeout make that safe, as in #12's tests).
- TC-023's corner case uses a second `Setup`, or a second device on the same one.
- TC-030: `db.pool.close().await` before building `routers`, then serve and connect.

### Keep-alive timing: deviation from the test cases

TC-022 and TC-023 ask for tokio's paused clock (`start_paused`). That needs tokio's `test-util`
feature, which `server/Cargo.toml` does not enable, and `Cargo.toml` belongs to a human. To keep the
tests independent of that change, the keep-alive timing is a parameter (`KeepAlive`) and the tests run
in real time with every duration divided by 20:

- `KeepAlive { ping_every: 1.5 s, silence_limit: 3 s }`.
- TC-022: 6 s of real time (120 s / 20); a ping in every 1.5 s window, at least 4 pings, still open
  at the end.
- TC-023: still open at 2.25 s (45 s / 20); closed by 4 s (61 s / 20 plus 1 s of scheduling slack);
  the corner-case client sends `hola` every 1 s (20 s / 20) and is still open at 6 s.
- One extra assertion in `ws_keepalive.rs`: `KeepAlive::default()` is exactly 30 s and 60 s, so the
  production values are the ones the scaled tests exercise.

Manual follow-up 3 lets the owner switch to the paused clock with the real values.

## Refactoring

- **Reason**: FR-WS-014/015 require the ack over the connection to follow exactly the HTTP ack's
  rules; sharing #16's parse and apply code is the way to keep them identical.
- **Scope**: move the body of #16's `ack` handler after the identity check into `parse_ack` and
  `apply_ack` in `commands.rs`; `refresh` changes its state type to `PanelState`. No SQL, response or
  check order changes.
- **Risk**: low; #16's ack and refresh tests must pass unchanged.

## Manual follow-ups

1. **Merge the prerequisites** (owner): merge #12 (PR #36), #16 and #14 into `main`, then `main` into
   `ai-dev/issue-17`, before the tests stage. Without them nothing above compiles. If #15 (device
   status next to the map) merges first, its changes to the map page are kept.
2. **Human review** (owner): new authenticated device channel (AGENTS.md rule 6). Review checks
   TS-WS-001 (identity before upgrade), TS-WS-006 (re-check before every send) and TS-WS-009.
3. **Optional, `server/Cargo.toml`** (owner): adding `"test-util"` to the tokio dev-dependency
   features would let TC-022/TC-023 use `start_paused` with the 30 s / 60 s values instead of the
   scaled real-time run. Not needed for this change.
4. **Edge (Cloudflare, outside the repository)**: the device hostname must forward WebSocket upgrades
   on `/ws/*` with the fingerprint header, and its idle timeout must exceed the 30 s ping interval
   (Cloudflare's default of 100 s does).

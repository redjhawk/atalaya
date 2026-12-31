//! The command connection: `GET /ws/{device}` on the device API, a WebSocket
//! over which the server pushes commands and the device sends acks.
//!
//! The identity is checked before the upgrade, exactly as on every other
//! device route (ADR 0003), and again before every command sent and every ack
//! applied. Each open connection is a task that alone writes to its socket;
//! the registry (`Connections`) lets the panel's refresh ask that task to
//! send a command.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::rejection::PathRejection;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use sqlx::SqlitePool;
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio::time::{Instant, MissedTickBehavior, interval_at, sleep_until, timeout};

use crate::anti_theft_alarm;
use crate::commands::{self, AckOutcome, Command, CommandStatus};
use crate::identity::{self, DeviceState, Identity, still_enrolled};
use crate::retention::Clock;

/// Largest message or frame accepted from the device, as the HTTP ack body.
const MESSAGE_LIMIT: usize = 64 * 1024;

/// A write that cannot reach the socket within this time means a dead peer.
const SEND_TIMEOUT: Duration = Duration::from_secs(1);

/// How long `close_all` waits for the connections to end.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Requests to one connection that may wait for its task.
const REQUEST_QUEUE: usize = 32;

const NORMAL: u16 = 1000;
const GOING_AWAY: u16 = 1001;
const POLICY: u16 = 1008;

/// Keep-alive timing of a command connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepAlive {
    /// Interval between the server's pings.
    pub ping_every: Duration,
    /// Time without receiving anything after which the server closes.
    pub silence_limit: Duration,
}

impl Default for KeepAlive {
    fn default() -> Self {
        Self {
            ping_every: Duration::from_secs(30),
            silence_limit: Duration::from_secs(60),
        }
    }
}

/// The open command connections of one server, at most one per device.
#[derive(Clone)]
pub struct Connections {
    inner: Arc<Inner>,
}

struct Inner {
    keep_alive: KeepAlive,
    /// Never held across an `.await`.
    entries: Mutex<HashMap<String, Entry>>,
    next_id: AtomicU64,
    /// `true` once `close_all` has started; changed under `entries`.
    closing: watch::Sender<bool>,
    /// Notified whenever a connection ends.
    ended: Notify,
}

struct Entry {
    conn_id: u64,
    requests: mpsc::Sender<Deliver>,
}

/// A request to a connection task to send one command.
struct Deliver {
    command_id: i64,
    reply: oneshot::Sender<Delivery>,
}

/// What became of a request to send a command over the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    /// Sent over the connection and now `sent`.
    Sent,
    /// Not `pending` any more: another delivery took it first.
    AlreadyDelivered(CommandStatus),
    /// Not sent; the command stays `pending`.
    NotSent,
}

impl Connections {
    pub fn new(keep_alive: KeepAlive) -> Self {
        let (closing, _) = watch::channel(false);
        Self {
            inner: Arc::new(Inner {
                keep_alive,
                entries: Mutex::new(HashMap::new()),
                next_id: AtomicU64::new(0),
                closing,
                ended: Notify::new(),
            }),
        }
    }

    /// Closes every open connection, refuses new ones, and waits until all
    /// have ended or 1 s has passed.
    pub async fn close_all(&self) {
        {
            let _entries = self.entries();
            self.inner.closing.send_replace(true);
        }
        let _ = timeout(CLOSE_WAIT, async {
            loop {
                let ended = self.inner.ended.notified();
                tokio::pin!(ended);
                ended.as_mut().enable();
                if self.entries().is_empty() {
                    return;
                }
                ended.await;
            }
        })
        .await;
    }

    /// Asks the open connection of `device`, if any, to send the command
    /// and waits for the outcome.
    pub(crate) async fn deliver(&self, device: &str, command_id: i64) -> Delivery {
        let requests = self
            .entries()
            .get(device)
            .map(|entry| entry.requests.clone());
        let Some(requests) = requests else {
            return Delivery::NotSent;
        };
        let (reply, outcome) = oneshot::channel();
        let request = Deliver { command_id, reply };
        if requests.send(request).await.is_err() {
            return Delivery::NotSent;
        }
        outcome.await.unwrap_or(Delivery::NotSent)
    }

    /// Closes `device`'s open connection, if any: dropping its entry drops
    /// the request sender, so the connection ends normally.
    pub(crate) fn close_device(&self, device: &str) {
        let removed = self.entries().remove(device);
        drop(removed);
    }

    /// Makes `device`'s new connection the one that receives its commands,
    /// replacing (and so closing) the previous one; `None` once closing.
    fn register(&self, device: &str) -> Option<Session> {
        let mut entries = self.entries();
        if *self.inner.closing.borrow() {
            return None;
        }
        let conn_id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, requests) = mpsc::channel(REQUEST_QUEUE);
        entries.insert(
            device.to_owned(),
            Entry {
                conn_id,
                requests: sender,
            },
        );
        Some(Session {
            requests,
            closing: self.inner.closing.subscribe(),
            keep_alive: self.inner.keep_alive,
            _registration: Registration {
                connections: self.clone(),
                device: device.to_owned(),
                conn_id,
            },
        })
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.inner
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Removes the entry of a connection when it ends, unless a newer
/// connection of the same device has replaced it.
struct Registration {
    connections: Connections,
    device: String,
    conn_id: u64,
}

impl Drop for Registration {
    fn drop(&mut self) {
        {
            let mut entries = self.connections.entries();
            if entries
                .get(&self.device)
                .is_some_and(|entry| entry.conn_id == self.conn_id)
            {
                entries.remove(&self.device);
            }
        }
        self.connections.inner.ended.notify_waiters();
    }
}

/// Everything a connection task owns besides its socket. Dropped with the
/// task, also when the upgrade fails and the task never starts.
struct Session {
    requests: mpsc::Receiver<Deliver>,
    closing: watch::Receiver<bool>,
    keep_alive: KeepAlive,
    _registration: Registration,
}

/// `GET /ws/{device}`: identity first, then the upgrade.
pub async fn open(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let Ok(upgrade) = upgrade else {
        return (StatusCode::BAD_REQUEST, "not a websocket upgrade\n").into_response();
    };
    let Some(session) = state.connections.register(&identity.device) else {
        return (StatusCode::SERVICE_UNAVAILABLE, "shutting down\n").into_response();
    };
    let pool = state.pool.clone();
    let clock = state.clock.clone();
    upgrade
        .max_message_size(MESSAGE_LIMIT)
        .max_frame_size(MESSAGE_LIMIT)
        .on_upgrade(move |socket| run(socket, identity, pool, clock, session))
}

/// How a connection ends.
enum End {
    /// Send a close frame with this code.
    Close(u16),
    /// The socket is gone or broken: just drop it.
    Drop,
}

/// The connection task: sends the pending commands, then serves requests,
/// acks and the keep-alive until the connection ends.
async fn run(
    mut socket: WebSocket,
    identity: Identity,
    pool: SqlitePool,
    clock: Clock,
    session: Session,
) {
    let Session {
        mut requests,
        mut closing,
        keep_alive,
        _registration,
    } = session;
    let end = match flush_pending(&mut socket, &pool, &clock, &identity).await {
        Ok(()) => {
            serve(
                &mut socket,
                &pool,
                &clock,
                &identity,
                &mut requests,
                &mut closing,
                keep_alive,
            )
            .await
        }
        Err(end) => end,
    };
    // Requests still queued get `NotSent`: their commands stay pending.
    drop(requests);
    if let End::Close(code) = end {
        let frame = CloseFrame {
            code,
            reason: Utf8Bytes::from_static(""),
        };
        let _ = timeout(SEND_TIMEOUT, socket.send(Message::Close(Some(frame)))).await;
    }
}

/// Sends every pending command of the device, ordered by `created_at`, then
/// `id`. A database error on the list sends nothing.
async fn flush_pending(
    socket: &mut WebSocket,
    pool: &SqlitePool,
    clock: &Clock,
    identity: &Identity,
) -> Result<(), End> {
    // An expired order must not be listed: its row is gone after this.
    let _ = anti_theft_alarm::expire_device(pool, &identity.device, clock.now_ms()).await;
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM commands WHERE device_id = ? AND status = 'pending' \
         ORDER BY created_at, id",
    )
    .bind(&identity.device)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    for id in ids {
        send_command(socket, pool, clock, identity, id).await?;
    }
    Ok(())
}

async fn serve(
    socket: &mut WebSocket,
    pool: &SqlitePool,
    clock: &Clock,
    identity: &Identity,
    requests: &mut mpsc::Receiver<Deliver>,
    closing: &mut watch::Receiver<bool>,
    keep_alive: KeepAlive,
) -> End {
    let mut last_heard = Instant::now();
    let mut ping = interval_at(
        Instant::now() + keep_alive.ping_every,
        keep_alive.ping_every,
    );
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            received = socket.recv() => {
                let Some(Ok(message)) = received else {
                    return End::Drop;
                };
                last_heard = Instant::now();
                match message {
                    Message::Text(text) => {
                        let now = clock.now_ms();
                        if !receive_ack(pool, identity, text.as_str().as_bytes(), now).await {
                            return End::Close(POLICY);
                        }
                    }
                    Message::Close(_) => return End::Drop,
                    // tungstenite answers pings itself.
                    Message::Binary(_) | Message::Ping(_) | Message::Pong(_) => {}
                }
            }
            request = requests.recv() => {
                // `None`: a newer connection of the device replaced this one.
                let Some(Deliver { command_id, reply }) = request else {
                    return End::Close(NORMAL);
                };
                match send_command(socket, pool, clock, identity, command_id).await {
                    Ok(delivery) => {
                        let _ = reply.send(delivery);
                    }
                    Err(end) => return end,
                }
            }
            _ = ping.tick() => {
                let sent = timeout(SEND_TIMEOUT, socket.send(Message::Ping(Bytes::new()))).await;
                if !matches!(sent, Ok(Ok(()))) {
                    return End::Drop;
                }
            }
            () = sleep_until(last_heard + keep_alive.silence_limit) => return End::Close(NORMAL),
            _ = closing.changed() => return End::Close(GOING_AWAY),
        }
    }
}

/// Applies a text message as an ack with the HTTP ack's rules; anything that
/// is not a valid ack, and every outcome, is ignored. `false` when the
/// fingerprint is no longer the enrolled one.
async fn receive_ack(pool: &SqlitePool, identity: &Identity, text: &[u8], now: i64) -> bool {
    let Some(ack) = commands::parse_ack(text) else {
        return true;
    };
    !matches!(
        commands::apply_ack(pool, identity, &ack, now).await,
        Ok(AckOutcome::NotEnrolled)
    )
}

/// Sends one command if it is still pending for this device, marking it
/// `sent` only once the message has been written. `Err` when the connection
/// must end; the command then stays `pending`.
async fn send_command(
    socket: &mut WebSocket,
    pool: &SqlitePool,
    clock: &Clock,
    identity: &Identity,
    command_id: i64,
) -> Result<Delivery, End> {
    // A database fault sends nothing and keeps the connection.
    try_send_command(socket, pool, identity, command_id, clock.now_ms())
        .await
        .unwrap_or(Ok(Delivery::NotSent))
}

async fn try_send_command(
    socket: &mut WebSocket,
    pool: &SqlitePool,
    identity: &Identity,
    command_id: i64,
    now: i64,
) -> Result<Result<Delivery, End>, sqlx::Error> {
    anti_theft_alarm::expire_device(pool, &identity.device, now).await?;
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(Err(End::Close(POLICY)));
    }
    let row = sqlx::query(
        "UPDATE commands SET status = 'sent' \
         WHERE id = ? AND device_id = ? AND status = 'pending' \
         RETURNING id, type, reason, alarm_id, status, created_at",
    )
    .bind(command_id)
    .bind(&identity.device)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        let status: Option<String> =
            sqlx::query_scalar("SELECT status FROM commands WHERE id = ? AND device_id = ?")
                .bind(command_id)
                .bind(&identity.device)
                .fetch_optional(&mut *tx)
                .await?;
        let status = status.as_deref().and_then(CommandStatus::parse);
        return Ok(Ok(
            status.map_or(Delivery::NotSent, Delivery::AlreadyDelivered)
        ));
    };
    let command = Command::from_row(&row)?;
    let Ok(message) = serde_json::to_string(&command) else {
        return Ok(Ok(Delivery::NotSent));
    };
    let written = timeout(SEND_TIMEOUT, socket.send(Message::Text(message.into()))).await;
    if !matches!(written, Ok(Ok(()))) {
        // Dropping the transaction rolls the command back to `pending`.
        return Ok(Err(End::Drop));
    }
    tx.commit().await?;
    Ok(Ok(Delivery::Sent))
}

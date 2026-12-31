//! The command queue: the panel asks for a fresh fix with
//! `POST /locations/{device}/refresh`, which leaves a pending
//! `REQUEST_LOCATION` command; the device takes its pending commands with
//! `GET /commands/{device}` and confirms each one with
//! `POST /commands/{device}/ack`. The two device routes check the identity
//! exactly as telemetry does (ADR 0003). When the device has its command
//! connection open, the refresh sends the command over it at once.

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::PanelState;
use crate::anti_theft_alarm;
use crate::command_connection::Delivery;
use crate::identity::{
    self, DeviceState, Identity, database_unavailable, still_enrolled, unauthorized,
};
use crate::lock::{self, Reason};

/// Largest ack body read, in bytes: 64 KiB.
const ACK_LIMIT: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum CommandType {
    RequestLocation,
    Lock,
    Unlock,
    ReloadLockSchedules,
    UpdateCallPolicy,
    AntiTheftChanged,
    ReloadAntiTheft,
    SoundAlarm,
    StopAlarm,
}

impl CommandType {
    const ALL: [Self; 9] = [
        Self::RequestLocation,
        Self::Lock,
        Self::Unlock,
        Self::ReloadLockSchedules,
        Self::UpdateCallPolicy,
        Self::AntiTheftChanged,
        Self::ReloadAntiTheft,
        Self::SoundAlarm,
        Self::StopAlarm,
    ];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::RequestLocation => "REQUEST_LOCATION",
            Self::Lock => "LOCK",
            Self::Unlock => "UNLOCK",
            Self::ReloadLockSchedules => "RELOAD_LOCK_SCHEDULES",
            Self::UpdateCallPolicy => "UPDATE_CALL_POLICY",
            Self::AntiTheftChanged => "ANTI_THEFT_CHANGED",
            Self::ReloadAntiTheft => "RELOAD_ANTI_THEFT",
            Self::SoundAlarm => "SOUND_ALARM",
            Self::StopAlarm => "STOP_ALARM",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }

    pub(crate) fn is_lock(self) -> bool {
        matches!(self, Self::Lock | Self::Unlock)
    }

    pub(crate) fn is_alarm(self) -> bool {
        matches!(self, Self::SoundAlarm | Self::StopAlarm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CommandStatus {
    Pending,
    Sent,
    Ok,
    Error,
}

impl CommandStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Sent => "sent",
            Self::Ok => "ok",
            Self::Error => "error",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [Self::Pending, Self::Sent, Self::Ok, Self::Error]
            .into_iter()
            .find(|status| status.as_str() == text)
    }
}

/// A command as every route returns it, and as the command connection sends
/// it: these fields, in this order; `reason` only on `LOCK`/`UNLOCK`,
/// `alarm_id` only on `SOUND_ALARM`/`STOP_ALARM`.
#[derive(Debug, Serialize)]
pub(crate) struct Command {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: CommandType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alarm_id: Option<i64>,
    pub status: CommandStatus,
    pub created_at: i64,
}

impl Command {
    /// Reads a row with `id`, `type`, `reason`, `alarm_id`, `status` and
    /// `created_at`. A stored value the server does not know, a
    /// `LOCK`/`UNLOCK` without a reason, or an alarm command without its
    /// alarm, is a database fault.
    pub(crate) fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        let kind: String = row.try_get("type")?;
        let status: String = row.try_get("status")?;
        let reason: Option<String> = row.try_get("reason")?;
        let kind = CommandType::parse(&kind).ok_or_else(|| unknown("type", &kind))?;
        let reason = if kind.is_lock() {
            let text = reason.unwrap_or_default();
            Some(Reason::parse(&text).ok_or_else(|| unknown("reason", &text))?)
        } else {
            None
        };
        let alarm_id: Option<i64> = row.try_get("alarm_id")?;
        let alarm_id = if kind.is_alarm() {
            Some(alarm_id.ok_or_else(|| unknown("alarm_id", ""))?)
        } else {
            None
        };
        Ok(Self {
            id: row.try_get("id")?,
            kind,
            reason,
            alarm_id,
            status: CommandStatus::parse(&status).ok_or_else(|| unknown("status", &status))?,
            created_at: row.try_get("created_at")?,
        })
    }
}

fn unknown(column: &str, value: &str) -> sqlx::Error {
    sqlx::Error::Decode(format!("unknown command {column} {value:?}").into())
}

#[derive(Serialize)]
struct CommandList {
    commands: Vec<Command>,
}

/// The ack body. Other fields are ignored.
#[derive(Deserialize)]
pub(crate) struct Ack {
    id: i64,
    status: AckStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum AckStatus {
    Ok,
    Error,
}

impl From<AckStatus> for CommandStatus {
    fn from(status: AckStatus) -> Self {
        match status {
            AckStatus::Ok => Self::Ok,
            AckStatus::Error => Self::Error,
        }
    }
}

// ---------------------------------------------------------------------------
// POST /locations/{device}/refresh (panel)
// ---------------------------------------------------------------------------

enum Refresh {
    Created(Command),
    AlreadyPending(Command),
    NoDevice,
}

/// Leaves one pending `REQUEST_LOCATION` command for the device and, when
/// the device has its command connection open, sends it over it before
/// answering. The body and the headers are never read.
pub async fn refresh(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let created_at = state.clock.now_ms();
    // A segment that does not decode names a device that cannot exist.
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let (code, mut command) = match request_location(&state.pool, &device, created_at).await {
        Ok(Refresh::Created(command)) => (StatusCode::CREATED, command),
        Ok(Refresh::AlreadyPending(command)) => (StatusCode::OK, command),
        Ok(Refresh::NoDevice) => return device_not_found(),
        Err(_) => return database_unavailable(),
    };
    command.status = match state.connections.deliver(&device, command.id).await {
        Delivery::Sent => CommandStatus::Sent,
        Delivery::AlreadyDelivered(status) => status,
        Delivery::NotSent => CommandStatus::Pending,
    };
    (code, Json(command)).into_response()
}

/// The write lock taken before the first read serialises concurrent
/// refreshes, so a second one sees the first one's pending command.
async fn request_location(
    pool: &SqlitePool,
    device: &str,
    created_at: i64,
) -> Result<Refresh, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Ok(Refresh::NoDevice);
    }
    let pending = sqlx::query(
        "SELECT id, type, reason, alarm_id, status, created_at FROM commands \
         WHERE device_id = ? AND type = 'REQUEST_LOCATION' AND status = 'pending' \
         ORDER BY created_at, id LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(row) = pending {
        let command = Command::from_row(&row)?;
        tx.commit().await?;
        return Ok(Refresh::AlreadyPending(command));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO commands (device_id, type, status, created_at) \
         VALUES (?, 'REQUEST_LOCATION', 'pending', ?) RETURNING id",
    )
    .bind(device)
    .bind(created_at)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Refresh::Created(Command {
        id,
        kind: CommandType::RequestLocation,
        reason: None,
        alarm_id: None,
        status: CommandStatus::Pending,
        created_at,
    }))
}

pub(crate) fn device_not_found() -> Response {
    (StatusCode::NOT_FOUND, "device not found\n").into_response()
}

// ---------------------------------------------------------------------------
// GET /commands/{device} (device)
// ---------------------------------------------------------------------------

/// Delivers every pending command of the device, once, as `sent`.
pub async fn query(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    match deliver(&state.pool, &identity, state.clock.now_ms()).await {
        Ok(Some(commands)) => Json(CommandList { commands }).into_response(),
        Ok(None) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

/// Marks the pending commands `sent` and returns them, ordered by
/// `(created_at, id)`; `None` when the fingerprint no longer matches. The
/// commands are returned only once the change is committed, so none is left
/// `sent` without being delivered.
async fn deliver(
    pool: &SqlitePool,
    identity: &Identity,
    now: i64,
) -> Result<Option<Vec<Command>>, sqlx::Error> {
    anti_theft_alarm::expire_device(pool, &identity.device, now).await?;
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(None);
    }
    let rows = sqlx::query(
        "UPDATE commands SET status = 'sent' WHERE device_id = ? AND status = 'pending' \
         RETURNING id, type, reason, alarm_id, status, created_at",
    )
    .bind(&identity.device)
    .fetch_all(&mut *tx)
    .await?;
    let mut commands = rows
        .iter()
        .map(Command::from_row)
        .collect::<Result<Vec<_>, _>>()?;
    commands.sort_by_key(|command| (command.created_at, command.id));
    tx.commit().await?;
    Ok(Some(commands))
}

// ---------------------------------------------------------------------------
// POST /commands/{device}/ack (device)
// ---------------------------------------------------------------------------

/// What an ack did, for the HTTP ack and the command connection alike.
pub(crate) enum AckOutcome {
    /// The fingerprint is no longer the enrolled one: nothing was applied.
    NotEnrolled,
    /// No command of the device has that id.
    NotFound,
    /// The command moved from `sent` to the acked status.
    Applied(Command),
    /// The command already had the acked status.
    Unchanged(Command),
    /// The command is `pending` or already has the other final status.
    Conflict,
}

/// Moves a sent command of the device to `ok` or `error`. Identity is
/// checked before the body is read.
pub async fn ack(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let bytes = axum::body::to_bytes(body, ACK_LIMIT).await.ok();
    let Some(ack) = bytes.as_deref().and_then(parse_ack) else {
        return (StatusCode::BAD_REQUEST, "invalid ack\n").into_response();
    };
    match apply_ack(&state.pool, &identity, &ack, state.clock.now_ms()).await {
        Ok(AckOutcome::Applied(command) | AckOutcome::Unchanged(command)) => {
            Json(command).into_response()
        }
        Ok(AckOutcome::NotFound) => (StatusCode::NOT_FOUND, "command not found\n").into_response(),
        Ok(AckOutcome::Conflict) => (StatusCode::CONFLICT, "status conflict\n").into_response(),
        Ok(AckOutcome::NotEnrolled) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

/// An ack body: JSON with an integer `id` >= 1 and a `status` of `ok` or
/// `error`; other fields are ignored.
pub(crate) fn parse_ack(bytes: &[u8]) -> Option<Ack> {
    let ack: Ack = serde_json::from_slice(bytes).ok()?;
    (ack.id >= 1).then_some(ack)
}

/// Only a `sent` command takes an ack; repeating the status it already has
/// succeeds without a write. Unknown ids and other devices' ids are looked
/// up the same way, so they get the same answer. An `ok` of a `LOCK` or
/// `UNLOCK` updates the lock state in the same transaction, at `now`.
pub(crate) async fn apply_ack(
    pool: &SqlitePool,
    identity: &Identity,
    ack: &Ack,
    now: i64,
) -> Result<AckOutcome, sqlx::Error> {
    anti_theft_alarm::expire_device(pool, &identity.device, now).await?;
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(AckOutcome::NotEnrolled);
    }
    let row = sqlx::query(
        "SELECT id, type, reason, alarm_id, status, created_at FROM commands \
         WHERE id = ? AND device_id = ?",
    )
    .bind(ack.id)
    .bind(&identity.device)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        return Ok(AckOutcome::NotFound);
    };
    let mut command = Command::from_row(&row)?;
    let target = CommandStatus::from(ack.status);
    if command.status == target {
        return Ok(AckOutcome::Unchanged(command));
    }
    if command.status != CommandStatus::Sent {
        return Ok(AckOutcome::Conflict);
    }
    sqlx::query("UPDATE commands SET status = ?, acked_at = ? WHERE id = ?")
        .bind(target.as_str())
        .bind(now)
        .bind(command.id)
        .execute(&mut *tx)
        .await?;
    if target == CommandStatus::Ok && command.kind.is_lock() {
        lock::apply_lock_ack(&mut tx, &identity.device, &command, now).await?;
    }
    if command.alarm_id.is_some() {
        anti_theft_alarm::apply_ack(&mut tx, &command, target, now).await?;
    }
    tx.commit().await?;
    command.status = target;
    Ok(AckOutcome::Applied(command))
}

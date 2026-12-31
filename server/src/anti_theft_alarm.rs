//! Anti-theft alarm (#199): the panel makes the device ring and stops it
//! while the anti-theft mode is vigente; the device confirms with the acks of
//! `SOUND_ALARM` and `STOP_ALARM` and reports stops and PIN failures on the
//! device API.
//!
//! The server never assumes the alarm rings or stopped without the device
//! saying so, except when the sound order was never delivered: then the
//! order is annulled (its row deleted) and the alarm is stopped at once.
//! Every write runs under one `BEGIN IMMEDIATE`, so an alarm and its
//! commands change together.

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::PanelState;
use crate::anti_theft::{device_exists, vigente};
use crate::commands::{Command, CommandStatus, CommandType, device_not_found};
use crate::identity::{self, DeviceState, database_unavailable, still_enrolled, unauthorized};

/// The order expiry and the siren duration: 15 minutes in ms.
pub(crate) const ALARM_MS: i64 = 900_000;

/// Largest report body read, in bytes: 64 KiB.
const REPORT_LIMIT: usize = 64 * 1024;

const NOT_ACTIVE: &str = "el modo antirrobo no está activo\n";
const NOTHING_TO_STOP: &str = "no hay alarma que parar\n";

const PENDING: &str = "pending";
const RINGING: &str = "ringing";
const STOPPED: &str = "stopped";
const ERROR: &str = "error";

const PANEL: &str = "panel";
const SERVER: &str = "server";
const MODE_ENDED: &str = "mode_ended";

/// The latest stop order of an alarm.
#[derive(Debug, Clone, Serialize)]
struct StopRequest {
    by: String,
    at: i64,
    status: String,
}

#[derive(Debug, Clone, Serialize)]
struct PinFailure {
    at: i64,
}

/// An alarm as every route shows it: these fields, in this order.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Alarm {
    id: i64,
    activation_id: i64,
    status: String,
    requested_by: String,
    requested_at: i64,
    started_at: Option<i64>,
    ends_at: Option<i64>,
    ended_at: Option<i64>,
    stop_reason: Option<String>,
    stop_request: Option<StopRequest>,
    pin_failures: Vec<PinFailure>,
}

impl Alarm {
    fn is_active(&self) -> bool {
        self.status == PENDING || self.status == RINGING
    }
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

/// The alarm `id`. The `stop_request.status` is the one of the alarm's own
/// `STOP_ALARM`; the extra join conditions defeat a reused command id.
async fn load(conn: &mut SqliteConnection, id: i64) -> Result<Alarm, sqlx::Error> {
    let row = sqlx::query(
        "SELECT a.id, a.activation_id, a.status, a.requested_by, \
         a.requested_at, a.started_at, a.ended_at, a.stop_reason, a.stop_by, a.stop_at, \
         COALESCE(c.status, 'pending') AS stop_status \
         FROM anti_theft_alarms a LEFT JOIN commands c \
         ON c.id = a.stop_command_id AND c.alarm_id = a.id AND c.type = 'STOP_ALARM' \
         WHERE a.id = ?",
    )
    .bind(id)
    .fetch_one(&mut *conn)
    .await?;
    let pin_failures = sqlx::query_scalar(
        "SELECT at FROM anti_theft_alarm_pin_failures WHERE alarm_id = ? ORDER BY at",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|at| PinFailure { at })
    .collect();
    from_row(&row, pin_failures)
}

fn from_row(row: &SqliteRow, pin_failures: Vec<PinFailure>) -> Result<Alarm, sqlx::Error> {
    let started_at: Option<i64> = row.try_get("started_at")?;
    let stop_by: Option<String> = row.try_get("stop_by")?;
    let stop_at: Option<i64> = row.try_get("stop_at")?;
    let stop_request = match (stop_by, stop_at) {
        (Some(by), Some(at)) => Some(StopRequest {
            by,
            at,
            status: row.try_get("stop_status")?,
        }),
        _ => None,
    };
    Ok(Alarm {
        id: row.try_get("id")?,
        activation_id: row.try_get("activation_id")?,
        status: row.try_get("status")?,
        requested_by: row.try_get("requested_by")?,
        requested_at: row.try_get("requested_at")?,
        started_at,
        ends_at: started_at.map(|at| at + ALARM_MS),
        ended_at: row.try_get("ended_at")?,
        stop_reason: row.try_get("stop_reason")?,
        stop_request,
        pin_failures,
    })
}

/// The device's current alarm: its latest by `requested_at`, then `id`.
async fn current(conn: &mut SqliteConnection, device: &str) -> Result<Option<Alarm>, sqlx::Error> {
    let id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM anti_theft_alarms WHERE device_id = ? \
         ORDER BY requested_at DESC, id DESC LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *conn)
    .await?;
    match id {
        Some(id) => load(conn, id).await.map(Some),
        None => Ok(None),
    }
}

/// Whether the alarm's `SOUND_ALARM` is still undelivered.
async fn sound_pending(conn: &mut SqliteConnection, alarm: i64) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM commands WHERE alarm_id = ? AND type = 'SOUND_ALARM' \
         AND status = 'pending' LIMIT 1",
    )
    .bind(alarm)
    .fetch_optional(conn)
    .await?;
    Ok(found.is_some())
}

/// Whether the alarm's latest `STOP_ALARM` is still `pending` or `sent`.
async fn stop_in_flight(conn: &mut SqliteConnection, alarm: i64) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM anti_theft_alarms a JOIN commands c \
         ON c.id = a.stop_command_id AND c.alarm_id = a.id AND c.type = 'STOP_ALARM' \
         WHERE a.id = ? AND c.status IN ('pending', 'sent')",
    )
    .bind(alarm)
    .fetch_optional(conn)
    .await?;
    Ok(found.is_some())
}

/// Inserts a pending alarm command for `device`.
pub(crate) async fn insert_command(
    conn: &mut SqliteConnection,
    device: &str,
    kind: CommandType,
    alarm_id: i64,
    now: i64,
) -> Result<Command, sqlx::Error> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO commands (device_id, type, alarm_id, status, created_at) \
         VALUES (?, ?, ?, 'pending', ?) RETURNING id",
    )
    .bind(device)
    .bind(kind.as_str())
    .bind(alarm_id)
    .bind(now)
    .fetch_one(conn)
    .await?;
    Ok(Command {
        id,
        kind,
        reason: None,
        alarm_id: Some(alarm_id),
        status: CommandStatus::Pending,
        created_at: now,
    })
}

/// Creates the alarm's `STOP_ALARM` and records it as its stop request.
async fn request_stop(
    conn: &mut SqliteConnection,
    device: &str,
    alarm: i64,
    by: &str,
    at: i64,
    now: i64,
) -> Result<i64, sqlx::Error> {
    let command = insert_command(conn, device, CommandType::StopAlarm, alarm, now).await?;
    sqlx::query(
        "UPDATE anti_theft_alarms SET stop_by = ?, stop_at = ?, stop_command_id = ? WHERE id = ?",
    )
    .bind(by)
    .bind(at)
    .bind(command.id)
    .bind(alarm)
    .execute(conn)
    .await?;
    Ok(command.id)
}

/// Moves an active alarm to `stopped` or `error`; a terminal alarm never
/// changes. When it changed, its pending commands are annulled.
async fn finish(
    conn: &mut SqliteConnection,
    alarm: i64,
    status: &str,
    reason: Option<&str>,
    ended_at: i64,
) -> Result<(), sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE anti_theft_alarms SET status = ?, stop_reason = ?, ended_at = ? \
         WHERE id = ? AND status IN ('pending', 'ringing')",
    )
    .bind(status)
    .bind(reason)
    .bind(ended_at)
    .bind(alarm)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    if changed > 0 {
        sqlx::query("DELETE FROM commands WHERE alarm_id = ? AND status = 'pending'")
            .bind(alarm)
            .execute(conn)
            .await?;
    }
    Ok(())
}

/// The undelivered sound orders due at `now`, of `device` or of every
/// device, as `(alarm id, requested_at)`.
const DUE_ORDERS: &str = "SELECT a.id, a.requested_at FROM anti_theft_alarms a \
     JOIN commands c ON c.alarm_id = a.id AND c.type = 'SOUND_ALARM' AND c.status = 'pending' \
     WHERE a.status = 'pending' AND a.requested_at + 900000 <= ?1 \
     AND (?2 IS NULL OR a.device_id = ?2)";

/// Annuls every undelivered sound order due at `now` and stops its alarm
/// at the order's own expiry.
pub(crate) async fn expire_in(
    conn: &mut SqliteConnection,
    device: Option<&str>,
    now: i64,
) -> Result<(), sqlx::Error> {
    let due: Vec<(i64, i64)> = sqlx::query_as(DUE_ORDERS)
        .bind(now)
        .bind(device)
        .fetch_all(&mut *conn)
        .await?;
    for (alarm, requested_at) in due {
        finish(
            conn,
            alarm,
            STOPPED,
            Some("expired_undelivered"),
            requested_at + ALARM_MS,
        )
        .await?;
    }
    Ok(())
}

/// `expire_in` for one device, with its own write transaction taken only
/// when an order is due.
pub(crate) async fn expire_device(
    pool: &SqlitePool,
    device: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    let due: Option<(i64, i64)> = sqlx::query_as(DUE_ORDERS)
        .bind(now)
        .bind(device)
        .fetch_optional(pool)
        .await?;
    if due.is_none() {
        return Ok(());
    }
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    expire_in(&mut tx, Some(device), now).await?;
    tx.commit().await
}

/// The alarm effect of an applied ack, inside the ack's transaction.
pub(crate) async fn apply_ack(
    conn: &mut SqliteConnection,
    command: &Command,
    target: CommandStatus,
    now: i64,
) -> Result<(), sqlx::Error> {
    let Some(alarm) = command.alarm_id else {
        return Ok(());
    };
    let row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT status, stop_by FROM anti_theft_alarms WHERE id = ?")
            .bind(alarm)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((status, stop_by)) = row else {
        return Ok(());
    };
    match (command.kind, target) {
        (CommandType::SoundAlarm, CommandStatus::Ok) if status == PENDING => {
            sqlx::query(
                "UPDATE anti_theft_alarms SET status = 'ringing', started_at = ? \
                 WHERE id = ? AND status = 'pending'",
            )
            .bind(now)
            .bind(alarm)
            .execute(conn)
            .await?;
        }
        (CommandType::SoundAlarm, CommandStatus::Error) if status == PENDING => {
            finish(conn, alarm, ERROR, None, now).await?;
        }
        (CommandType::StopAlarm, CommandStatus::Ok) => {
            let reason = if stop_by.as_deref() == Some(PANEL) {
                PANEL
            } else {
                MODE_ENDED
            };
            finish(conn, alarm, STOPPED, Some(reason), now).await?;
        }
        _ => {}
    }
    Ok(())
}

/// The alarm effect of closing `activation` at `ended_at`, inside the
/// closing transaction. Returns the id of the `STOP_ALARM` created, if any.
pub(crate) async fn on_close(
    conn: &mut SqliteConnection,
    device: &str,
    activation: i64,
    ended_at: i64,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let Some(alarm) = current(conn, device).await? else {
        return Ok(None);
    };
    if alarm.activation_id != activation || !alarm.is_active() {
        return Ok(None);
    }
    if alarm.status == PENDING && sound_pending(conn, alarm.id).await? {
        finish(conn, alarm.id, STOPPED, Some(MODE_ENDED), ended_at).await?;
        return Ok(None);
    }
    if stop_in_flight(conn, alarm.id).await? {
        return Ok(None);
    }
    request_stop(conn, device, alarm.id, SERVER, ended_at, now)
        .await
        .map(Some)
}

// ---------------------------------------------------------------------------
// Panel: sound and stop
// ---------------------------------------------------------------------------

enum Outcome {
    NoDevice,
    Conflict(&'static str),
    /// The answer, the alarm and the command to push after the commit.
    Done(StatusCode, Box<Alarm>, Option<i64>),
}

/// `POST /anti-theft/{device}/alarm/sound`. Body and headers are never read.
pub async fn sound(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    answer(&state, &device, sound_in(&state.pool, &device, now).await).await
}

/// `POST /anti-theft/{device}/alarm/stop`. Body and headers are never read.
pub async fn stop(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    answer(&state, &device, stop_in(&state.pool, &device, now).await).await
}

async fn answer(
    state: &PanelState,
    device: &str,
    outcome: Result<Outcome, sqlx::Error>,
) -> Response {
    match outcome {
        Ok(Outcome::Done(code, alarm, command)) => {
            if let Some(id) = command {
                state.connections.deliver(device, id).await;
            }
            (code, Json(alarm)).into_response()
        }
        Ok(Outcome::Conflict(text)) => (StatusCode::CONFLICT, text).into_response(),
        Ok(Outcome::NoDevice) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// Opens the write transaction of a panel action: the device exists, its
/// due orders are expired, and the vigente activation id is returned.
async fn begin_action(
    conn: &mut SqliteConnection,
    device: &str,
    now: i64,
) -> Result<Result<i64, Outcome>, sqlx::Error> {
    if !device_exists(conn, device).await? {
        return Ok(Err(Outcome::NoDevice));
    }
    expire_in(conn, Some(device), now).await?;
    Ok(match vigente(conn, device, now).await? {
        Some((activation, _)) => Ok(activation),
        None => Err(Outcome::Conflict(NOT_ACTIVE)),
    })
}

async fn sound_in(pool: &SqlitePool, device: &str, now: i64) -> Result<Outcome, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let activation = match begin_action(&mut tx, device, now).await? {
        Ok(activation) => activation,
        Err(outcome) => return Ok(outcome),
    };
    if let Some(alarm) = current(&mut tx, device).await?
        && alarm.is_active()
    {
        tx.commit().await?;
        return Ok(Outcome::Done(StatusCode::OK, Box::new(alarm), None));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO anti_theft_alarms \
         (device_id, activation_id, status, requested_by, requested_at) \
         VALUES (?, ?, 'pending', 'panel', ?) RETURNING id",
    )
    .bind(device)
    .bind(activation)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    let command = insert_command(&mut tx, device, CommandType::SoundAlarm, id, now).await?;
    let alarm = Box::new(load(&mut tx, id).await?);
    tx.commit().await?;
    Ok(Outcome::Done(StatusCode::CREATED, alarm, Some(command.id)))
}

async fn stop_in(pool: &SqlitePool, device: &str, now: i64) -> Result<Outcome, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if let Err(outcome) = begin_action(&mut tx, device, now).await? {
        return Ok(outcome);
    }
    let Some(alarm) = current(&mut tx, device).await?.filter(Alarm::is_active) else {
        return Ok(Outcome::Conflict(NOTHING_TO_STOP));
    };
    let mut command = None;
    if alarm.status == PENDING && sound_pending(&mut tx, alarm.id).await? {
        finish(&mut tx, alarm.id, STOPPED, Some(PANEL), now).await?;
    } else if !stop_in_flight(&mut tx, alarm.id).await? {
        command = Some(request_stop(&mut tx, device, alarm.id, PANEL, now, now).await?);
    }
    let alarm = Box::new(load(&mut tx, alarm.id).await?);
    tx.commit().await?;
    Ok(Outcome::Done(StatusCode::OK, alarm, command))
}

// ---------------------------------------------------------------------------
// Panel reads
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct Current {
    alarm: Option<Alarm>,
}

#[derive(Serialize)]
struct List {
    alarms: Vec<Alarm>,
}

/// `GET /anti-theft/{device}/alarm`: the current alarm or `null`.
pub async fn show(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read(&state.pool, &device, now, false).await {
        Ok(Some(mut alarms)) => Json(Current {
            alarm: alarms.pop(),
        })
        .into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// `GET /anti-theft/{device}/alarms`: every alarm, newest first.
pub async fn list(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read(&state.pool, &device, now, true).await {
        Ok(Some(alarms)) => Json(List { alarms }).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// The device's alarms, newest first (only the current one unless `all`);
/// `None` when the device does not exist. Due orders are expired first.
async fn read(
    pool: &SqlitePool,
    device: &str,
    now: i64,
    all: bool,
) -> Result<Option<Vec<Alarm>>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !device_exists(&mut tx, device).await? {
        return Ok(None);
    }
    expire_in(&mut tx, Some(device), now).await?;
    let limit = if all { -1 } else { 1 };
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM anti_theft_alarms WHERE device_id = ? \
         ORDER BY requested_at DESC, id DESC LIMIT ?",
    )
    .bind(device)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    let mut alarms = Vec::with_capacity(ids.len());
    for id in ids {
        alarms.push(load(&mut tx, id).await?);
    }
    tx.commit().await?;
    Ok(Some(alarms))
}

// ---------------------------------------------------------------------------
// Device: POST /anti-theft-alarm/{device}/reports
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Report {
    #[serde(rename = "STOPPED")]
    Stopped { alarm_id: i64, reason: StopReason },
    #[serde(rename = "PIN_FAILED")]
    PinFailed { alarm_id: i64, at: i64 },
}

/// The stop reasons a device may report.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StopReason {
    Timeout,
    Pin,
    ModeEnded,
}

impl StopReason {
    fn as_str(self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Pin => "pin",
            Self::ModeEnded => MODE_ENDED,
        }
    }
}

impl Report {
    fn alarm_id(&self) -> i64 {
        match self {
            Self::Stopped { alarm_id, .. } | Self::PinFailed { alarm_id, .. } => *alarm_id,
        }
    }
}

fn parse_report(bytes: &[u8]) -> Option<Report> {
    let report: Report = serde_json::from_slice(bytes).ok()?;
    let valid = report.alarm_id() >= 1
        && match report {
            Report::PinFailed { at, .. } => at >= 0,
            Report::Stopped { .. } => true,
        };
    valid.then_some(report)
}

#[derive(Serialize)]
struct ReportAnswer {
    alarm_id: i64,
    status: String,
}

enum Reported {
    NotEnrolled,
    NotFound,
    Conflict,
    Done(String),
}

/// A device report; identity is checked before the body is read.
pub async fn device_report(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let bytes = axum::body::to_bytes(body, REPORT_LIMIT).await.ok();
    let Some(report) = bytes.as_deref().and_then(parse_report) else {
        return (StatusCode::BAD_REQUEST, "invalid report\n").into_response();
    };
    let alarm_id = report.alarm_id();
    match apply_report(&state.pool, &identity, report, state.clock.now_ms()).await {
        Ok(Reported::Done(status)) => Json(ReportAnswer { alarm_id, status }).into_response(),
        Ok(Reported::NotFound) => (StatusCode::NOT_FOUND, "alarm not found\n").into_response(),
        Ok(Reported::Conflict) => (StatusCode::CONFLICT, "status conflict\n").into_response(),
        Ok(Reported::NotEnrolled) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

async fn apply_report(
    pool: &SqlitePool,
    identity: &identity::Identity,
    report: Report,
    now: i64,
) -> Result<Reported, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(Reported::NotEnrolled);
    }
    expire_in(&mut tx, Some(&identity.device), now).await?;
    let alarm_id = report.alarm_id();
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM anti_theft_alarms WHERE id = ? AND device_id = ?")
            .bind(alarm_id)
            .bind(&identity.device)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(status) = status else {
        return Ok(Reported::NotFound);
    };
    let undelivered = status == PENDING && sound_pending(&mut tx, alarm_id).await?;
    match report {
        Report::Stopped { reason, .. } => {
            if status == ERROR || undelivered {
                return Ok(Reported::Conflict);
            }
            finish(&mut tx, alarm_id, STOPPED, Some(reason.as_str()), now).await?;
        }
        Report::PinFailed { at, .. } => {
            if undelivered {
                return Ok(Reported::Conflict);
            }
            sqlx::query(
                "INSERT OR IGNORE INTO anti_theft_alarm_pin_failures (alarm_id, at) VALUES (?, ?)",
            )
            .bind(alarm_id)
            .bind(at)
            .execute(&mut *tx)
            .await?;
        }
    }
    let status: String = sqlx::query_scalar("SELECT status FROM anti_theft_alarms WHERE id = ?")
        .bind(alarm_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Reported::Done(status))
}

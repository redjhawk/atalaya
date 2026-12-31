//! Lock schedules, manual lock orders and the lock state (#127).
//!
//! The panel stores each device's schedules and asks for manual orders; the
//! device reads its schedules on the device API. The server keeps, per
//! device, the last desired state and the manual order in force
//! (`lock_control`), and creates a `LOCK`/`UNLOCK` whenever the desired
//! state changes: at a `PUT`, at a manual order, or at a slot change found
//! by the tick. An `ok` ack of a `LOCK`/`UNLOCK` sets the lock state
//! (`lock_state`).

use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::{Row, SqliteConnection, SqlitePool};
use tokio::sync::watch;

use crate::command_connection::Delivery;
use crate::commands::{Command, CommandStatus, CommandType, device_not_found};
use crate::identity::{self, DeviceState, database_unavailable};
use crate::lock_schedule::{self, Day, Hm, Schedule, Zone};
use crate::retention::Clock;
use crate::{Connections, PanelState};

/// Interval of the slot-change tick.
pub const TICK_EVERY: Duration = Duration::from_secs(30);

/// Largest schedule body read, in bytes: 64 KiB.
const SCHEDULES_LIMIT: usize = 64 * 1024;

/// Who asked for a `LOCK`/`UNLOCK`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Reason {
    Schedule,
    Manual,
}

impl Reason {
    fn as_str(self) -> &'static str {
        match self {
            Self::Schedule => "schedule",
            Self::Manual => "manual",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [Self::Schedule, Self::Manual]
            .into_iter()
            .find(|reason| reason.as_str() == text)
    }

    fn origin(self) -> &'static str {
        match self {
            Self::Schedule => "SCHEDULE",
            Self::Manual => "MANUAL",
        }
    }
}

/// A desired or confirmed lock state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
enum Desired {
    Normal,
    Locked,
}

impl Desired {
    fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Locked => "LOCKED",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Normal, Self::Locked]
            .into_iter()
            .find(|state| state.as_str() == text)
    }

    fn covered(covered: bool) -> Self {
        if covered { Self::Locked } else { Self::Normal }
    }

    /// The command that brings a device to this state.
    fn command(self) -> CommandType {
        match self {
            Self::Normal => CommandType::Unlock,
            Self::Locked => CommandType::Lock,
        }
    }

    /// The state a `LOCK`/`UNLOCK` brings the device to.
    fn of(kind: CommandType) -> Self {
        if kind == CommandType::Lock {
            Self::Locked
        } else {
            Self::Normal
        }
    }
}

fn fault(what: &str, value: &str) -> sqlx::Error {
    sqlx::Error::Decode(format!("unknown {what} {value:?}").into())
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

async fn device_exists(conn: &mut SqliteConnection, device: &str) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(conn)
        .await?;
    Ok(found.is_some())
}

async fn load_schedules(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<Vec<Schedule>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT days, start, \"end\", enabled FROM lock_schedules \
         WHERE device_id = ? ORDER BY position",
    )
    .bind(device)
    .fetch_all(conn)
    .await?;
    rows.iter()
        .map(|row| {
            let days: String = row.try_get("days")?;
            let start: String = row.try_get("start")?;
            let end: String = row.try_get("end")?;
            let days = days
                .split(',')
                .map(|day| Day::parse(day).ok_or_else(|| fault("day", day)))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Schedule {
                days,
                start: Hm::parse(&start).ok_or_else(|| fault("hour", &start))?,
                end: Hm::parse(&end).ok_or_else(|| fault("hour", &end))?,
                enabled: row.try_get::<i64, _>("enabled")? != 0,
            })
        })
        .collect()
}

async fn store_schedules(
    conn: &mut SqliteConnection,
    device: &str,
    schedules: &[Schedule],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM lock_schedules WHERE device_id = ?")
        .bind(device)
        .execute(&mut *conn)
        .await?;
    for (position, schedule) in schedules.iter().enumerate() {
        let days: Vec<&str> = schedule.days.iter().map(|day| day.as_str()).collect();
        sqlx::query(
            "INSERT INTO lock_schedules (device_id, position, days, start, \"end\", enabled) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(device)
        .bind(i64::try_from(position).unwrap_or(i64::MAX))
        .bind(days.join(","))
        .bind(schedule.start.to_string())
        .bind(schedule.end.to_string())
        .bind(i64::from(schedule.enabled))
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// What the server wants for one device: the manual order in force, if
/// any, as `(kind, Unix ms)`, and the last desired state.
#[derive(Debug, Clone, Copy)]
struct Control {
    order: Option<(CommandType, i64)>,
    desired: Desired,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            order: None,
            desired: Desired::Normal,
        }
    }
}

impl Control {
    /// The desired state at `now`; an order ends at the first slot change
    /// after it.
    fn at(self, schedules: &[Schedule], zone: &Zone, now: i64) -> Self {
        let order = self
            .order
            .filter(|(_, at)| !lock_schedule::changed_between(schedules, zone, *at, now));
        let desired = match order {
            Some((kind, _)) => Desired::of(kind),
            None => Desired::covered(lock_schedule::covered(schedules, zone, now)),
        };
        Self { order, desired }
    }
}

async fn load_control(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<Option<Control>, sqlx::Error> {
    let row =
        sqlx::query("SELECT order_type, order_at, desired FROM lock_control WHERE device_id = ?")
            .bind(device)
            .fetch_optional(conn)
            .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let order_type: Option<String> = row.try_get("order_type")?;
    let order_at: Option<i64> = row.try_get("order_at")?;
    let desired: String = row.try_get("desired")?;
    let order = match (order_type, order_at) {
        (Some(kind), Some(at)) => Some((
            CommandType::parse(&kind)
                .filter(|kind| kind.is_lock())
                .ok_or_else(|| fault("order", &kind))?,
            at,
        )),
        _ => None,
    };
    Ok(Some(Control {
        order,
        desired: Desired::parse(&desired).ok_or_else(|| fault("desired state", &desired))?,
    }))
}

/// Writes the control row; `evaluated_at` is set to `now` when `evaluated`,
/// else kept (or `now` for a new row).
async fn save_control(
    conn: &mut SqliteConnection,
    device: &str,
    control: Control,
    now: i64,
    evaluated: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO lock_control (device_id, order_type, order_at, desired, evaluated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5) \
         ON CONFLICT (device_id) DO UPDATE SET order_type = excluded.order_type, \
         order_at = excluded.order_at, desired = excluded.desired, \
         evaluated_at = CASE WHEN ?6 THEN excluded.evaluated_at ELSE lock_control.evaluated_at END",
    )
    .bind(device)
    .bind(control.order.map(|(kind, _)| kind.as_str()))
    .bind(control.order.map(|(_, at)| at))
    .bind(control.desired.as_str())
    .bind(now)
    .bind(evaluated)
    .execute(conn)
    .await?;
    Ok(())
}

/// The pending `LOCK`/`UNLOCK` of the device, if any (at most one).
async fn pending_lock(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<Option<Command>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, type, reason, request_id, status, created_at FROM commands \
         WHERE device_id = ? AND status = 'pending' AND type IN ('LOCK', 'UNLOCK') \
         ORDER BY created_at, id LIMIT 1",
    )
    .bind(device)
    .fetch_optional(conn)
    .await?;
    row.as_ref().map(Command::from_row).transpose()
}

pub(crate) async fn insert_command(
    conn: &mut SqliteConnection,
    device: &str,
    kind: CommandType,
    reason: Option<Reason>,
    now: i64,
) -> Result<Command, sqlx::Error> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO commands (device_id, type, reason, status, created_at) \
         VALUES (?, ?, ?, 'pending', ?) RETURNING id",
    )
    .bind(device)
    .bind(kind.as_str())
    .bind(reason.map(Reason::as_str))
    .bind(now)
    .fetch_one(conn)
    .await?;
    Ok(Command {
        id,
        kind,
        reason,
        request_id: None,
        status: CommandStatus::Pending,
        created_at: now,
    })
}

/// Inserts a `LOCK`/`UNLOCK` and annuls (deletes) `annulled`. The insert
/// goes first: `commands` has no `AUTOINCREMENT`, so deleting the newest row
/// first would let the new command reuse its id.
async fn insert_annulling(
    conn: &mut SqliteConnection,
    device: &str,
    kind: CommandType,
    reason: Reason,
    annulled: Option<Command>,
    now: i64,
) -> Result<Command, sqlx::Error> {
    let command = insert_command(conn, device, kind, Some(reason), now).await?;
    if let Some(annulled) = annulled {
        sqlx::query("DELETE FROM commands WHERE id = ?")
            .bind(annulled.id)
            .execute(conn)
            .await?;
    }
    Ok(command)
}

/// Creates a schedule `LOCK`/`UNLOCK`: none when one of the same kind is
/// pending; a pending one of the other kind is annulled.
async fn create_lock_command(
    conn: &mut SqliteConnection,
    device: &str,
    kind: CommandType,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let pending = pending_lock(conn, device).await?;
    if pending.as_ref().is_some_and(|pending| pending.kind == kind) {
        return Ok(None);
    }
    let command = insert_annulling(conn, device, kind, Reason::Schedule, pending, now).await?;
    Ok(Some(command.id))
}

/// Creates a `RELOAD_LOCK_SCHEDULES` unless one is pending.
async fn create_reload(
    conn: &mut SqliteConnection,
    device: &str,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let pending: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM commands WHERE device_id = ? AND status = 'pending' \
         AND type = 'RELOAD_LOCK_SCHEDULES' LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *conn)
    .await?;
    if pending.is_some() {
        return Ok(None);
    }
    let command = insert_command(conn, device, CommandType::ReloadLockSchedules, None, now).await?;
    Ok(Some(command.id))
}

/// Stores the new desired state; creates its command when it changed.
async fn apply_desired(
    conn: &mut SqliteConnection,
    device: &str,
    previous: Desired,
    next: Control,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let created = if next.desired == previous {
        None
    } else {
        create_lock_command(conn, device, next.desired.command(), now).await?
    };
    save_control(conn, device, next, now, true).await?;
    Ok(created)
}

/// Sets the lock state for an `ok` ack of a `LOCK`/`UNLOCK`, inside the
/// ack's transaction, unless a later command already set it.
pub(crate) async fn apply_lock_ack(
    conn: &mut SqliteConnection,
    device: &str,
    command: &Command,
    now: i64,
) -> Result<(), sqlx::Error> {
    let row = sqlx::query(
        "SELECT state, since, last_command_at, last_command_id FROM lock_state \
         WHERE device_id = ?",
    )
    .bind(device)
    .fetch_optional(&mut *conn)
    .await?;
    let state = Desired::of(command.kind);
    let mut since = Some(now);
    if let Some(row) = row {
        let last: (i64, i64) = (
            row.try_get("last_command_at")?,
            row.try_get("last_command_id")?,
        );
        if (command.created_at, command.id) <= last {
            return Ok(());
        }
        let current: String = row.try_get("state")?;
        if current == state.as_str() {
            since = row.try_get("since")?;
        }
    }
    let origin = command.reason.map(Reason::origin);
    sqlx::query(
        "INSERT INTO lock_state (device_id, state, origin, since, last_command_at, last_command_id) \
         VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT (device_id) DO UPDATE SET state = excluded.state, origin = excluded.origin, \
         since = excluded.since, last_command_at = excluded.last_command_at, \
         last_command_id = excluded.last_command_id",
    )
    .bind(device)
    .bind(state.as_str())
    .bind(origin)
    .bind(since)
    .bind(command.created_at)
    .bind(command.id)
    .execute(conn)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Panel: GET/PUT /policies/{device}/lock-schedules
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct ScheduleSet {
    schedules: Vec<Schedule>,
}

pub async fn get_schedules(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read_schedules(&state.pool, &device).await {
        Ok(Some(schedules)) => Json(ScheduleSet { schedules }).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// The schedules of the device; `None` when it does not exist.
async fn read_schedules(
    pool: &SqlitePool,
    device: &str,
) -> Result<Option<Vec<Schedule>>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    if !device_exists(&mut conn, device).await? {
        return Ok(None);
    }
    load_schedules(&mut conn, device).await.map(Some)
}

/// Replaces the device's schedules: `404` before the body is read, `400`
/// for an invalid body, and one transaction for the set and its commands.
pub async fn put_schedules(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
    body: Body,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let exists = match state.pool.acquire().await {
        Ok(mut conn) => device_exists(&mut conn, &device).await,
        Err(error) => Err(error),
    };
    match exists {
        Ok(true) => {}
        Ok(false) => return device_not_found(),
        Err(_) => return database_unavailable(),
    }
    let Ok(bytes) = axum::body::to_bytes(body, SCHEDULES_LIMIT).await else {
        return rejected("invalid schedules: body too large or unreadable");
    };
    let schedules = match lock_schedule::parse_set(&bytes) {
        Ok(schedules) => schedules,
        Err(invalid) => return rejected(&invalid.to_string()),
    };
    let now = state.clock.now_ms();
    let created = match replace(&state.pool, &state.zone, &device, &schedules, now).await {
        Ok(Some(created)) => created,
        Ok(None) => return device_not_found(),
        Err(_) => return database_unavailable(),
    };
    for id in created.into_iter().flatten() {
        state.connections.deliver(&device, id).await;
    }
    Json(ScheduleSet { schedules }).into_response()
}

fn rejected(message: &str) -> Response {
    (StatusCode::BAD_REQUEST, format!("{message}\n")).into_response()
}

/// Stores the set, ends the manual order, and creates the commands; returns
/// the ids to deliver (reload first), or `None` when the device is gone.
async fn replace(
    pool: &SqlitePool,
    zone: &Zone,
    device: &str,
    schedules: &[Schedule],
    now: i64,
) -> Result<Option<[Option<i64>; 2]>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !device_exists(&mut tx, device).await? {
        return Ok(None);
    }
    store_schedules(&mut tx, device, schedules).await?;
    let previous = load_control(&mut tx, device).await?.unwrap_or_default();
    let next = Control::default().at(schedules, zone, now);
    let lock = apply_desired(&mut tx, device, previous.desired, next, now).await?;
    let reload = create_reload(&mut tx, device, now).await?;
    tx.commit().await?;
    Ok(Some([reload, lock]))
}

// ---------------------------------------------------------------------------
// Panel: POST /policies/{device}/lock and /unlock
// ---------------------------------------------------------------------------

pub async fn lock(
    state: State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    manual(state, device, CommandType::Lock).await
}

pub async fn unlock(
    state: State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    manual(state, device, CommandType::Unlock).await
}

/// A manual order: reuses a pending command of the same kind (`200`),
/// annuls one of the other kind, and puts the order in force. The body and
/// the headers are never read.
async fn manual(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
    kind: CommandType,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let (code, mut command) = match order(&state.pool, &device, kind, now).await {
        Ok(Some(outcome)) => outcome,
        Ok(None) => return device_not_found(),
        Err(_) => return database_unavailable(),
    };
    command.status = match state.connections.deliver(&device, command.id).await {
        Delivery::Sent => CommandStatus::Sent,
        Delivery::AlreadyDelivered(status) => status,
        Delivery::NotSent => CommandStatus::Pending,
    };
    (code, Json(command)).into_response()
}

async fn order(
    pool: &SqlitePool,
    device: &str,
    kind: CommandType,
    now: i64,
) -> Result<Option<(StatusCode, Command)>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !device_exists(&mut tx, device).await? {
        return Ok(None);
    }
    let outcome = match pending_lock(&mut tx, device).await? {
        Some(mut pending) if pending.kind == kind => {
            sqlx::query("UPDATE commands SET reason = 'manual' WHERE id = ?")
                .bind(pending.id)
                .execute(&mut *tx)
                .await?;
            pending.reason = Some(Reason::Manual);
            (StatusCode::OK, pending)
        }
        other => {
            let created =
                insert_annulling(&mut tx, device, kind, Reason::Manual, other, now).await?;
            (StatusCode::CREATED, created)
        }
    };
    let control = Control {
        order: Some((kind, now)),
        desired: Desired::of(kind),
    };
    save_control(&mut tx, device, control, now, false).await?;
    tx.commit().await?;
    Ok(Some(outcome))
}

// ---------------------------------------------------------------------------
// Panel: GET /policies/{device}/lock-state
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct LockState {
    state: Desired,
    origin: Option<String>,
    since: Option<i64>,
    desired: Desired,
    last_command: Option<LastCommand>,
}

/// The last `LOCK`/`UNLOCK` of a device (#130).
#[derive(Serialize)]
struct LastCommand {
    id: i64,
    #[serde(rename = "type")]
    kind: CommandType,
    reason: Reason,
    status: CommandStatus,
    created_at: i64,
    acked_at: Option<i64>,
}

/// The confirmed lock state and the desired state now. Read-only.
pub async fn get_state(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read_state(&state.pool, &state.zone, &device, now).await {
        Ok(Some(lock_state)) => Json(lock_state).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

async fn read_state(
    pool: &SqlitePool,
    zone: &Zone,
    device: &str,
    now: i64,
) -> Result<Option<LockState>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    if !device_exists(&mut conn, device).await? {
        return Ok(None);
    }
    let schedules = load_schedules(&mut conn, device).await?;
    let control = load_control(&mut conn, device).await?.unwrap_or_default();
    let row = sqlx::query("SELECT state, origin, since FROM lock_state WHERE device_id = ?")
        .bind(device)
        .fetch_optional(&mut *conn)
        .await?;
    let (state, origin, since) = match row {
        Some(row) => {
            let state: String = row.try_get("state")?;
            (
                Desired::parse(&state).ok_or_else(|| fault("lock state", &state))?,
                row.try_get("origin")?,
                row.try_get("since")?,
            )
        }
        None => (Desired::Normal, None, None),
    };
    Ok(Some(LockState {
        state,
        origin,
        since,
        desired: control.at(&schedules, zone, now).desired,
        last_command: load_last_command(&mut conn, device).await?,
    }))
}

/// The newest `LOCK`/`UNLOCK` of the device, any reason and status.
async fn load_last_command(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<Option<LastCommand>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, type, reason, request_id, status, created_at, acked_at FROM commands \
         WHERE device_id = ? AND type IN ('LOCK', 'UNLOCK') \
         ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .bind(device)
    .fetch_optional(conn)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let command = Command::from_row(&row)?;
    let reason = command
        .reason
        .ok_or_else(|| fault("lock command reason", ""))?;
    Ok(Some(LastCommand {
        id: command.id,
        kind: command.kind,
        reason,
        status: command.status,
        created_at: command.created_at,
        acked_at: row.try_get("acked_at")?,
    }))
}

// ---------------------------------------------------------------------------
// Device: GET /lock-schedules/{device}
// ---------------------------------------------------------------------------

/// The device's own schedules, behind the shared identity check.
pub async fn device_schedules(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    match read_schedules(&state.pool, &identity.device).await {
        Ok(Some(schedules)) => Json(ScheduleSet { schedules }).into_response(),
        Ok(None) => identity::unauthorized(),
        Err(_) => database_unavailable(),
    }
}

// ---------------------------------------------------------------------------
// Tick
// ---------------------------------------------------------------------------

/// What one slot-change tick could not do.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TickReport {
    /// `(device id, error)` of every device whose evaluation failed.
    pub failed: Vec<(String, String)>,
}

/// Evaluates the slot changes of every device at the clock's "now". A
/// failure on one device is logged, rolled back and left to the next tick.
pub async fn tick(
    pool: &SqlitePool,
    clock: &Clock,
    zone: &Zone,
    connections: &Connections,
) -> TickReport {
    let now = clock.now_ms();
    let mut report = TickReport::default();
    let devices: Vec<String> = match sqlx::query_scalar("SELECT device_id FROM lock_control")
        .fetch_all(pool)
        .await
    {
        Ok(devices) => devices,
        Err(error) => {
            eprintln!("atalaya-server: lock schedule tick failed: {error}");
            return report;
        }
    };
    for device in devices {
        match evaluate(pool, zone, &device, now).await {
            Ok(Some(id)) => {
                connections.deliver(&device, id).await;
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("atalaya-server: lock schedule tick failed for device {device}: {error}");
                report.failed.push((device, error.to_string()));
            }
        }
    }
    report
}

async fn evaluate(
    pool: &SqlitePool,
    zone: &Zone,
    device: &str,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let Some(control) = load_control(&mut tx, device).await? else {
        return Ok(None);
    };
    let schedules = load_schedules(&mut tx, device).await?;
    let next = control.at(&schedules, zone, now);
    let created = apply_desired(&mut tx, device, control.desired, next, now).await?;
    tx.commit().await?;
    Ok(created)
}

/// Ticks every `TICK_EVERY` of the clock after `last`, until the server
/// stops.
pub(crate) async fn tick_periodically(
    pool: SqlitePool,
    clock: Clock,
    zone: Zone,
    connections: Connections,
    mut last: i64,
    mut stopped: watch::Receiver<()>,
) {
    let interval = i64::try_from(TICK_EVERY.as_millis()).unwrap_or(i64::MAX);
    loop {
        tokio::select! {
            _ = stopped.changed() => break,
            _ = clock.sleep_until(last.saturating_add(interval)) => {}
        }
        last = clock.now_ms();
        tick(&pool, &clock, &zone, &connections).await;
    }
}

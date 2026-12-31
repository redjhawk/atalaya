//! Anti-theft mode cycle (#145): activation, renewal, deactivation and
//! expiry, on the panel; the device reads its state on the device API.
//!
//! An activation lasts one hour from its activation or its last renewal.
//! Whether it is vigente is computed from the clock, so no answer shows one
//! vigente past its end; the expiry pass stores the end afterwards, with the
//! end as its time.
//!
//! Activating (a new activation), renewing and deactivating also leave one
//! `ANTI_THEFT_CHANGED` command in the same transaction, unless one is
//! already pending, and push it after the commit; the expiry creates none.
//!
//! Every registered event (the expiry's included) also records its alert
//! (#151): the recipients and a `RELOAD_ANTI_THEFT`, in the same transaction.

use std::time::Duration;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::{Row, SqliteConnection, SqlitePool};
use tokio::sync::watch;

use crate::PanelState;
use crate::anti_theft_alarm;
use crate::anti_theft_alerts;
use crate::command_connection::Connections;
use crate::commands::device_not_found;
use crate::identity::{self, DeviceState, database_unavailable};
use crate::retention::Clock;

/// The duration of an activation: one hour in ms.
const HOUR_MS: i64 = 3_600_000;

/// Interval of the expiry pass.
const EXPIRY_TICK: Duration = Duration::from_secs(30);

const EXPIRED: &str = "EXPIRED";

const PANEL: &str = "panel";
const DEVICE: &str = "device";

/// One entry of an activation's history.
#[derive(Debug, Clone, Serialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    by: String,
    at: i64,
}

/// An activation as every panel route shows it.
#[derive(Debug, Clone, Serialize)]
struct Activation {
    id: i64,
    started_at: i64,
    ends_at: i64,
    ended_at: Option<i64>,
    end_reason: Option<String>,
    events: Vec<Event>,
}

/// The activation at `now`: an unclosed one past its end is shown expired
/// at its end, as the expiry pass will store it.
fn view(mut activation: Activation, now: i64) -> Activation {
    if activation.ended_at.is_none() && activation.ends_at <= now {
        activation.ended_at = Some(activation.ends_at);
        activation.end_reason = Some(EXPIRED.to_string());
        if !activation.events.iter().any(|event| event.kind == EXPIRED) {
            activation.events.push(Event {
                kind: EXPIRED.to_string(),
                by: "server".to_string(),
                at: activation.ends_at,
            });
        }
    }
    activation
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

pub(crate) async fn device_exists(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(conn)
        .await?;
    Ok(found.is_some())
}

async fn load(conn: &mut SqliteConnection, id: i64) -> Result<Activation, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, started_at, ends_at, ended_at, end_reason FROM anti_theft_activations \
         WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&mut *conn)
    .await?;
    let events = sqlx::query(
        "SELECT type, by, at FROM anti_theft_events WHERE activation_id = ? ORDER BY at, id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?
    .iter()
    .map(|event| {
        Ok(Event {
            kind: event.try_get("type")?,
            by: event.try_get("by")?,
            at: event.try_get("at")?,
        })
    })
    .collect::<Result<Vec<_>, sqlx::Error>>()?;
    Ok(Activation {
        id: row.try_get("id")?,
        started_at: row.try_get("started_at")?,
        ends_at: row.try_get("ends_at")?,
        ended_at: row.try_get("ended_at")?,
        end_reason: row.try_get("end_reason")?,
        events,
    })
}

/// The `(id, ends_at)` of the device's vigente activation at `now`, if any.
/// The only place that states the vigente rule.
pub(crate) async fn vigente(
    conn: &mut SqliteConnection,
    device: &str,
    now: i64,
) -> Result<Option<(i64, i64)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, ends_at FROM anti_theft_activations \
         WHERE device_id = ? AND ended_at IS NULL AND ends_at > ?",
    )
    .bind(device)
    .bind(now)
    .fetch_optional(conn)
    .await
}

/// Registers an event of `device`'s activation with its alert: the
/// recipients and a `RELOAD_ANTI_THEFT` (#151). Returns the id of the new
/// command, if one was created, to push after the commit.
async fn insert_event(
    conn: &mut SqliteConnection,
    device: &str,
    activation: i64,
    kind: &str,
    by: &str,
    at: i64,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let event: i64 = sqlx::query_scalar(
        "INSERT INTO anti_theft_events (activation_id, type, by, at) VALUES (?, ?, ?, ?) \
         RETURNING id",
    )
    .bind(activation)
    .bind(kind)
    .bind(by)
    .bind(at)
    .fetch_one(&mut *conn)
    .await?;
    anti_theft_alerts::record_alert(conn, device, event, now).await
}

/// Expires the due sound orders, then closes every unclosed activation due
/// at `now`, of `device` or of every device, at its end. Returns the
/// `(device, command id)` of every `STOP_ALARM` and `RELOAD_ANTI_THEFT`
/// created.
async fn expire_rows(
    conn: &mut SqliteConnection,
    device: Option<&str>,
    now: i64,
) -> Result<Vec<(String, i64)>, sqlx::Error> {
    // Sound orders expire at their own time, before any closing.
    anti_theft_alarm::expire_in(conn, device, now).await?;
    let due: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT id, device_id, ends_at FROM anti_theft_activations \
         WHERE ended_at IS NULL AND ends_at <= ?1 AND (?2 IS NULL OR device_id = ?2)",
    )
    .bind(now)
    .bind(device)
    .fetch_all(&mut *conn)
    .await?;
    let mut created = Vec::new();
    for (id, owner, ends_at) in due {
        sqlx::query(
            "UPDATE anti_theft_activations SET ended_at = ends_at, end_reason = 'EXPIRED' \
             WHERE id = ? AND ended_at IS NULL",
        )
        .bind(id)
        .execute(&mut *conn)
        .await?;
        if let Some(command) = anti_theft_alarm::on_close(conn, &owner, id, ends_at, now).await? {
            created.push((owner.clone(), command));
        }
        if let Some(command) =
            insert_event(conn, &owner, id, EXPIRED, "server", ends_at, now).await?
        {
            created.push((owner, command));
        }
    }
    Ok(created)
}

/// Closes every unclosed activation whose end is at or before `now`;
/// returns the `(device, command id)` of the commands created.
async fn expire_all(pool: &SqlitePool, now: i64) -> Result<Vec<(String, i64)>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let created = expire_rows(&mut tx, None, now).await?;
    tx.commit().await?;
    Ok(created)
}

/// Closes every unclosed activation whose end is at or before `now`.
pub async fn expire_due(pool: &SqlitePool, now: i64) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let due: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM anti_theft_activations WHERE ended_at IS NULL AND ends_at <= ?",
    )
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    expire_rows(&mut tx, None, now).await?;
    tx.commit().await?;
    Ok(usize::try_from(due).unwrap_or_default())
}

/// One expiry pass at the clock's "now"; a failure is logged to stderr.
/// The commands it creates are pushed through `connections`.
pub async fn tick(pool: &SqlitePool, clock: &Clock, connections: &Connections) {
    match expire_all(pool, clock.now_ms()).await {
        Ok(created) => {
            for (device, command) in created {
                connections.deliver(&device, command).await;
            }
        }
        Err(error) => eprintln!("atalaya-server: anti-theft expiry failed: {error}"),
    }
}

/// Runs the expiry every `EXPIRY_TICK` of the clock after `last`, until the
/// server stops.
pub(crate) async fn tick_periodically(
    pool: SqlitePool,
    clock: Clock,
    connections: Connections,
    mut last: i64,
    mut stopped: watch::Receiver<()>,
) {
    let interval = i64::try_from(EXPIRY_TICK.as_millis()).unwrap_or(i64::MAX);
    loop {
        tokio::select! {
            _ = stopped.changed() => break,
            _ = clock.sleep_until(last.saturating_add(interval)) => {}
        }
        last = clock.now_ms();
        tick(&pool, &clock, &connections).await;
    }
}

// ---------------------------------------------------------------------------
// Panel actions
// ---------------------------------------------------------------------------

enum Outcome {
    NoDevice,
    NoActive,
    /// The answer, the activation and the commands created by the change
    /// (`ANTI_THEFT_CHANGED`, `RELOAD_ANTI_THEFT`, `STOP_ALARM`), to push
    /// after the commit.
    Done(StatusCode, Activation, Vec<i64>),
}

/// Pushes the commands a change created.
async fn deliver(connections: &Connections, device: &str, commands: Vec<i64>) {
    for id in commands {
        connections.deliver(device, id).await;
    }
}

#[derive(Clone, Copy)]
enum Action {
    Activate,
    Renew,
    Deactivate,
}

pub async fn activate(
    state: State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    act(state, device, Action::Activate).await
}

pub async fn renew(
    state: State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    act(state, device, Action::Renew).await
}

pub async fn deactivate(
    state: State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    act(state, device, Action::Deactivate).await
}

/// Runs one action; the body and the headers are never read.
async fn act(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
    action: Action,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match change(&state.pool, &device, action, PANEL, now).await {
        Ok(Outcome::Done(code, activation, commands)) => {
            deliver(&state.connections, &device, commands).await;
            (code, Json(view(activation, now))).into_response()
        }
        Ok(Outcome::NoActive) => {
            (StatusCode::CONFLICT, "no hay activación vigente\n").into_response()
        }
        Ok(Outcome::NoDevice) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// The action under one write lock, all or nothing; `by` is who activates.
async fn change(
    pool: &SqlitePool,
    device: &str,
    action: Action,
    by: &str,
    now: i64,
) -> Result<Outcome, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !device_exists(&mut tx, device).await? {
        return Ok(Outcome::NoDevice);
    }
    anti_theft_alarm::expire_in(&mut tx, Some(device), now).await?;
    let mut created = Vec::new();
    if let Action::Activate = action {
        created = expire_rows(&mut tx, Some(device), now)
            .await?
            .into_iter()
            .map(|(_, command)| command)
            .collect();
    }
    let current = vigente(&mut tx, device, now).await?.map(|(id, _)| id);
    let (code, id, event) = match (action, current) {
        (Action::Activate, Some(id)) => (StatusCode::OK, id, None),
        (Action::Activate, None) => {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO anti_theft_activations (device_id, started_at, ends_at) \
                 VALUES (?, ?, ?) RETURNING id",
            )
            .bind(device)
            .bind(now)
            .bind(now + HOUR_MS)
            .fetch_one(&mut *tx)
            .await?;
            let event = insert_event(&mut tx, device, id, "ACTIVATED", by, now, now).await?;
            (StatusCode::CREATED, id, event)
        }
        (_, None) => return Ok(Outcome::NoActive),
        (Action::Renew, Some(id)) => {
            sqlx::query(
                "UPDATE anti_theft_activations SET ends_at = ? \
                 WHERE id = ? AND ended_at IS NULL AND ends_at > ?",
            )
            .bind(now + HOUR_MS)
            .bind(id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
            let event = insert_event(&mut tx, device, id, "RENEWED", PANEL, now, now).await?;
            (StatusCode::OK, id, event)
        }
        (Action::Deactivate, Some(id)) => {
            sqlx::query(
                "UPDATE anti_theft_activations SET ended_at = ?, end_reason = 'DEACTIVATED' \
                 WHERE id = ? AND ended_at IS NULL",
            )
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            created.extend(anti_theft_alarm::on_close(&mut tx, device, id, now, now).await?);
            let event = insert_event(&mut tx, device, id, "DEACTIVATED", PANEL, now, now).await?;
            (StatusCode::OK, id, event)
        }
    };
    created.extend(event);
    // An activate that finds a vigente one (`200`) changes nothing.
    let changed = !matches!(action, Action::Activate) || code == StatusCode::CREATED;
    let notice = if changed {
        notice(&mut tx, device, now).await?
    } else {
        None
    };
    let activation = load(&mut tx, id).await?;
    tx.commit().await?;
    let commands = notice.into_iter().chain(created).collect();
    Ok(Outcome::Done(code, activation, commands))
}

/// Creates a pending `ANTI_THEFT_CHANGED` for the device unless one is
/// already pending; returns the id of the new one.
async fn notice(
    conn: &mut SqliteConnection,
    device: &str,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let pending: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM commands \
         WHERE device_id = ? AND type = 'ANTI_THEFT_CHANGED' AND status = 'pending' LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *conn)
    .await?;
    if pending.is_some() {
        return Ok(None);
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO commands (device_id, type, status, created_at) \
         VALUES (?, 'ANTI_THEFT_CHANGED', 'pending', ?) RETURNING id",
    )
    .bind(device)
    .bind(now)
    .fetch_one(conn)
    .await?;
    Ok(Some(id))
}

// ---------------------------------------------------------------------------
// Panel reads
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct Current {
    activation: Option<Activation>,
}

#[derive(Serialize)]
struct History {
    activations: Vec<Activation>,
}

/// `GET /anti-theft/{device}`: the vigente activation or `null`.
pub async fn show(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read_current(&state.pool, &device, now).await {
        Ok(Some(current)) => Json(current).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

async fn read_current(
    pool: &SqlitePool,
    device: &str,
    now: i64,
) -> Result<Option<Current>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    if !device_exists(&mut conn, device).await? {
        return Ok(None);
    }
    let activation = match vigente(&mut conn, device, now).await? {
        Some((id, _)) => Some(view(load(&mut conn, id).await?, now)),
        None => None,
    };
    Ok(Some(Current { activation }))
}

/// `GET /anti-theft/{device}/history`: every activation, newest first.
pub async fn history(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read_history(&state.pool, &device, now).await {
        Ok(Some(history)) => Json(history).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

async fn read_history(
    pool: &SqlitePool,
    device: &str,
    now: i64,
) -> Result<Option<History>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    if !device_exists(&mut conn, device).await? {
        return Ok(None);
    }
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM anti_theft_activations WHERE device_id = ? \
         ORDER BY started_at DESC, id DESC",
    )
    .bind(device)
    .fetch_all(&mut *conn)
    .await?;
    let mut activations = Vec::with_capacity(ids.len());
    for id in ids {
        activations.push(view(load(&mut conn, id).await?, now));
    }
    Ok(Some(History { activations }))
}

// ---------------------------------------------------------------------------
// Device: GET /anti-theft-status/{device}
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct DeviceStatus {
    active: bool,
    ends_at: Option<i64>,
}

/// The device's own state, behind the shared identity check.
pub async fn device_status(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let ends_at = match state.pool.acquire().await {
        Ok(mut conn) => vigente(&mut conn, &identity.device, state.clock.now_ms()).await,
        Err(error) => Err(error),
    };
    match ends_at.map(|row| row.map(|(_, ends_at)| ends_at)) {
        Ok(ends_at) => Json(DeviceStatus {
            active: ends_at.is_some(),
            ends_at,
        })
        .into_response(),
        Err(_) => database_unavailable(),
    }
}

// ---------------------------------------------------------------------------
// Device: POST /anti-theft-status/{device}/activate
// ---------------------------------------------------------------------------

/// The device activates its own mode: `201` when created, `200` when one is
/// already vigente. The body is never read.
pub async fn device_activate(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let now = state.clock.now_ms();
    match change(&state.pool, &identity.device, Action::Activate, DEVICE, now).await {
        Ok(Outcome::Done(code, activation, commands)) => {
            deliver(&state.connections, &identity.device, commands).await;
            (
                code,
                Json(DeviceStatus {
                    active: true,
                    ends_at: Some(activation.ends_at),
                }),
            )
                .into_response()
        }
        // Activate never answers NoActive, and the identity check found the device.
        Ok(_) | Err(_) => database_unavailable(),
    }
}

//! Device information in the anti-theft mode (#204): the panel asks for it
//! (and a new activation asks by itself), a `REQUEST_DEVICE_INFO` command
//! carries the request to the device, and the device answers on
//! `POST /device-info/{device}/replies`. The first reply of a request wins;
//! nothing expires.

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::PanelState;
use crate::anti_theft::{device_exists, vigente};
use crate::commands::device_not_found;
use crate::identity::{
    self, DeviceState, Identity, database_unavailable, still_enrolled, unauthorized,
};

/// Largest reply body read, in bytes: 64 KiB.
const REPLY_LIMIT: usize = 64 * 1024;

/// A `SELECT` of the columns `Request::from_row` reads, with `$tail`.
macro_rules! select_requests {
    ($tail:literal) => {
        concat!(
            "SELECT id, status, requested_by, requested_at, ended_at \
             FROM device_info_requests ",
            $tail
        )
    };
}

/// A `SELECT` of the columns `Reply::from_row` reads, with `$tail`.
macro_rules! select_replies {
    ($tail:literal) => {
        concat!(
            "SELECT id, request_id, activation_id, received_at, battery_level, \
             battery_charging, network_type, network_generation, operator, sim_inserted, \
             sim_iccid, sim_number, imei FROM device_info_replies ",
            $tail
        )
    };
}

/// An information request as the panel shows it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Request {
    id: i64,
    status: String,
    requested_by: String,
    requested_at: i64,
    ended_at: Option<i64>,
}

impl Request {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            status: row.try_get("status")?,
            requested_by: row.try_get("requested_by")?,
            requested_at: row.try_get("requested_at")?,
            ended_at: row.try_get("ended_at")?,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
struct Battery {
    level: Option<i64>,
    charging: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
struct Network {
    #[serde(rename = "type")]
    kind: Option<String>,
    generation: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
struct Sim {
    inserted: Option<bool>,
    iccid: Option<String>,
    number: Option<String>,
}

/// The data of a reply, as the device sends it and as it is stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
struct Data {
    battery: Battery,
    network: Network,
    operator: Option<String>,
    sim: Sim,
    imei: Option<String>,
}

/// A stored reply, as both the device route and the panel show it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Reply {
    id: i64,
    request_id: i64,
    activation_id: Option<i64>,
    received_at: i64,
    #[serde(flatten)]
    data: Data,
}

impl Reply {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            request_id: row.try_get("request_id")?,
            activation_id: row.try_get("activation_id")?,
            received_at: row.try_get("received_at")?,
            data: Data {
                battery: Battery {
                    level: row.try_get("battery_level")?,
                    charging: row.try_get("battery_charging")?,
                },
                network: Network {
                    kind: row.try_get("network_type")?,
                    generation: row.try_get("network_generation")?,
                },
                operator: row.try_get("operator")?,
                sim: Sim {
                    inserted: row.try_get("sim_inserted")?,
                    iccid: row.try_get("sim_iccid")?,
                    number: row.try_get("sim_number")?,
                },
                imei: row.try_get("imei")?,
            },
        })
    }
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

pub(crate) async fn load_request(
    conn: &mut SqliteConnection,
    id: i64,
) -> Result<Request, sqlx::Error> {
    let row = sqlx::query(select_requests!("WHERE id = ?"))
        .bind(id)
        .fetch_one(conn)
        .await?;
    Request::from_row(&row)
}

/// The device's newest request, in any status.
pub(crate) async fn current_request(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<Option<Request>, sqlx::Error> {
    let row = sqlx::query(select_requests!(
        "WHERE device_id = ? ORDER BY requested_at DESC, id DESC LIMIT 1"
    ))
    .bind(device)
    .fetch_optional(conn)
    .await?;
    row.as_ref().map(Request::from_row).transpose()
}

pub(crate) async fn reply_for(
    conn: &mut SqliteConnection,
    request_id: i64,
) -> Result<Option<Reply>, sqlx::Error> {
    let row = sqlx::query(select_replies!("WHERE request_id = ?"))
        .bind(request_id)
        .fetch_optional(conn)
        .await?;
    row.as_ref().map(Reply::from_row).transpose()
}

pub(crate) async fn last_reply(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<Option<Reply>, sqlx::Error> {
    let row = sqlx::query(select_replies!(
        "WHERE device_id = ? ORDER BY received_at DESC, id DESC LIMIT 1"
    ))
    .bind(device)
    .fetch_optional(conn)
    .await?;
    row.as_ref().map(Reply::from_row).transpose()
}

async fn all_replies(conn: &mut SqliteConnection, device: &str) -> Result<Vec<Reply>, sqlx::Error> {
    sqlx::query(select_replies!(
        "WHERE device_id = ? ORDER BY received_at DESC, id DESC"
    ))
    .bind(device)
    .fetch_all(conn)
    .await?
    .iter()
    .map(Reply::from_row)
    .collect()
}

/// What `ensure_request` did.
pub(crate) enum Ensured {
    /// A new pending request and its `REQUEST_DEVICE_INFO` command.
    Created { request: Request, command: i64 },
    /// The request already pending; nothing was written.
    Existing(Request),
}

/// Leaves one pending request for the device, with its command, unless one
/// is already pending. Runs inside the caller's `BEGIN IMMEDIATE`.
pub(crate) async fn ensure_request(
    conn: &mut SqliteConnection,
    device: &str,
    requested_by: &str,
    now: i64,
) -> Result<Ensured, sqlx::Error> {
    if let Some(request) = current_request(conn, device).await?
        && request.status == "pending"
    {
        return Ok(Ensured::Existing(request));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO device_info_requests (device_id, status, requested_by, requested_at) \
         VALUES (?, 'pending', ?, ?) RETURNING id",
    )
    .bind(device)
    .bind(requested_by)
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;
    let command: i64 = sqlx::query_scalar(
        "INSERT INTO commands (device_id, type, request_id, status, created_at) \
         VALUES (?, 'REQUEST_DEVICE_INFO', ?, 'pending', ?) RETURNING id",
    )
    .bind(device)
    .bind(id)
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;
    let request = load_request(conn, id).await?;
    Ok(Ensured::Created { request, command })
}

/// The `error` ack of a request's command: a pending request ends in
/// `error`; an answered or failed one never changes.
pub(crate) async fn apply_ack_error(
    conn: &mut SqliteConnection,
    request_id: i64,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE device_info_requests SET status = 'error', ended_at = ? \
         WHERE id = ? AND status = 'pending'",
    )
    .bind(now)
    .bind(request_id)
    .execute(conn)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Panel: POST /anti-theft/{device}/device-info/request
// ---------------------------------------------------------------------------

enum Asked {
    NoDevice,
    NotActive,
    Done(Ensured),
}

/// Asks the device for its information while the mode is active. The body
/// and the headers are never read.
pub async fn request(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match ask(&state.pool, &device, now).await {
        Ok(Asked::Done(Ensured::Created { request, command })) => {
            state.connections.deliver(&device, command).await;
            (StatusCode::CREATED, Json(request)).into_response()
        }
        Ok(Asked::Done(Ensured::Existing(request))) => Json(request).into_response(),
        Ok(Asked::NotActive) => {
            (StatusCode::CONFLICT, "el modo antirrobo no está activo\n").into_response()
        }
        Ok(Asked::NoDevice) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

async fn ask(pool: &SqlitePool, device: &str, now: i64) -> Result<Asked, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !device_exists(&mut tx, device).await? {
        return Ok(Asked::NoDevice);
    }
    if vigente(&mut tx, device, now).await?.is_none() {
        return Ok(Asked::NotActive);
    }
    let ensured = ensure_request(&mut tx, device, "panel", now).await?;
    tx.commit().await?;
    Ok(Asked::Done(ensured))
}

// ---------------------------------------------------------------------------
// Panel reads
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct Shown {
    request: Option<Request>,
    reply: Option<Reply>,
}

#[derive(Serialize)]
struct Replies {
    replies: Vec<Reply>,
}

/// `GET /anti-theft/{device}/device-info`: the newest request and reply.
pub async fn show(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let shown = async {
        let mut conn = state.pool.acquire().await?;
        if !device_exists(&mut conn, &device).await? {
            return Ok(None);
        }
        let request = current_request(&mut conn, &device).await?;
        let reply = last_reply(&mut conn, &device).await?;
        Ok::<_, sqlx::Error>(Some(Shown { request, reply }))
    };
    read_response(shown.await)
}

/// `GET /anti-theft/{device}/device-info/replies`: every reply, newest first.
pub async fn replies(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let replies = async {
        let mut conn = state.pool.acquire().await?;
        if !device_exists(&mut conn, &device).await? {
            return Ok(None);
        }
        let replies = all_replies(&mut conn, &device).await?;
        Ok::<_, sqlx::Error>(Some(Replies { replies }))
    };
    read_response(replies.await)
}

fn read_response<T: Serialize>(read: Result<Option<T>, sqlx::Error>) -> Response {
    match read {
        Ok(Some(body)) => Json(body).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

// ---------------------------------------------------------------------------
// Device: POST /device-info/{device}/replies
// ---------------------------------------------------------------------------

enum Stored {
    NotEnrolled,
    NotFound,
    Conflict,
    Created(Reply),
    Existing(Reply),
}

/// The device's reply to a request. Identity is checked before the body is
/// read, and the body before any look-up.
pub async fn post_reply(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let bytes = axum::body::to_bytes(body, REPLY_LIMIT).await.ok();
    let Some((request_id, data)) = bytes.as_deref().and_then(parse_reply) else {
        return (StatusCode::BAD_REQUEST, "invalid reply\n").into_response();
    };
    let now = state.clock.now_ms();
    match store_reply(&state.pool, &identity, request_id, data, now).await {
        Ok(Stored::Created(reply)) => (StatusCode::CREATED, Json(reply)).into_response(),
        Ok(Stored::Existing(reply)) => Json(reply).into_response(),
        Ok(Stored::NotFound) => (StatusCode::NOT_FOUND, "request not found\n").into_response(),
        Ok(Stored::Conflict) => (StatusCode::CONFLICT, "status conflict\n").into_response(),
        Ok(Stored::NotEnrolled) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

async fn store_reply(
    pool: &SqlitePool,
    identity: &Identity,
    request_id: i64,
    data: Data,
    now: i64,
) -> Result<Stored, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(Stored::NotEnrolled);
    }
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM device_info_requests WHERE id = ? AND device_id = ?",
    )
    .bind(request_id)
    .bind(&identity.device)
    .fetch_optional(&mut *tx)
    .await?;
    match status.as_deref() {
        None => return Ok(Stored::NotFound),
        Some("error") => return Ok(Stored::Conflict),
        Some("answered") => {
            return Ok(match reply_for(&mut tx, request_id).await? {
                Some(reply) => Stored::Existing(reply),
                None => Stored::Conflict,
            });
        }
        Some(_) => {}
    }
    let activation_id = vigente(&mut tx, &identity.device, now)
        .await?
        .map(|(id, _)| id);
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO device_info_replies (request_id, device_id, activation_id, received_at, \
         battery_level, battery_charging, network_type, network_generation, operator, \
         sim_inserted, sim_iccid, sim_number, imei) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(request_id)
    .bind(&identity.device)
    .bind(activation_id)
    .bind(now)
    .bind(data.battery.level)
    .bind(data.battery.charging)
    .bind(&data.network.kind)
    .bind(&data.network.generation)
    .bind(&data.operator)
    .bind(data.sim.inserted)
    .bind(&data.sim.iccid)
    .bind(&data.sim.number)
    .bind(&data.imei)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE device_info_requests SET status = 'answered', ended_at = ? \
         WHERE id = ? AND status = 'pending'",
    )
    .bind(now)
    .bind(request_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM commands WHERE request_id = ? AND status = 'pending'")
        .bind(request_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Stored::Created(Reply {
        id,
        request_id,
        activation_id,
        received_at: now,
        data,
    }))
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// The request id and data of a valid reply body; `None` when invalid.
/// `null` and absent are the same; unknown fields are ignored.
fn parse_reply(bytes: &[u8]) -> Option<(i64, Data)> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let body = value.as_object()?;
    let request_id = body.get("request_id")?.as_i64().filter(|id| *id >= 1)?;
    let battery = object(body, "battery")?;
    let network = object(body, "network")?;
    let sim = object(body, "sim")?;
    let data = Data {
        battery: Battery {
            level: optional(&battery, "level", |v| {
                v.as_i64().filter(|l| (0..=100).contains(l))
            })?,
            charging: optional(&battery, "charging", Value::as_bool)?,
        },
        network: Network {
            kind: one_of(&network, "type", &["wifi", "mobile"])?,
            generation: one_of(&network, "generation", &["2G", "3G", "4G", "5G"])?,
        },
        operator: text(body, "operator", 64)?,
        sim: Sim {
            inserted: optional(&sim, "inserted", Value::as_bool)?,
            iccid: text(&sim, "iccid", 32)?,
            number: text(&sim, "number", 32)?,
        },
        imei: text(body, "imei", 32)?,
    };
    let generation_ok =
        data.network.generation.is_none() || data.network.kind.as_deref() == Some("mobile");
    let sim_ok =
        data.sim.inserted != Some(false) || (data.sim.iccid.is_none() && data.sim.number.is_none());
    (generation_ok && sim_ok).then_some((request_id, data))
}

/// The nested object `key`: empty when absent or `null`; `None` when it is
/// anything else.
fn object(body: &Map<String, Value>, key: &str) -> Option<Map<String, Value>> {
    match body.get(key) {
        None | Some(Value::Null) => Some(Map::new()),
        Some(Value::Object(object)) => Some(object.clone()),
        Some(_) => None,
    }
}

/// `Some(None)` for absent or `null`, `Some(Some(v))` when `read` accepts
/// the value, `None` when it rejects it.
fn optional<T>(
    body: &Map<String, Value>,
    key: &str,
    read: impl Fn(&Value) -> Option<T>,
) -> Option<Option<T>> {
    match body.get(key) {
        None | Some(Value::Null) => Some(None),
        Some(value) => read(value).map(Some),
    }
}

fn text(body: &Map<String, Value>, key: &str, limit: usize) -> Option<Option<String>> {
    optional(body, key, |value| {
        value
            .as_str()
            .filter(|text| (1..=limit).contains(&text.chars().count()))
            .map(str::to_owned)
    })
}

fn one_of(body: &Map<String, Value>, key: &str, allowed: &[&str]) -> Option<Option<String>> {
    optional(body, key, |value| {
        value
            .as_str()
            .filter(|text| allowed.contains(text))
            .map(str::to_owned)
    })
}

//! The call policy of a device (#131): the device reads it with
//! `GET /policies/{device}/call`; the panel replaces it with
//! `PUT /policies/{device}/call`, which leaves one pending
//! `UPDATE_CALL_POLICY` command when the policy changed. The server keeps no
//! call log.

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::Value;
use sqlx::{Row, SqliteConnection};

use crate::PanelState;
use crate::commands::device_not_found;
use crate::contact_sync::{BODY_LIMIT, is_e164};
use crate::identity::{self, DeviceState, database_unavailable, now_ms};

/// Most allowed numbers in one policy.
const MAX_NUMBERS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
enum Mode {
    #[serde(rename = "OFF")]
    Off,
    #[serde(rename = "ALL_CONTACTS")]
    AllContacts,
    #[serde(rename = "EXPLICIT_LIST")]
    ExplicitList,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Off, Self::AllContacts, Self::ExplicitList];

    fn as_str(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::AllContacts => "ALL_CONTACTS",
            Self::ExplicitList => "EXPLICIT_LIST",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.as_str() == text)
    }
}

/// A call policy; two are equal only with the same list in the same order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CallPolicy {
    mode: Mode,
    allowed_numbers: Vec<String>,
    default_region: String,
}

impl Default for CallPolicy {
    fn default() -> Self {
        Self {
            mode: Mode::Off,
            allowed_numbers: Vec::new(),
            default_region: "ES".to_owned(),
        }
    }
}

impl CallPolicy {
    /// A policy body: the three fields, valid; other fields are ignored.
    fn parse(bytes: &[u8]) -> Option<Self> {
        let value: Value = serde_json::from_slice(bytes).ok()?;
        let mode = Mode::parse(value.get("mode")?.as_str()?)?;
        let list = value.get("allowed_numbers")?.as_array()?;
        if list.len() > MAX_NUMBERS {
            return None;
        }
        let allowed_numbers = list
            .iter()
            .map(|number| number.as_str().filter(|n| is_e164(n)).map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        let region = value.get("default_region")?.as_str()?;
        let valid_region = region.len() == 2 && region.bytes().all(|b| b.is_ascii_uppercase());
        valid_region.then(|| Self {
            mode,
            allowed_numbers,
            default_region: region.to_owned(),
        })
    }
}

/// The stored policy of the device, or the default; a stored value the
/// server cannot decode is a database fault.
async fn stored(conn: &mut SqliteConnection, device: &str) -> Result<CallPolicy, sqlx::Error> {
    let row = sqlx::query(
        "SELECT mode, allowed_numbers, default_region FROM call_policies WHERE device_id = ?",
    )
    .bind(device)
    .fetch_optional(conn)
    .await?;
    let Some(row) = row else {
        return Ok(CallPolicy::default());
    };
    let mode: String = row.try_get("mode")?;
    let numbers: String = row.try_get("allowed_numbers")?;
    Ok(CallPolicy {
        mode: Mode::parse(&mode)
            .ok_or_else(|| sqlx::Error::Decode(format!("unknown mode {mode:?}").into()))?,
        allowed_numbers: serde_json::from_str(&numbers)
            .map_err(|e| sqlx::Error::Decode(e.into()))?,
        default_region: row.try_get("default_region")?,
    })
}

// ---------------------------------------------------------------------------
// GET /policies/{device}/call (device)
// ---------------------------------------------------------------------------

/// The current policy of the device; writes nothing.
pub async fn query(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let policy = match state.pool.acquire().await {
        Ok(mut conn) => stored(&mut conn, &identity.device).await,
        Err(error) => Err(error),
    };
    match policy {
        Ok(policy) => Json(policy).into_response(),
        Err(_) => database_unavailable(),
    }
}

// ---------------------------------------------------------------------------
// GET /policies/{device}/call (panel)
// ---------------------------------------------------------------------------

/// The stored or default policy of an enrolled or revoked device; headers
/// are never read and nothing is written.
pub async fn show(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read(&state.pool, &device).await {
        Ok(Some(policy)) => Json(policy).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

async fn read(pool: &sqlx::SqlitePool, device: &str) -> Result<Option<CallPolicy>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Ok(None);
    }
    stored(&mut tx, device).await.map(Some)
}

// ---------------------------------------------------------------------------
// PUT /policies/{device}/call (panel)
// ---------------------------------------------------------------------------

enum Change {
    /// Stored; the id of the command created, if any.
    Stored(Option<i64>),
    NoDevice,
}

/// Replaces the policy of the device and, after commit, delivers a new
/// `UPDATE_CALL_POLICY` command over an open command connection. Headers are
/// never read.
pub async fn change(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
    body: Body,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let bytes = axum::body::to_bytes(body, BODY_LIMIT).await.ok();
    let Some(policy) = bytes.as_deref().and_then(CallPolicy::parse) else {
        return (StatusCode::BAD_REQUEST, "invalid policy\n").into_response();
    };
    match replace(&state.pool, &device, &policy).await {
        Ok(Change::Stored(command)) => {
            if let Some(id) = command {
                state.connections.deliver(&device, id).await;
            }
            Json(policy).into_response()
        }
        Ok(Change::NoDevice) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// Policy and command under one write lock: both or neither.
async fn replace(
    pool: &sqlx::SqlitePool,
    device: &str,
    policy: &CallPolicy,
) -> Result<Change, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Ok(Change::NoDevice);
    }
    let current = stored(&mut tx, device).await?;
    let numbers = serde_json::to_string(&policy.allowed_numbers)
        .map_err(|e| sqlx::Error::Encode(e.into()))?;
    sqlx::query(
        "INSERT INTO call_policies (device_id, mode, allowed_numbers, default_region) \
         VALUES (?, ?, ?, ?) ON CONFLICT (device_id) DO UPDATE SET \
         mode = excluded.mode, allowed_numbers = excluded.allowed_numbers, \
         default_region = excluded.default_region",
    )
    .bind(device)
    .bind(policy.mode.as_str())
    .bind(&numbers)
    .bind(&policy.default_region)
    .execute(&mut *tx)
    .await?;
    let command = if current != *policy && !has_pending_update(&mut tx, device).await? {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO commands (device_id, type, status, created_at) \
             VALUES (?, 'UPDATE_CALL_POLICY', 'pending', ?) RETURNING id",
        )
        .bind(device)
        .bind(now_ms())
        .fetch_one(&mut *tx)
        .await?;
        Some(id)
    } else {
        None
    };
    tx.commit().await?;
    Ok(Change::Stored(command))
}

async fn has_pending_update(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<bool, sqlx::Error> {
    let row: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM commands \
         WHERE device_id = ? AND type = 'UPDATE_CALL_POLICY' AND status = 'pending' LIMIT 1",
    )
    .bind(device)
    .fetch_optional(conn)
    .await?;
    Ok(row.is_some())
}

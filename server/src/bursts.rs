//! Anti-theft capture bursts on the device API (#155): `POST /bursts/{device}`
//! registers a burst with its fix, `PUT /bursts/{device}/{burst}/{file}`
//! adds one of its three files. Identity is checked first (ADR 0003); a
//! repeated request keeps the first values. Served on the device listener
//! only.

use std::fmt::Display;

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::Value;
use sqlx::{SqliteConnection, SqlitePool};

use crate::identity::{
    self, DeviceState, Identity, database_unavailable, now_ms, still_enrolled, unauthorized,
};
use crate::telemetry::batch::{self, Fix};

/// Largest registration body, in bytes: 64 KiB.
const REGISTER_LIMIT: usize = 64 * 1024;
/// Largest file, in bytes: 10 MiB.
const FILE_LIMIT: usize = 10 * 1024 * 1024;

/// The file names of a burst, in the order `files` lists them, with the
/// content type each one requires.
pub(crate) const FILES: [(&str, &str); 3] = [
    ("front_photo", "image/jpeg"),
    ("back_photo", "image/jpeg"),
    ("audio", "audio/mp4"),
];

/// The success body of both routes.
#[derive(Serialize)]
struct Status<'a> {
    id: &'a str,
    files: Vec<&'static str>,
}

/// A valid registration body.
struct Burst {
    id: String,
    ts: i64,
    fix: Fix,
}

/// Registers one burst. Identity is checked before the body is read.
pub async fn register(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let received_at = now_ms();
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let Ok(bytes) = axum::body::to_bytes(body, REGISTER_LIMIT).await else {
        return invalid("burst", "body is larger than 64 KiB");
    };
    let burst = match parse_register(&bytes) {
        Ok(burst) => burst,
        Err(problem) => return invalid("burst", problem),
    };
    match store_burst(&state.pool, &identity, &burst, received_at).await {
        Ok(Some(files)) => status(&burst.id, files),
        Ok(None) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

/// Uploads one file of a registered burst. Checks, in order: identity, the
/// file name and the burst (404), the content type (415), the body (413,
/// 400).
pub async fn upload(
    State(state): State<DeviceState>,
    path: Result<Path<(String, String, String)>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let received_at = now_ms();
    let (device, burst, file) = match path {
        Ok(Path((device, burst, file))) => (Ok(Path(device)), burst, file),
        Err(rejection) => (Err(rejection), String::new(), String::new()),
    };
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let Some(&(name, content_type)) = FILES.iter().find(|(name, _)| *name == file) else {
        return not_found();
    };
    match burst_exists(&state.pool, &identity.device, &burst).await {
        Ok(true) => {}
        Ok(false) => return not_found(),
        Err(_) => return database_unavailable(),
    }
    if !has_content_type(&headers, content_type) {
        return (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("unsupported media type: {name} must be {content_type}\n"),
        )
            .into_response();
    }
    let Ok(bytes) = axum::body::to_bytes(body, FILE_LIMIT).await else {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "invalid file: body is larger than 10 MiB\n",
        )
            .into_response();
    };
    if bytes.is_empty() {
        return invalid("file", "body is empty");
    }
    match store_file(&state.pool, &identity, &burst, name, &bytes, received_at).await {
        Ok(Stored::Files(files)) => status(&burst, files),
        Ok(Stored::NotEnrolled) => unauthorized(),
        Ok(Stored::NoBurst) => not_found(),
        Err(_) => database_unavailable(),
    }
}

/// Parses a registration body, checking `id`, `ts` and `fix` in this order
/// and naming the first problem. Unknown fields are never read.
fn parse_register(bytes: &[u8]) -> Result<Burst, String> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|_| "body is not valid JSON".to_owned())?;
    let Value::Object(body) = value else {
        return Err("body must be a JSON object".to_owned());
    };
    let field = |name: &str| body.get(name).ok_or_else(|| format!("{name} is missing"));
    let id = batch::client_id(field("id")?)
        .ok_or_else(|| format!("id {}", batch::ID_RULE))?
        .to_owned();
    let ts = batch::timestamp(field("ts")?).ok_or_else(|| format!("ts {}", batch::TS_RULE))?;
    let fix = batch::read_burst_fix(field("fix")?, "fix").map_err(|e| e.to_string())?;
    Ok(Burst { id, ts, fix })
}

/// Whether the request carries exactly one `Content-Type`, equal to `expected`.
fn has_content_type(headers: &HeaderMap, expected: &str) -> bool {
    let mut values = headers.get_all(header::CONTENT_TYPE).iter();
    matches!((values.next(), values.next()), (Some(value), None) if value == expected)
}

/// Stores the burst unless its id is already registered, and sets the last
/// contact, in one transaction. `None`, storing nothing, when the
/// fingerprint no longer matches; else the files already received.
async fn store_burst(
    pool: &SqlitePool,
    identity: &Identity,
    burst: &Burst,
    received_at: i64,
) -> Result<Option<Vec<&'static str>>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(None);
    }
    sqlx::query(
        "INSERT INTO bursts (device_id, id, ts, lat, lon, acc, fix_ts, prov, received_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (device_id, id) DO NOTHING",
    )
    .bind(&identity.device)
    .bind(&burst.id)
    .bind(burst.ts)
    .bind(burst.fix.lat)
    .bind(burst.fix.lon)
    .bind(burst.fix.acc)
    .bind(burst.fix.ts)
    .bind(burst.fix.prov.as_str())
    .bind(received_at)
    .execute(&mut *tx)
    .await?;
    touch(&mut tx, &identity.device, received_at).await?;
    let files = received_files(&mut tx, &identity.device, &burst.id).await?;
    tx.commit().await?;
    Ok(Some(files))
}

/// The outcome of storing a file.
enum Stored {
    Files(Vec<&'static str>),
    NotEnrolled,
    NoBurst,
}

/// Stores the file unless already received, and sets the last contact, in
/// one transaction that re-checks the enrolment and the burst.
async fn store_file(
    pool: &SqlitePool,
    identity: &Identity,
    burst: &str,
    name: &str,
    bytes: &[u8],
    received_at: i64,
) -> Result<Stored, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(Stored::NotEnrolled);
    }
    if !burst_exists_in(&mut tx, &identity.device, burst).await? {
        return Ok(Stored::NoBurst);
    }
    sqlx::query(
        "INSERT INTO burst_files (device_id, burst_id, name, content) VALUES (?, ?, ?, ?) \
         ON CONFLICT (device_id, burst_id, name) DO NOTHING",
    )
    .bind(&identity.device)
    .bind(burst)
    .bind(name)
    .bind(bytes)
    .execute(&mut *tx)
    .await?;
    touch(&mut tx, &identity.device, received_at).await?;
    let files = received_files(&mut tx, &identity.device, burst).await?;
    tx.commit().await?;
    Ok(Stored::Files(files))
}

async fn burst_exists(pool: &SqlitePool, device: &str, burst: &str) -> Result<bool, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    burst_exists_in(&mut conn, device, burst).await
}

async fn burst_exists_in(
    conn: &mut SqliteConnection,
    device: &str,
    burst: &str,
) -> Result<bool, sqlx::Error> {
    let row: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM bursts WHERE device_id = ? AND id = ?")
            .bind(device)
            .bind(burst)
            .fetch_optional(conn)
            .await?;
    Ok(row.is_some())
}

/// The last contact only moves forward, as in telemetry.
async fn touch(conn: &mut SqliteConnection, device: &str, at: i64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE devices SET last_contact = MAX(COALESCE(last_contact, 0), ?) WHERE id = ?")
        .bind(at)
        .bind(device)
        .execute(conn)
        .await?;
    Ok(())
}

/// The received files of the burst, in the fixed `FILES` order.
async fn received_files(
    conn: &mut SqliteConnection,
    device: &str,
    burst: &str,
) -> Result<Vec<&'static str>, sqlx::Error> {
    let names: Vec<String> =
        sqlx::query_scalar("SELECT name FROM burst_files WHERE device_id = ? AND burst_id = ?")
            .bind(device)
            .bind(burst)
            .fetch_all(conn)
            .await?;
    Ok(FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| names.iter().any(|stored| stored == name))
        .collect())
}

fn status(id: &str, files: Vec<&'static str>) -> Response {
    Json(Status { id, files }).into_response()
}

pub(crate) fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "not found\n").into_response()
}

fn invalid(what: &str, problem: impl Display) -> Response {
    (
        StatusCode::BAD_REQUEST,
        format!("invalid {what}: {problem}\n"),
    )
        .into_response()
}

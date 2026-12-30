//! Helpers of the anti-theft mode cases (#145): the fixed times, request
//! builders for the five panel routes and the device route, literal
//! activations without their `id`, and readers of the two new tables.
//!
//! The environment is `LockEnv`: both routers of one server on a temporary
//! database with a manual clock, `dev-a` enrolled with `FP_A` and `dev-b`
//! with `FP_B`.

use std::path::Path;

use atalaya_server::anti_theft;
use axum::http::Method;
use serde_json::{Value, json};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, Row, SqliteConnection};

use super::lock::LockEnv;
use super::{HEADER, Reply, request};

/// `T0` of the test cases, in Unix ms.
pub const T0: i64 = 1_700_000_000_000;
/// The duration of an activation, in ms.
pub const HOUR: i64 = 3_600_000;

/// The text of the `409` answers.
pub const NO_ACTIVE: &str = "no hay activación vigente";

/// Makes every insert of an anti-theft event fail: a fault injected in the
/// test database only.
pub const EVENT_FAULT: &str = "CREATE TRIGGER fail_event BEFORE INSERT ON anti_theft_events \
     BEGIN SELECT RAISE(ABORT, 'event fault'); END;";
/// Removes `EVENT_FAULT`.
pub const REMOVE_EVENT_FAULT: &str = "DROP TRIGGER fail_event;";

// ---------------------------------------------------------------------------
// Literals
// ---------------------------------------------------------------------------

/// `{"type":…,"by":…,"at":…}`.
pub fn event(kind: &str, by: &str, at: i64) -> Value {
    json!({ "type": kind, "by": by, "at": at })
}

/// A vigente activation, without its `id`.
pub fn open(started_at: i64, ends_at: i64, events: &[Value]) -> Value {
    json!({
        "started_at": started_at,
        "ends_at": ends_at,
        "ended_at": null,
        "end_reason": null,
        "events": events,
    })
}

/// A closed activation, without its `id`.
pub fn closed(
    started_at: i64,
    ends_at: i64,
    ended_at: i64,
    reason: &str,
    events: &[Value],
) -> Value {
    json!({
        "started_at": started_at,
        "ends_at": ends_at,
        "ended_at": ended_at,
        "end_reason": reason,
        "events": events,
    })
}

/// `activation` without its `id` key.
pub fn without_id(activation: &Value) -> Value {
    let mut activation = activation.clone();
    if let Some(object) = activation.as_object_mut() {
        object.remove("id");
    }
    activation
}

/// The `id` of an activation body, `None` when it is not an integer.
pub fn id_of(activation: &Value) -> Option<i64> {
    activation["id"].as_i64()
}

/// The activations of a history reply, in body order.
pub fn activations(history: &Reply) -> Vec<Value> {
    history.json()["activations"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The activations of a history reply without their ids.
pub fn activations_without_ids(history: &Reply) -> Vec<Value> {
    activations(history).iter().map(without_id).collect()
}

/// `{"active":…,"ends_at":…}`.
pub fn device_state(active: bool, ends_at: Option<i64>) -> Value {
    json!({ "active": active, "ends_at": ends_at })
}

/// The answer to a device without vigente activation.
pub fn inactive() -> Value {
    device_state(false, None)
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

fn panel_post(device: &str, action: &str) -> axum::http::Request<axum::body::Body> {
    request(
        Method::POST,
        &format!("/anti-theft/{device}/{action}"),
        &[],
        "",
    )
}

/// `GET /anti-theft-status/{device}` with the fingerprint, when given.
pub fn status_request(
    device: &str,
    fingerprint: Option<&str>,
) -> axum::http::Request<axum::body::Body> {
    let headers: Vec<(&str, &str)> = fingerprint.map(|fp| (HEADER, fp)).into_iter().collect();
    request(
        Method::GET,
        &format!("/anti-theft-status/{device}"),
        &headers,
        "",
    )
}

/// `POST /anti-theft/{device}/activate` on the panel.
pub async fn activate(env: &LockEnv, device: &str) -> Reply {
    env.panel(panel_post(device, "activate")).await
}

/// `POST /anti-theft/{device}/renew` on the panel.
pub async fn renew(env: &LockEnv, device: &str) -> Reply {
    env.panel(panel_post(device, "renew")).await
}

/// `POST /anti-theft/{device}/deactivate` on the panel.
pub async fn deactivate(env: &LockEnv, device: &str) -> Reply {
    env.panel(panel_post(device, "deactivate")).await
}

/// `GET /anti-theft/{device}` on the panel.
pub async fn current(env: &LockEnv, device: &str) -> Reply {
    env.panel(request(
        Method::GET,
        &format!("/anti-theft/{device}"),
        &[],
        "",
    ))
    .await
}

/// `GET /anti-theft/{device}/history` on the panel.
pub async fn history(env: &LockEnv, device: &str) -> Reply {
    env.panel(request(
        Method::GET,
        &format!("/anti-theft/{device}/history"),
        &[],
        "",
    ))
    .await
}

/// `GET /anti-theft-status/{device}` on the device API.
pub async fn status(env: &LockEnv, device: &str, fingerprint: Option<&str>) -> Reply {
    env.device_api(status_request(device, fingerprint)).await
}

/// Sets the clock to `now`.
pub fn at(env: &LockEnv, now: i64) {
    env.clock.set(now);
}

/// One expiry pass at the clock's "now"; its commands go to the command
/// connections of `env`.
pub async fn expire(env: &LockEnv) {
    anti_theft::tick(&env.db.pool, &env.clock, &env.routers.connections).await;
}

/// An activation that must be created (`201`); returns its body.
pub async fn activated(env: &LockEnv, device: &str) -> Value {
    let reply = activate(env, device).await;
    assert_eq!(
        reply.status.as_u16(),
        201,
        "activate {device} must create: {}",
        reply.text()
    );
    reply.json()
}

/// An action that must succeed (`200`); returns its body.
pub async fn ok(reply: Reply) -> Value {
    assert_eq!(reply.status.as_u16(), 200, "must succeed: {}", reply.text());
    reply.json()
}

// ---------------------------------------------------------------------------
// The stored rows
// ---------------------------------------------------------------------------

/// A row of `anti_theft_activations`, without its device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivationRow {
    pub id: i64,
    pub started_at: i64,
    pub ends_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub end_reason: Option<String>,
}

async fn connect(path: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new().filename(path);
    SqliteConnection::connect_with(&options)
        .await
        .expect("the database file opens")
}

/// The stored activations of `device`, by id.
pub async fn stored_activations(path: &Path, device: &str) -> Vec<ActivationRow> {
    let mut connection = connect(path).await;
    let rows = sqlx::query(
        "SELECT id, started_at, ends_at, ended_at, end_reason FROM anti_theft_activations \
         WHERE device_id = ? ORDER BY id",
    )
    .bind(device)
    .fetch_all(&mut connection)
    .await
    .expect("the activations table can be read");
    connection.close().await.unwrap();
    rows.iter()
        .map(|row| ActivationRow {
            id: row.get("id"),
            started_at: row.get("started_at"),
            ends_at: row.get("ends_at"),
            ended_at: row.get("ended_at"),
            end_reason: row.get("end_reason"),
        })
        .collect()
}

/// The stored events of `device` as `(type, by, at)`, by activation then
/// insertion.
pub async fn stored_events(path: &Path, device: &str) -> Vec<(String, String, i64)> {
    let mut connection = connect(path).await;
    let rows = sqlx::query(
        "SELECT e.type, e.by, e.at FROM anti_theft_events e \
         JOIN anti_theft_activations a ON a.id = e.activation_id \
         WHERE a.device_id = ? ORDER BY a.id, e.id",
    )
    .bind(device)
    .fetch_all(&mut connection)
    .await
    .expect("the events table can be read");
    connection.close().await.unwrap();
    rows.iter()
        .map(|row| (row.get("type"), row.get("by"), row.get("at")))
        .collect()
}

/// `(type, by, at)` literal for the comparisons with `stored_events`.
pub fn row(kind: &str, by: &str, at: i64) -> (String, String, i64) {
    (kind.to_string(), by.to_string(), at)
}

/// The number of activations and of events of every device.
pub async fn counts(path: &Path) -> (i64, i64) {
    let mut connection = connect(path).await;
    let activations = sqlx::query_scalar("SELECT COUNT(*) FROM anti_theft_activations")
        .fetch_one(&mut connection)
        .await
        .expect("the activations table can be read");
    let events = sqlx::query_scalar("SELECT COUNT(*) FROM anti_theft_events")
        .fetch_one(&mut connection)
        .await
        .expect("the events table can be read");
    connection.close().await.unwrap();
    (activations, events)
}

/// The number of activations and events that belong to `device`.
pub async fn counts_of(path: &Path, device: &str) -> (usize, usize) {
    (
        stored_activations(path, device).await.len(),
        stored_events(path, device).await.len(),
    )
}

/// Inserts an unclosed activation of `device` with its `ACTIVATED` event
/// directly in the database file, for a server process that reads the wall
/// clock.
pub async fn seed_activation(path: &Path, device: &str, started_at: i64, ends_at: i64) {
    let mut connection = connect(path).await;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO anti_theft_activations (device_id, started_at, ends_at) \
         VALUES (?, ?, ?) RETURNING id",
    )
    .bind(device)
    .bind(started_at)
    .bind(ends_at)
    .fetch_one(&mut connection)
    .await
    .expect("the activation row is inserted");
    sqlx::query(
        "INSERT INTO anti_theft_events (activation_id, type, by, at) \
         VALUES (?, 'ACTIVATED', 'panel', ?)",
    )
    .bind(id)
    .bind(started_at)
    .execute(&mut connection)
    .await
    .expect("the event row is inserted");
    connection.close().await.unwrap();
}

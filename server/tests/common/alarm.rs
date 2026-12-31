//! Helpers of the anti-theft alarm cases (#259, server part of #199): the
//! fixed texts of the contract, request builders for the four panel routes
//! (`/anti-theft/{device}/alarm/sound`, `…/alarm/stop`, `…/alarm`,
//! `…/alarms`) and the device report route
//! (`/anti-theft-alarm/{device}/reports`), the simulated device (delivery and
//! ack of `SOUND_ALARM` / `STOP_ALARM`), and the faults injected in the test
//! database.
//!
//! The environment is `LockEnv`: both routers of one server on a temporary
//! database with a manual clock, `dev-a` enrolled with `FP_A` and `dev-b`
//! with `FP_B`. Every value is fake.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};

use super::anti_theft::{T0, activated, at};
use super::lock::{DEV_A, DEV_B, LockEnv, commands_of};
use super::{CommandRow, FP_A, FP_B, HEADER, Reply, request};

/// The two command types of this change.
pub const SOUND: &str = "SOUND_ALARM";
pub const STOP: &str = "STOP_ALARM";

/// 15 minutes in ms: the order expiry and the siren duration.
pub const Q: i64 = 900_000;
/// One minute in ms.
pub const MIN: i64 = 60_000;

/// The exact bodies of the contract.
pub const NOT_ACTIVE: &str = "el modo antirrobo no está activo\n";
pub const NOTHING_TO_STOP: &str = "no hay alarma que parar\n";
pub const INVALID_REPORT: &str = "invalid report\n";
pub const ALARM_NOT_FOUND: &str = "alarm not found\n";
pub const STATUS_CONFLICT: &str = "status conflict\n";
pub const DEVICE_NOT_FOUND: &str = "device not found\n";
pub const UNAVAILABLE: &str = "database unavailable\n";

/// The keys of the alarm object, in the contract's order.
pub const KEYS: [&str; 11] = [
    "id",
    "activation_id",
    "status",
    "requested_by",
    "requested_at",
    "started_at",
    "ends_at",
    "ended_at",
    "stop_reason",
    "stop_request",
    "pin_failures",
];

/// Makes every insert of a `SOUND_ALARM` fail.
pub const SOUND_FAULT: &str = "CREATE TRIGGER fail_sound BEFORE INSERT ON commands \
     WHEN NEW.type = 'SOUND_ALARM' BEGIN SELECT RAISE(ABORT, 'sound fault'); END;";
pub const REMOVE_SOUND_FAULT: &str = "DROP TRIGGER fail_sound;";

/// Makes every insert of a `STOP_ALARM` fail.
pub const STOP_FAULT: &str = "CREATE TRIGGER fail_stop BEFORE INSERT ON commands \
     WHEN NEW.type = 'STOP_ALARM' BEGIN SELECT RAISE(ABORT, 'stop fault'); END;";
pub const REMOVE_STOP_FAULT: &str = "DROP TRIGGER fail_stop;";

/// Makes every update of an alarm fail.
pub const ALARM_UPDATE_FAULT: &str = "CREATE TRIGGER fail_alarm BEFORE UPDATE ON \
     anti_theft_alarms BEGIN SELECT RAISE(ABORT, 'alarm fault'); END;";
pub const REMOVE_ALARM_UPDATE_FAULT: &str = "DROP TRIGGER fail_alarm;";

/// Makes every insert of a PIN failure fail.
pub const PIN_FAULT: &str = "CREATE TRIGGER fail_pin BEFORE INSERT ON \
     anti_theft_alarm_pin_failures BEGIN SELECT RAISE(ABORT, 'pin fault'); END;";
pub const REMOVE_PIN_FAULT: &str = "DROP TRIGGER fail_pin;";

/// The fingerprint `LockEnv` enrols `device` with.
pub fn fp(device: &str) -> &'static str {
    if device == DEV_B { FP_B } else { FP_A }
}

// ---------------------------------------------------------------------------
// Literals
// ---------------------------------------------------------------------------

/// The keys of a JSON object in body order.
pub fn keys_in_order(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default()
}

/// The keys of the raw text of a JSON object, in the order they are written
/// (serde_json's `Value` may sort them).
pub fn raw_keys(text: &str) -> Vec<String> {
    let value: serde_json::Map<String, Value> = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let mut found: Vec<(usize, String)> = value
        .keys()
        .filter_map(|key| {
            text.find(&format!("\"{key}\":"))
                .map(|at| (at, key.clone()))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, key)| key).collect()
}

/// The raw text of each object of the `commands` array of a query body, in
/// body order, so that `raw_keys` can read the written key order.
pub fn raw_commands(text: &str) -> Vec<String> {
    let Some(start) = text.find("\"commands\"") else {
        return Vec::new();
    };
    let mut objects = Vec::new();
    let mut depth = 0usize;
    let mut begin = None;
    for (at, byte) in text.bytes().enumerate().skip(start) {
        match byte {
            b'{' => {
                if depth == 0 {
                    begin = Some(at);
                }
                depth += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0
                    && let Some(from) = begin.take()
                {
                    objects.push(text[from..=at].to_string());
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
    }
    objects
}

/// The raw text of each delivered command of `kind` of `device`.
pub async fn delivered_raw(env: &LockEnv, device: &str, kind: &str) -> Vec<String> {
    let text = env.commands(device, fp(device)).await.text();
    raw_commands(&text)
        .into_iter()
        .filter(|object| object.contains(&format!("\"type\":\"{kind}\"")))
        .collect()
}

/// The command keys of the contract, in order.
pub const COMMAND_KEYS: [&str; 5] = ["id", "type", "alarm_id", "status", "created_at"];

/// `{"by":…,"at":…,"status":…}`.
pub fn stop_request(by: &str, at: i64, status: &str) -> Value {
    json!({ "by": by, "at": at, "status": status })
}

/// `[{"at":…},…]`.
pub fn pin_failures(list: &[i64]) -> Value {
    Value::Array(list.iter().map(|at| json!({ "at": at })).collect())
}

/// `{"type":"STOPPED","alarm_id":…,"reason":…}` as text.
pub fn stopped_body(alarm_id: i64, reason: &str) -> String {
    json!({ "type": "STOPPED", "alarm_id": alarm_id, "reason": reason }).to_string()
}

/// `{"type":"PIN_FAILED","alarm_id":…,"at":…}` as text.
pub fn pin_body(alarm_id: i64, at: i64) -> String {
    json!({ "type": "PIN_FAILED", "alarm_id": alarm_id, "at": at }).to_string()
}

/// `{"alarm_id":…,"status":…}`.
pub fn report_answer(alarm_id: i64, status: &str) -> Value {
    json!({ "alarm_id": alarm_id, "status": status })
}

/// The `id` of an alarm object, `0` when it has none.
pub fn alarm_id(alarm: &Value) -> i64 {
    alarm["id"].as_i64().unwrap_or_default()
}

/// `(status code, body text)` of a reply.
pub fn status_text(reply: &Reply) -> (StatusCode, String) {
    (reply.status, reply.text())
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

/// `POST /anti-theft/{device}/alarm/{action}` with no header and no body.
pub fn alarm_post(device: &str, action: &str) -> Request<Body> {
    request(
        Method::POST,
        &format!("/anti-theft/{device}/alarm/{action}"),
        &[],
        "",
    )
}

/// `GET /anti-theft/{device}/alarm` with no header.
pub fn alarm_get(device: &str) -> Request<Body> {
    request(Method::GET, &format!("/anti-theft/{device}/alarm"), &[], "")
}

/// `GET /anti-theft/{device}/alarms` with no header.
pub fn alarms_get(device: &str) -> Request<Body> {
    request(
        Method::GET,
        &format!("/anti-theft/{device}/alarms"),
        &[],
        "",
    )
}

/// The four panel requests of `device`, freshly built, with their names.
pub fn panel_requests(device: &str) -> Vec<(&'static str, Request<Body>)> {
    vec![
        ("sound", alarm_post(device, "sound")),
        ("stop", alarm_post(device, "stop")),
        ("alarm", alarm_get(device)),
        ("alarms", alarms_get(device)),
    ]
}

/// `POST /anti-theft-alarm/{device}/reports` as JSON with the fingerprint,
/// when given.
pub fn report_request(device: &str, fingerprint: Option<&str>, body: &str) -> Request<Body> {
    let mut headers = vec![("content-type", "application/json")];
    headers.extend(fingerprint.map(|fp| (HEADER, fp)));
    request(
        Method::POST,
        &format!("/anti-theft-alarm/{device}/reports"),
        &headers,
        body,
    )
}

/// Panel sound.
pub async fn sound(env: &LockEnv, device: &str) -> Reply {
    env.panel(alarm_post(device, "sound")).await
}

/// Panel stop.
pub async fn stop(env: &LockEnv, device: &str) -> Reply {
    env.panel(alarm_post(device, "stop")).await
}

/// Panel `GET …/alarm`.
pub async fn alarm(env: &LockEnv, device: &str) -> Reply {
    env.panel(alarm_get(device)).await
}

/// Panel `GET …/alarms`.
pub async fn alarms(env: &LockEnv, device: &str) -> Reply {
    env.panel(alarms_get(device)).await
}

/// The `alarm` value of the panel's `GET …/alarm`.
pub async fn current_alarm(env: &LockEnv, device: &str) -> Value {
    alarm(env, device).await.json()["alarm"].clone()
}

/// The `alarms` array of the panel's `GET …/alarms`.
pub async fn listed(env: &LockEnv, device: &str) -> Vec<Value> {
    alarms(env, device).await.json()["alarms"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The alarm with `id` as `GET …/alarms` lists it; `null` when absent.
pub async fn listed_alarm(env: &LockEnv, device: &str, id: i64) -> Value {
    listed(env, device)
        .await
        .into_iter()
        .find(|alarm| alarm["id"] == id)
        .unwrap_or(Value::Null)
}

/// A device report on the device API.
pub async fn report(env: &LockEnv, device: &str, fingerprint: Option<&str>, body: &str) -> Reply {
    env.device_api(report_request(device, fingerprint, body))
        .await
}

// ---------------------------------------------------------------------------
// The simulated device
// ---------------------------------------------------------------------------

/// The `SOUND_ALARM` and `STOP_ALARM` rows of `device`, by id, read
/// without delivering them.
pub async fn alarm_commands(env: &LockEnv, device: &str) -> Vec<CommandRow> {
    env.db
        .commands(device)
        .await
        .into_iter()
        .filter(|command| command.kind == SOUND || command.kind == STOP)
        .collect()
}

/// The rows of `kind` of `device`.
pub async fn rows_of(env: &LockEnv, device: &str, kind: &str) -> Vec<CommandRow> {
    env.db
        .commands(device)
        .await
        .into_iter()
        .filter(|command| command.kind == kind)
        .collect()
}

/// `GET /commands/{device}` with the device's fingerprint; the commands of
/// `kind` it delivered.
pub async fn delivered(env: &LockEnv, device: &str, kind: &str) -> Vec<Value> {
    commands_of(&env.commands(device, fp(device)).await)
        .into_iter()
        .filter(|command| command["type"] == kind)
        .collect()
}

/// Delivers the commands of `device` and returns the id of the one of
/// `kind`; fails when none is delivered.
pub async fn deliver(env: &LockEnv, device: &str, kind: &str) -> i64 {
    let commands = delivered(env, device, kind).await;
    commands
        .first()
        .and_then(|command| command["id"].as_i64())
        .unwrap_or_else(|| panic!("a {kind} of {device} is delivered"))
}

/// Acks command `id` of `device` over HTTP.
pub async fn ack(env: &LockEnv, device: &str, id: i64, status: &str) -> Reply {
    env.ack(device, fp(device), id, status).await
}

/// `LockEnv` at `T0` with `dev-a` activated at `T0`; the activation id.
pub async fn active_env() -> (LockEnv, i64) {
    let env = LockEnv::new(T0).await;
    let activation = activated(&env, DEV_A).await;
    let id = activation["id"].as_i64().expect("an activation id");
    (env, id)
}

/// A sound at `now` that must create (`201`); returns the alarm.
pub async fn sounded(env: &LockEnv, device: &str, now: i64) -> Value {
    at(env, now);
    let reply = sound(env, device).await;
    assert_eq!(
        reply.status,
        StatusCode::CREATED,
        "sound {device} must create: {}",
        reply.text()
    );
    reply.json()
}

/// A sound at `now`, delivered at `now` and acked `ok` at `acked`; returns
/// the alarm id and the `SOUND_ALARM` id.
pub async fn ringing(env: &LockEnv, device: &str, now: i64, acked: i64) -> (i64, i64) {
    let alarm = sounded(env, device, now).await;
    let command = deliver(env, device, SOUND).await;
    at(env, acked);
    let reply = ack(env, device, command, "ok").await;
    assert_eq!(
        reply.status,
        StatusCode::OK,
        "the sound ack is applied: {}",
        reply.text()
    );
    (alarm_id(&alarm), command)
}

/// A stop that must succeed (`200`); returns the alarm.
pub async fn stopped(env: &LockEnv, device: &str, now: i64) -> Value {
    at(env, now);
    let reply = stop(env, device).await;
    assert_eq!(
        reply.status,
        StatusCode::OK,
        "stop {device} must succeed: {}",
        reply.text()
    );
    reply.json()
}

/// `(status, stop_reason, ended_at)` of the stored alarm `id`, read from
/// the database file. Only for the cases that must prove an effect happened
/// with no request at all (a request would itself run the expiry).
pub async fn stored_alarm(
    path: &std::path::Path,
    id: i64,
) -> Option<(String, Option<String>, Option<i64>)> {
    use sqlx::{Connection, Row};
    let options = sqlx::sqlite::SqliteConnectOptions::new().filename(path);
    let mut connection = sqlx::SqliteConnection::connect_with(&options)
        .await
        .expect("the database file opens");
    let row =
        sqlx::query("SELECT status, stop_reason, ended_at FROM anti_theft_alarms WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut connection)
            .await
            .ok()
            .flatten();
    connection.close().await.unwrap();
    row.map(|row| {
        (
            row.get("status"),
            row.get("stop_reason"),
            row.get("ended_at"),
        )
    })
}

/// Receives frames on `client` for up to one second and returns the first
/// command of `kind`; other commands (the anti-theft notices) are skipped.
pub async fn recv_kind(client: &mut super::ws::WsClient, kind: &str) -> Option<Value> {
    let deadline = std::time::Instant::now() + super::SECOND;
    loop {
        let wait = deadline.saturating_duration_since(std::time::Instant::now());
        let command = client.recv_command(wait).await?;
        if command["type"] == kind {
            return Some(command);
        }
    }
}

/// Both device ids of `LockEnv`.
pub const DEVICES: [&str; 2] = [DEV_A, DEV_B];

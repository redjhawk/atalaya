//! Helpers of the device information cases (#263, server part of #204):
//! the example reply, request builders for the three panel routes and the
//! device reply route, the simulated device (delivery, ack, reply), readers
//! of the `REQUEST_DEVICE_INFO` commands, and the faults injected in the
//! test database.
//!
//! Every value is an obvious example: IMEI `000000000000000`, ICCID
//! `8900000000000000000`, number `+15555550101`, operator `Operador de
//! ejemplo`. The environment is `LockEnv`: both routers of one server,
//! manual clock, `dev-a` with `FP_A` and `dev-b` with `FP_B`.

use std::path::Path;
use std::time::Instant;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use super::lock::{LockEnv, commands_of};
use super::ws::{Event, WsClient};
use super::{CommandRow, HEADER, Reply, request};

/// The command type of this change.
pub const INFO: &str = "REQUEST_DEVICE_INFO";

/// The `409` text of a panel request without a vigente activation.
pub const NOT_ACTIVE: &str = "el modo antirrobo no está activo\n";
/// The `400` text of an invalid reply.
pub const INVALID: &str = "invalid reply\n";
/// The `404` text of an unknown or foreign request.
pub const NOT_FOUND: &str = "request not found\n";
/// The `409` text of a reply to a request in `error`.
pub const CONFLICT: &str = "status conflict\n";
/// The `503` text.
pub const UNAVAILABLE: &str = "database unavailable\n";

/// The example IMEI.
pub const IMEI: &str = "000000000000000";
/// The example ICCID.
pub const ICCID: &str = "8900000000000000000";
/// The example number.
pub const NUMBER: &str = "+15555550101";
/// The example operator.
pub const OPERATOR: &str = "Operador de ejemplo";

/// Makes every insert of a request fail.
pub const REQUEST_FAULT: &str = "CREATE TRIGGER fail_info_request BEFORE INSERT ON \
     device_info_requests BEGIN SELECT RAISE(ABORT, 'request fault'); END;";
/// Removes `REQUEST_FAULT`.
pub const REMOVE_REQUEST_FAULT: &str = "DROP TRIGGER fail_info_request;";

/// Makes every insert of a `REQUEST_DEVICE_INFO` command fail.
pub const COMMAND_FAULT: &str = "CREATE TRIGGER fail_info_command BEFORE INSERT ON commands \
     WHEN NEW.type = 'REQUEST_DEVICE_INFO' BEGIN SELECT RAISE(ABORT, 'command fault'); END;";
/// Removes `COMMAND_FAULT`.
pub const REMOVE_COMMAND_FAULT: &str = "DROP TRIGGER fail_info_command;";

/// Makes every insert of a reply fail.
pub const REPLY_FAULT: &str = "CREATE TRIGGER fail_info_reply BEFORE INSERT ON \
     device_info_replies BEGIN SELECT RAISE(ABORT, 'reply fault'); END;";
/// Removes `REPLY_FAULT`.
pub const REMOVE_REPLY_FAULT: &str = "DROP TRIGGER fail_info_reply;";

/// Makes every change of a request to `answered` fail.
pub const ANSWER_FAULT: &str = "CREATE TRIGGER fail_info_answer BEFORE UPDATE ON \
     device_info_requests WHEN NEW.status = 'answered' \
     BEGIN SELECT RAISE(ABORT, 'answer fault'); END;";
/// Removes `ANSWER_FAULT`.
pub const REMOVE_ANSWER_FAULT: &str = "DROP TRIGGER fail_info_answer;";

/// Makes every change of a request to `error` fail.
pub const ERROR_FAULT: &str = "CREATE TRIGGER fail_info_error BEFORE UPDATE ON \
     device_info_requests WHEN NEW.status = 'error' \
     BEGIN SELECT RAISE(ABORT, 'error fault'); END;";
/// Removes `ERROR_FAULT`.
pub const REMOVE_ERROR_FAULT: &str = "DROP TRIGGER fail_info_error;";

/// Makes every change of a command to `error` fail.
pub const COMMAND_ERROR_FAULT: &str = "CREATE TRIGGER fail_command_error BEFORE UPDATE OF \
     status ON commands WHEN NEW.status = 'error' \
     BEGIN SELECT RAISE(ABORT, 'ack fault'); END;";
/// Removes `COMMAND_ERROR_FAULT`.
pub const REMOVE_COMMAND_ERROR_FAULT: &str = "DROP TRIGGER fail_command_error;";

// ---------------------------------------------------------------------------
// Literals
// ---------------------------------------------------------------------------

/// The full example reply of the contract for `request_id`.
pub fn full(request_id: i64) -> Value {
    json!({
        "request_id": request_id,
        "battery": {"level": 57, "charging": true},
        "network": {"type": "mobile", "generation": "4G"},
        "operator": OPERATOR,
        "sim": {"inserted": true, "iccid": ICCID, "number": NUMBER},
        "imei": IMEI,
    })
}

/// `{"request_id": …}`.
pub fn bare(request_id: i64) -> Value {
    json!({ "request_id": request_id })
}

/// The data of the full example as the stored reply shows it.
pub fn full_data() -> Value {
    json!({
        "battery": {"level": 57, "charging": true},
        "network": {"type": "mobile", "generation": "4G"},
        "operator": OPERATOR,
        "sim": {"inserted": true, "iccid": ICCID, "number": NUMBER},
        "imei": IMEI,
    })
}

/// The data of a reply that gave nothing.
pub fn null_data() -> Value {
    json!({
        "battery": {"level": null, "charging": null},
        "network": {"type": null, "generation": null},
        "operator": null,
        "sim": {"inserted": null, "iccid": null, "number": null},
        "imei": null,
    })
}

/// A stored reply as a literal: its identity fields and `data`.
pub fn stored(
    id: i64,
    request_id: i64,
    activation_id: Option<i64>,
    at: i64,
    data: &Value,
) -> Value {
    let mut reply = json!({
        "id": id,
        "request_id": request_id,
        "activation_id": activation_id,
        "received_at": at,
    });
    for (key, value) in data.as_object().expect("the data is an object") {
        reply[key] = value.clone();
    }
    reply
}

/// A request as a literal.
pub fn request_value(id: i64, status: &str, by: &str, at: i64, ended_at: Option<i64>) -> Value {
    json!({
        "id": id,
        "status": status,
        "requested_by": by,
        "requested_at": at,
        "ended_at": ended_at,
    })
}

/// `value` without its `id` key.
pub fn no_id(value: &Value) -> Value {
    let mut value = value.clone();
    if let Some(object) = value.as_object_mut() {
        object.remove("id");
    }
    value
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

/// `POST /anti-theft/{device}/device-info/request` with `headers` and `body`.
pub fn ask_request(device: &str, headers: &[(&str, &str)], body: &str) -> Request<Body> {
    request(
        Method::POST,
        &format!("/anti-theft/{device}/device-info/request"),
        headers,
        body,
    )
}

/// `GET /anti-theft/{device}/device-info` with `headers`.
pub fn info_request(device: &str, headers: &[(&str, &str)]) -> Request<Body> {
    request(
        Method::GET,
        &format!("/anti-theft/{device}/device-info"),
        headers,
        "",
    )
}

/// `GET /anti-theft/{device}/device-info/replies` with `headers`.
pub fn replies_request(device: &str, headers: &[(&str, &str)]) -> Request<Body> {
    request(
        Method::GET,
        &format!("/anti-theft/{device}/device-info/replies"),
        headers,
        "",
    )
}

/// `POST /device-info/{device}/replies` as JSON with the fingerprint, when
/// given.
pub fn reply_request(device: &str, fingerprint: Option<&str>, body: &str) -> Request<Body> {
    let mut headers = vec![("content-type", "application/json")];
    headers.extend(fingerprint.map(|fp| (HEADER, fp)));
    request(
        Method::POST,
        &format!("/device-info/{device}/replies"),
        &headers,
        body,
    )
}

/// The panel's «Pedir información» for `device`, with no header and no body.
pub async fn ask(env: &LockEnv, device: &str) -> Reply {
    env.panel(ask_request(device, &[], "")).await
}

/// A panel request that must create a new request (`201`); its body.
pub async fn asked(env: &LockEnv, device: &str) -> Value {
    let reply = ask(env, device).await;
    assert_eq!(
        reply.status,
        StatusCode::CREATED,
        "the request for {device} must be created: {}",
        reply.text()
    );
    reply.json()
}

/// The panel's `GET …/device-info` reply.
pub async fn info_reply(env: &LockEnv, device: &str) -> Reply {
    env.panel(info_request(device, &[])).await
}

/// The body of the panel's `GET …/device-info`.
pub async fn info(env: &LockEnv, device: &str) -> Value {
    info_reply(env, device).await.json()
}

/// The current request of `device`, `null` when none.
pub async fn current_request(env: &LockEnv, device: &str) -> Value {
    info(env, device).await["request"].clone()
}

/// The id of the current request of `device`; `0` when none.
pub async fn current_id(env: &LockEnv, device: &str) -> i64 {
    current_request(env, device).await["id"]
        .as_i64()
        .unwrap_or_default()
}

/// The last reply of `device`, `null` when none.
pub async fn last_reply(env: &LockEnv, device: &str) -> Value {
    info(env, device).await["reply"].clone()
}

/// The panel's `GET …/device-info/replies` reply.
pub async fn replies_reply(env: &LockEnv, device: &str) -> Reply {
    env.panel(replies_request(device, &[])).await
}

/// The `replies` array of `device`.
pub async fn replies(env: &LockEnv, device: &str) -> Vec<Value> {
    replies_reply(env, device).await.json()["replies"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The device's reply with `body` as text.
pub async fn post_reply(
    env: &LockEnv,
    device: &str,
    fingerprint: Option<&str>,
    body: &str,
) -> Reply {
    env.device_api(reply_request(device, fingerprint, body))
        .await
}

/// The device's reply with a JSON value and `fingerprint`.
pub async fn send_reply(env: &LockEnv, device: &str, fingerprint: &str, body: &Value) -> Reply {
    post_reply(env, device, Some(fingerprint), &body.to_string()).await
}

/// A device reply that must be stored (`201`); its body.
pub async fn answered(env: &LockEnv, device: &str, fingerprint: &str, body: &Value) -> Value {
    let reply = send_reply(env, device, fingerprint, body).await;
    assert_eq!(
        reply.status,
        StatusCode::CREATED,
        "the reply {body} must be stored: {}",
        reply.text()
    );
    reply.json()
}

/// Answers the current pending request of `device` with the full example;
/// returns the stored reply.
pub async fn answer_current(env: &LockEnv, device: &str, fingerprint: &str) -> Value {
    let id = current_id(env, device).await;
    answered(env, device, fingerprint, &full(id)).await
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// The `REQUEST_DEVICE_INFO` of `device`, by id, in any status, read without
/// delivering them.
pub async fn info_commands(env: &LockEnv, device: &str) -> Vec<CommandRow> {
    env.db
        .commands(device)
        .await
        .into_iter()
        .filter(|command| command.kind == INFO)
        .collect()
}

/// The number of `REQUEST_DEVICE_INFO` of `device`.
pub async fn info_count(env: &LockEnv, device: &str) -> usize {
    info_commands(env, device).await.len()
}

/// The `REQUEST_DEVICE_INFO` among the commands of a query body.
pub fn infos_of(reply: &Reply) -> Vec<Value> {
    commands_of(reply)
        .into_iter()
        .filter(|command| command["type"] == INFO)
        .collect()
}

/// Delivers every pending command of `device` over HTTP; returns the
/// `REQUEST_DEVICE_INFO` among them.
pub async fn deliver_infos(env: &LockEnv, device: &str, fingerprint: &str) -> Vec<Value> {
    infos_of(&env.commands(device, fingerprint).await)
}

/// Delivers the pending commands of `device` and returns the id of the only
/// `REQUEST_DEVICE_INFO` delivered; fails unless there is exactly one.
pub async fn deliver_info(env: &LockEnv, device: &str, fingerprint: &str) -> i64 {
    let infos = deliver_infos(env, device, fingerprint).await;
    assert_eq!(infos.len(), 1, "exactly one info command: {infos:?}");
    infos[0]["id"].as_i64().unwrap_or_default()
}

/// Delivers the current request's command and acks it `error`, so that the
/// request ends in `error`; fails unless the ack answers `200`.
pub async fn fail_current(env: &LockEnv, device: &str, fingerprint: &str) {
    let id = deliver_info(env, device, fingerprint).await;
    let acked = env.ack(device, fingerprint, id, "error").await;
    assert_eq!(
        acked.status,
        StatusCode::OK,
        "the error ack must apply: {}",
        acked.text()
    );
}

/// The next `REQUEST_DEVICE_INFO` on `client` within one second, other
/// commands skipped.
pub async fn recv_info(client: &mut WsClient) -> Option<Value> {
    recv_info_text(client)
        .await
        .and_then(|text| serde_json::from_str(&text).ok())
}

/// The text of the next `REQUEST_DEVICE_INFO` on `client` within one second.
pub async fn recv_info_text(client: &mut WsClient) -> Option<String> {
    let deadline = Instant::now() + super::SECOND;
    loop {
        let wait = deadline.saturating_duration_since(Instant::now());
        match client.next_message(wait).await {
            Event::Ping => continue,
            Event::Text(text) => {
                let command: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                if command["type"] == INFO {
                    return Some(text);
                }
            }
            _ => return None,
        }
    }
}

// ---------------------------------------------------------------------------
// Seeds for the contract examples
// ---------------------------------------------------------------------------

async fn connect(path: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new().filename(path);
    SqliteConnection::connect_with(&options)
        .await
        .expect("the database file opens")
}

/// Sets the AUTOINCREMENT sequence of `table` so that its next id is
/// `next`.
pub async fn next_id(path: &Path, table: &str, next: i64) {
    let mut connection = connect(path).await;
    sqlx::query("DELETE FROM sqlite_sequence WHERE name = ?")
        .bind(table)
        .execute(&mut connection)
        .await
        .expect("the sequence can be cleared");
    sqlx::query("INSERT INTO sqlite_sequence (name, seq) VALUES (?, ?)")
        .bind(table)
        .bind(next - 1)
        .execute(&mut connection)
        .await
        .expect("the sequence is set");
    connection.close().await.unwrap();
}

/// Inserts a vigente activation with a given `id` and its `ACTIVATED` event.
pub async fn seed_activation_id(path: &Path, id: i64, device: &str, started_at: i64, ends_at: i64) {
    let mut connection = connect(path).await;
    sqlx::query(
        "INSERT INTO anti_theft_activations (id, device_id, started_at, ends_at) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(id)
    .bind(device)
    .bind(started_at)
    .bind(ends_at)
    .execute(&mut connection)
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

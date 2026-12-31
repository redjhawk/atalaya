//! Helpers of the anti-theft alert cases (#242, server part of #151): the
//! example alert numbers, request builders for the panel routes
//! (`/anti-theft/{device}/alert-numbers`, `/anti-theft/{device}/alerts`) and
//! the device routes (`/anti-theft-alerts/{device}`, `…/results`), literal
//! recipients and statuses, and the faults injected in the test database.
//!
//! Every number is an obvious example (`+34600000000`, `+33600000000`,
//! `+34611111111`, …). The environment is `LockEnv`: both routers of one
//! server, manual clock, `dev-a` with `FP_A` and `dev-b` with `FP_B`.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};

use super::lock::{LockEnv, commands_of};
use super::{CommandRow, HEADER, Reply, request};

/// The command type of this change.
pub const RELOAD: &str = "RELOAD_ANTI_THEFT";

/// `Ejemplo A`, Spanish.
pub const A: (&str, &str) = ("Ejemplo A", "+34600000000");
/// `Ejemplo B`, French.
pub const B: (&str, &str) = ("Ejemplo B", "+33600000000");
/// `Ejemplo C`, Spanish.
pub const C: (&str, &str) = ("Ejemplo C", "+34700000000");
/// `Ejemplo D`, Spanish.
pub const D4: (&str, &str) = ("Ejemplo D", "+34800000000");
/// `Ejemplo E`, Spanish.
pub const E5: (&str, &str) = ("Ejemplo E", "+34900000000");
/// `Ejemplo F`, French.
pub const F6: (&str, &str) = ("Ejemplo F", "+33700000000");
/// `Ejemplo Z`: a number outside the recipients.
pub const Z: (&str, &str) = ("Ejemplo Z", "+34611111111");

/// Makes every insert of an alert number fail.
pub const NUMBERS_FAULT: &str = "CREATE TRIGGER fail_numbers BEFORE INSERT ON \
     anti_theft_alert_numbers BEGIN SELECT RAISE(ABORT, 'numbers fault'); END;";
/// Removes `NUMBERS_FAULT`.
pub const REMOVE_NUMBERS_FAULT: &str = "DROP TRIGGER fail_numbers;";

/// Makes every update of a recipient fail.
pub const RESULT_FAULT: &str = "CREATE TRIGGER fail_result BEFORE UPDATE ON \
     anti_theft_event_recipients BEGIN SELECT RAISE(ABORT, 'result fault'); END;";
/// Removes `RESULT_FAULT`.
pub const REMOVE_RESULT_FAULT: &str = "DROP TRIGGER fail_result;";

// ---------------------------------------------------------------------------
// Literals
// ---------------------------------------------------------------------------

/// `{"name":…,"number":…}`.
pub fn number(entry: (&str, &str)) -> Value {
    json!({ "name": entry.0, "number": entry.1 })
}

/// `{"numbers":[…]}` as a value.
pub fn numbers(list: &[(&str, &str)]) -> Value {
    json!({ "numbers": list.iter().map(|entry| number(*entry)).collect::<Vec<_>>() })
}

/// `{"numbers":[…]}` as request text.
pub fn numbers_body(list: &[(&str, &str)]) -> String {
    numbers(list).to_string()
}

/// A status object.
pub fn st(status: &str, at: Option<i64>, reason: Option<&str>) -> Value {
    json!({ "status": status, "at": at, "reason": reason })
}

/// `{"status":"pending","at":null,"reason":null}`.
pub fn pending() -> Value {
    st("pending", None, None)
}

/// A recipient with its two statuses.
pub fn recipient(entry: (&str, &str), sms: Value, call: Value) -> Value {
    json!({ "name": entry.0, "number": entry.1, "sms": sms, "call": call })
}

/// A recipient with nothing received yet.
pub fn fresh(entry: (&str, &str)) -> Value {
    recipient(entry, pending(), pending())
}

/// An event as the panel and route 2 show it.
pub fn alert_event(kind: &str, at: i64, recipients: Vec<Value>) -> Value {
    json!({ "type": kind, "at": at, "recipients": recipients })
}

/// An entry of `pending` of route 1.
pub fn pending_event(activation: i64, kind: &str, at: i64) -> Value {
    json!({ "activation_id": activation, "type": kind, "at": at })
}

/// A result element with the keys given.
pub fn result(entry: (&str, &str), sms: Option<Value>, call: Option<Value>) -> Value {
    let mut element = json!({ "name": entry.0, "number": entry.1 });
    if let Some(sms) = sms {
        element["sms"] = sms;
    }
    if let Some(call) = call {
        element["call"] = call;
    }
    element
}

/// A results body as a value.
pub fn results(activation: i64, kind: &str, at: i64, list: &[Value]) -> Value {
    json!({ "activation_id": activation, "type": kind, "at": at, "results": list })
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

/// `GET /anti-theft/{device}/alert-numbers` with the given headers.
pub fn numbers_get(device: &str, headers: &[(&str, &str)]) -> Request<Body> {
    request(
        Method::GET,
        &format!("/anti-theft/{device}/alert-numbers"),
        headers,
        "",
    )
}

/// `PUT /anti-theft/{device}/alert-numbers` as JSON with extra headers.
pub fn numbers_put(device: &str, headers: &[(&str, &str)], body: &str) -> Request<Body> {
    let mut all = vec![("content-type", "application/json")];
    all.extend_from_slice(headers);
    request(
        Method::PUT,
        &format!("/anti-theft/{device}/alert-numbers"),
        &all,
        body,
    )
}

/// `GET /anti-theft/{device}/alerts` with the given headers.
pub fn alerts_get(device: &str, headers: &[(&str, &str)]) -> Request<Body> {
    request(
        Method::GET,
        &format!("/anti-theft/{device}/alerts"),
        headers,
        "",
    )
}

/// `GET /anti-theft-alerts/{device}` with the fingerprint, when given.
pub fn query_request(device: &str, fingerprint: Option<&str>) -> Request<Body> {
    let headers: Vec<(&str, &str)> = fingerprint.map(|fp| (HEADER, fp)).into_iter().collect();
    request(
        Method::GET,
        &format!("/anti-theft-alerts/{device}"),
        &headers,
        "",
    )
}

/// `POST /anti-theft-alerts/{device}/results` as JSON with the fingerprint,
/// when given.
pub fn results_request(device: &str, fingerprint: Option<&str>, body: &str) -> Request<Body> {
    let mut headers = vec![("content-type", "application/json")];
    headers.extend(fingerprint.map(|fp| (HEADER, fp)));
    request(
        Method::POST,
        &format!("/anti-theft-alerts/{device}/results"),
        &headers,
        body,
    )
}

/// The panel's alert numbers of `device`.
pub async fn get_numbers(env: &LockEnv, device: &str) -> Reply {
    env.panel(numbers_get(device, &[])).await
}

/// The `numbers` value of the panel's `GET`.
pub async fn saved(env: &LockEnv, device: &str) -> Value {
    get_numbers(env, device).await.json()
}

/// Replaces the alert numbers of `device` on the panel.
pub async fn put_numbers(env: &LockEnv, device: &str, body: &str) -> Reply {
    env.panel(numbers_put(device, &[], body)).await
}

/// A replacement that must be accepted.
pub async fn save(env: &LockEnv, device: &str, list: &[(&str, &str)]) {
    let reply = put_numbers(env, device, &numbers_body(list)).await;
    assert_eq!(
        reply.status,
        StatusCode::OK,
        "PUT {list:?} must be accepted: {}",
        reply.text()
    );
}

/// The panel's alerts of `device`.
pub async fn alerts(env: &LockEnv, device: &str) -> Reply {
    env.panel(alerts_get(device, &[])).await
}

/// The events of the panel's alerts of `device`.
pub async fn alert_events(env: &LockEnv, device: &str) -> Vec<Value> {
    alerts(env, device).await.json()["events"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The first event of the panel's alerts of `device`, `null` when none.
pub async fn first_event(env: &LockEnv, device: &str) -> Value {
    alert_events(env, device)
        .await
        .first()
        .cloned()
        .unwrap_or(Value::Null)
}

/// The device's query (route 1).
pub async fn query(env: &LockEnv, device: &str, fingerprint: Option<&str>) -> Reply {
    env.device_api(query_request(device, fingerprint)).await
}

/// The `pending` of route 1 for `device` with `fingerprint`.
pub async fn pending_of(env: &LockEnv, device: &str, fingerprint: &str) -> Value {
    query(env, device, Some(fingerprint)).await.json()["pending"].clone()
}

/// The device's results (route 2), body as text.
pub async fn post_results(
    env: &LockEnv,
    device: &str,
    fingerprint: Option<&str>,
    body: &str,
) -> Reply {
    env.device_api(results_request(device, fingerprint, body))
        .await
}

/// Route 2 with a results value and `fingerprint`.
pub async fn send_results(env: &LockEnv, device: &str, fingerprint: &str, body: &Value) -> Reply {
    post_results(env, device, Some(fingerprint), &body.to_string()).await
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// The `RELOAD_ANTI_THEFT` of `device`, by id, in any status.
pub async fn reloads(env: &LockEnv, device: &str) -> Vec<CommandRow> {
    env.db
        .commands(device)
        .await
        .into_iter()
        .filter(|command| command.kind == RELOAD)
        .collect()
}

/// The number of `RELOAD_ANTI_THEFT` of `device`.
pub async fn reload_count(env: &LockEnv, device: &str) -> usize {
    reloads(env, device).await.len()
}

/// The `RELOAD_ANTI_THEFT` of `device` in `status`.
pub async fn reloads_in(env: &LockEnv, device: &str, status: &str) -> usize {
    env.db.commands_with(device, RELOAD, status).await.len()
}

/// Takes every command of `device` over HTTP and acks each `ok`.
pub async fn ack_all(env: &LockEnv, device: &str, fingerprint: &str) {
    env.drain(device, fingerprint).await;
}

/// The `RELOAD_ANTI_THEFT` of a query body.
pub fn reloads_of(reply: &Reply) -> Vec<Value> {
    commands_of(reply)
        .into_iter()
        .filter(|command| command["type"] == RELOAD)
        .collect()
}

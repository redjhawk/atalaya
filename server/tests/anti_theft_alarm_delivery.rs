//! Delivery, expiry and ack of the sound order (#259, server part of
//! #199): `GET /commands`, the command WebSocket, the 15 min expiry of an
//! undelivered `SOUND_ALARM` (instant included, by the periodic pass, across
//! a restart), and the effects of the acks. TC-007..TC-015, TC-057, TC-066,
//! TC-067.
//!
//! The routers run in process with a manual clock; a `Server` runs in
//! process on loopback ports for the periodic pass and the restart.

mod common;

use std::net::SocketAddr;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::alarm::*;
use common::anti_theft::{T0, at};
use common::lock::{DEV_A, eventually};
use common::{Db, FP_A, HEADER, NAME, RunningServer, ack_body, exchange_over_tcp, get_over_tcp};
use serde_json::{Value, json};

/// `(status, stop_reason, ended_at)` of an alarm object.
fn end_of(alarm: &Value) -> (Value, Value, Value) {
    (
        alarm["status"].clone(),
        alarm["stop_reason"].clone(),
        alarm["ended_at"].clone(),
    )
}

fn expired_at_t0_plus_q() -> (Value, Value, Value) {
    (
        json!("stopped"),
        json!("expired_undelivered"),
        json!(1_700_000_900_000_i64),
    )
}

// ---------------------------------------------------------------------------
// TC-007
// ---------------------------------------------------------------------------

/// TC-007
#[tokio::test]
async fn tc_007_a_device_returning_at_10_min_receives_the_order_as_sent() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    at(&env, T0 + 600_000);

    let commands = delivered(&env, DEV_A, SOUND).await;

    assert_eq!(
        commands,
        vec![json!({
            "id": commands.first().map(|c| c["id"].clone()).unwrap_or_default(),
            "type": "SOUND_ALARM",
            "alarm_id": alarm_id(&alarm),
            "status": "sent",
            "created_at": 1_700_000_000_000_i64,
        })]
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_delivery_alone_leaves_the_alarm_pending() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + 600_000);
    deliver(&env, DEV_A, SOUND).await;

    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (alarm["status"].clone(), alarm["started_at"].clone()),
        (json!("pending"), Value::Null)
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_the_ack_answers_the_five_fields_with_ok() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    at(&env, T0 + 600_000);
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 601_000);

    let reply = ack(&env, DEV_A, command, "ok").await;

    assert_eq!(
        (reply.status, raw_keys(&reply.text()), reply.json()),
        (
            StatusCode::OK,
            COMMAND_KEYS.map(String::from).to_vec(),
            json!({
                "id": command,
                "type": "SOUND_ALARM",
                "alarm_id": alarm_id(&alarm),
                "status": "ok",
                "created_at": 1_700_000_000_000_i64,
            })
        )
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_the_ok_ack_makes_it_ringing_from_the_ack_time() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 601_000).await;

    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            alarm["status"].clone(),
            alarm["started_at"].clone(),
            alarm["ends_at"].clone(),
            alarm["ended_at"].clone()
        ),
        (
            json!("ringing"),
            json!(1_700_000_601_000_i64),
            json!(1_700_001_501_000_i64),
            Value::Null
        )
    );
}

// ---------------------------------------------------------------------------
// TC-008
// ---------------------------------------------------------------------------

/// TC-008
#[tokio::test]
async fn tc_008_an_open_connection_receives_the_order_at_once_and_it_stays_pending() {
    let (env, _) = active_env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    at(&env, T0 + 1_000);

    let alarm = sound(&env, DEV_A).await.json();
    let frame = recv_kind(&mut client, SOUND).await;
    let status = current_alarm(&env, DEV_A).await["status"].clone();

    assert_eq!(
        (frame.map(|command| command["alarm_id"].clone()), status),
        (Some(json!(alarm_id(&alarm))), json!("pending"))
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_an_ok_ack_over_the_connection_makes_it_ringing() {
    let (env, _) = active_env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    at(&env, T0 + 1_000);
    sound(&env, DEV_A).await;
    let frame = recv_kind(&mut client, SOUND)
        .await
        .expect("the order arrives");
    at(&env, T0 + 5_000);

    client
        .send_text(&ack_body(frame["id"].as_i64().unwrap_or_default(), "ok"))
        .await;
    let rang =
        eventually(|| async { current_alarm(&env, DEV_A).await["status"] == "ringing" }).await;

    assert!(rang, "the alarm becomes ringing after the WebSocket ack");
}

/// TC-008
#[tokio::test]
async fn tc_008_a_connection_opened_later_receives_the_pending_order() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0 + 1_000).await;
    at(&env, T0 + 60_000);

    let mut client = env.connect(DEV_A, FP_A).await;
    let frame = recv_kind(&mut client, SOUND).await;

    assert_eq!(
        frame.map(|command| command["alarm_id"].clone()),
        Some(json!(alarm_id(&alarm)))
    );
}

// ---------------------------------------------------------------------------
// TC-009, TC-066
// ---------------------------------------------------------------------------

/// TC-009
#[tokio::test]
async fn tc_009_one_ms_before_15_min_the_order_is_still_delivered() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + Q - 1);

    let statuses: Vec<Value> = delivered(&env, DEV_A, SOUND)
        .await
        .iter()
        .map(|command| command["status"].clone())
        .collect();

    assert_eq!(statuses, vec![json!("sent")]);
}

/// TC-009
#[tokio::test]
async fn tc_009_at_15_min_exactly_the_order_is_not_delivered() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + Q);

    assert_eq!(delivered(&env, DEV_A, SOUND).await, Vec::<Value>::new());
}

/// TC-009
#[tokio::test]
async fn tc_009_at_15_min_the_alarm_is_stopped_expired_undelivered_at_t0_plus_q() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + Q);
    delivered(&env, DEV_A, SOUND).await;

    assert_eq!(
        end_of(&current_alarm(&env, DEV_A).await),
        expired_at_t0_plus_q()
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_an_ack_of_the_expired_order_is_404() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = rows_of(&env, DEV_A, SOUND).await[0].id;
    at(&env, T0 + Q);
    delivered(&env, DEV_A, SOUND).await;

    let reply = ack(&env, DEV_A, command, "ok").await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

/// TC-066 contract: undelivered order expiry, the instant before.
#[tokio::test]
async fn tc_066_contract_at_t0_plus_899999_the_order_is_deliverable() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + 899_999);

    assert_eq!(delivered(&env, DEV_A, SOUND).await.len(), 1);
}

/// TC-066 contract: at `T0+900000` the order is gone and its ack is `404`.
#[tokio::test]
async fn tc_066_contract_at_t0_plus_900000_the_order_is_gone_and_its_ack_is_404() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = rows_of(&env, DEV_A, SOUND).await[0].id;
    at(&env, T0 + 900_000);

    let reply = ack(&env, DEV_A, command, "ok").await;
    let listed = delivered(&env, DEV_A, SOUND).await.len();

    assert_eq!((reply.status, listed), (StatusCode::NOT_FOUND, 0));
}

// ---------------------------------------------------------------------------
// TC-010
// ---------------------------------------------------------------------------

/// TC-010
#[tokio::test]
async fn tc_010_a_connection_opened_at_16_min_receives_no_sound_order() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + 16 * MIN);

    let mut client = env.connect(DEV_A, FP_A).await;
    let frame = recv_kind(&mut client, SOUND).await;

    assert_eq!(frame, None);
}

/// TC-010
#[tokio::test]
async fn tc_010_at_16_min_the_list_has_no_order_and_the_end_is_the_15_min_mark() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + 16 * MIN);
    let mut client = env.connect(DEV_A, FP_A).await;
    recv_kind(&mut client, SOUND).await;

    let listed = delivered(&env, DEV_A, SOUND).await;
    let end = end_of(&current_alarm(&env, DEV_A).await);

    assert_eq!((listed, end), (vec![], expired_at_t0_plus_q()));
}

// ---------------------------------------------------------------------------
// TC-011, TC-012: the periodic pass and the restart
// ---------------------------------------------------------------------------

/// `(code, JSON body)` of a request over TCP.
async fn over_tcp(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, Value) {
    let (status, body) = exchange_over_tcp(addr, method, path, headers, body).await;
    let code = status
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_default();
    let value = serde_json::from_slice(&body)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
    (code, value)
}

/// A `Server` in process on `path` with `clock`, once it serves.
async fn serving(path: &std::path::Path, clock: Clock) -> RunningServer {
    let (server, _) = RunningServer::start_with(path, &[], clock).await;
    let (status, _) = get_over_tcp(server.panel, "/healthz", &[]).await;
    assert!(status.contains(" 200 "), "the server serves: {status}");
    server
}

/// A database with `dev-a` enrolled, and a server on it at `T0` where
/// `dev-a` is activated and an alarm sounded at `T0`; returns the alarm id.
async fn sounded_on_server(db: &Db, clock: &Clock) -> (RunningServer, i64) {
    let server = serving(&db.path, clock.clone()).await;
    let (activated, _) =
        over_tcp(server.panel, "POST", "/anti-theft/dev-a/activate", &[], "").await;
    let (code, alarm) = over_tcp(
        server.panel,
        "POST",
        "/anti-theft/dev-a/alarm/sound",
        &[],
        "",
    )
    .await;
    assert_eq!(
        (activated, code),
        (201, 201),
        "activated and sounded: {alarm}"
    );
    (server, alarm_id(&alarm))
}

async fn enrolled_db() -> Db {
    let db = Db::migrated().await;
    db.cli().enrol(DEV_A, NAME, FP_A);
    db
}

/// TC-011
#[tokio::test]
async fn tc_011_the_running_server_expires_the_order_on_its_own_within_a_minute() {
    let db = enrolled_db().await;
    let clock = Clock::manual(T0);
    let (server, id) = sounded_on_server(&db, &clock).await;

    clock.set(T0 + Q + 59_000);
    let path = db.path.clone();
    let expired = eventually(|| {
        let path = path.clone();
        async move {
            stored_alarm(&path, id).await
                == Some((
                    "stopped".to_string(),
                    Some("expired_undelivered".to_string()),
                    Some(1_700_000_900_000),
                ))
        }
    })
    .await;
    server.stop().await;

    assert!(expired, "the alarm is stopped at T0+Q without any request");
}

/// TC-011: one expiry pass at `T0+Q`, driven by the test, with no request.
#[tokio::test]
async fn tc_011_one_expiry_pass_at_t0_plus_q_stops_the_undelivered_alarm() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    at(&env, T0 + Q);

    common::anti_theft::expire(&env).await;
    let stored = stored_alarm(&env.db.path, alarm_id(&alarm)).await;

    assert_eq!(
        stored,
        Some((
            "stopped".to_string(),
            Some("expired_undelivered".to_string()),
            Some(1_700_000_900_000)
        ))
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_after_a_restart_at_20_min_the_alarm_ended_at_its_15_min_mark() {
    let db = enrolled_db().await;
    let (server, _) = sounded_on_server(&db, &Clock::manual(T0)).await;
    server.stop().await;
    let server = serving(&db.path, Clock::manual(T0 + 20 * MIN)).await;

    let (code, body) = over_tcp(server.panel, "GET", "/anti-theft/dev-a/alarm", &[], "").await;
    server.stop().await;

    assert_eq!(
        (code, end_of(&body["alarm"])),
        (200, expired_at_t0_plus_q())
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_an_order_delivered_before_the_restart_does_not_expire_after_it() {
    let db = enrolled_db().await;
    let clock = Clock::manual(T0);
    let (server, _) = sounded_on_server(&db, &clock).await;
    clock.set(T0 + 10 * MIN);
    let (code, _) = over_tcp(
        server.device,
        "GET",
        "/commands/dev-a",
        &[(HEADER, FP_A)],
        "",
    )
    .await;
    assert_eq!(code, 200, "the order is delivered");
    server.stop().await;
    let server = serving(&db.path, Clock::manual(T0 + 20 * MIN)).await;

    let (_, body) = over_tcp(server.panel, "GET", "/anti-theft/dev-a/alarm", &[], "").await;
    server.stop().await;

    assert_eq!(
        end_of(&body["alarm"]),
        (json!("pending"), Value::Null, Value::Null)
    );
}

// ---------------------------------------------------------------------------
// TC-013
// ---------------------------------------------------------------------------

/// TC-013
#[tokio::test]
async fn tc_013_an_error_ack_puts_the_alarm_in_error_at_the_ack_time() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 5_000);
    ack(&env, DEV_A, command, "error").await;

    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (end_of(&alarm), alarm["started_at"].clone()),
        (
            (json!("error"), Value::Null, json!(1_700_000_005_000_i64)),
            Value::Null
        )
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_after_an_error_sound_creates_a_new_alarm() {
    let (env, _) = active_env().await;
    let first = sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 5_000);
    ack(&env, DEV_A, command, "error").await;
    at(&env, T0 + 6_000);

    let reply = sound(&env, DEV_A).await;

    assert_eq!(
        (reply.status, alarm_id(&reply.json()) != alarm_id(&first)),
        (StatusCode::CREATED, true)
    );
}

// ---------------------------------------------------------------------------
// TC-014
// ---------------------------------------------------------------------------

/// TC-014
#[tokio::test]
async fn tc_014_a_late_ok_ack_after_a_stopped_report_follows_the_normal_rules() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 10_000);
    report(
        &env,
        DEV_A,
        Some(FP_A),
        &stopped_body(alarm_id(&alarm), "pin"),
    )
    .await;
    at(&env, T0 + 20_000);

    let reply = ack(&env, DEV_A, command, "ok").await;

    assert_eq!(
        (
            reply.status,
            raw_keys(&reply.text()),
            reply.json()["status"].clone()
        ),
        (
            StatusCode::OK,
            COMMAND_KEYS.map(String::from).to_vec(),
            json!("ok")
        )
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_late_ok_ack_leaves_a_stopped_alarm_unchanged() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 10_000);
    report(
        &env,
        DEV_A,
        Some(FP_A),
        &stopped_body(alarm_id(&alarm), "pin"),
    )
    .await;
    let before = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 20_000);

    ack(&env, DEV_A, command, "ok").await;
    let after = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (end_of(&after), after),
        (
            (json!("stopped"), json!("pin"), json!(1_700_000_010_000_i64)),
            before
        )
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_an_ok_ack_after_the_error_leaves_the_alarm_in_error() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 5_000);
    ack(&env, DEV_A, command, "error").await;
    let before = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 6_000);

    ack(&env, DEV_A, command, "ok").await;
    let after = current_alarm(&env, DEV_A).await;

    assert_eq!((after["status"].clone(), after), (json!("error"), before));
}

// ---------------------------------------------------------------------------
// TC-015
// ---------------------------------------------------------------------------

/// TC-015
#[tokio::test]
async fn tc_015_a_repeated_ok_ack_answers_200_unchanged_and_the_alarm_stays() {
    let (env, _) = active_env().await;
    let (_, command) = ringing(&env, DEV_A, T0, T0 + 5_000).await;
    let before = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 6_000);

    let reply = ack(&env, DEV_A, command, "ok").await;
    let after = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            reply.json()["status"].clone(),
            after == before
        ),
        (StatusCode::OK, json!("ok"), true)
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_a_contradictory_ack_is_409_and_the_alarm_stays() {
    let (env, _) = active_env().await;
    let (_, command) = ringing(&env, DEV_A, T0, T0 + 5_000).await;
    let before = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 6_000);

    let reply = ack(&env, DEV_A, command, "error").await;
    let after = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.text(), after == before),
        (StatusCode::CONFLICT, STATUS_CONFLICT.to_string(), true)
    );
}

// ---------------------------------------------------------------------------
// TC-057, TC-067: contract
// ---------------------------------------------------------------------------

/// TC-057 contract: sound ack body and the alarm after it.
#[tokio::test]
async fn tc_057_contract_sound_ack() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, 1_700_000_001_000).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, 1_700_000_005_000);

    let reply = ack(&env, DEV_A, command, "ok").await;
    let after = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            raw_keys(&reply.text()),
            reply.json(),
            after["status"].clone(),
            after["started_at"].clone(),
            after["ends_at"].clone()
        ),
        (
            StatusCode::OK,
            COMMAND_KEYS.map(String::from).to_vec(),
            json!({
                "id": command,
                "type": "SOUND_ALARM",
                "alarm_id": alarm_id(&alarm),
                "status": "ok",
                "created_at": 1_700_000_001_000_i64,
            }),
            json!("ringing"),
            json!(1_700_000_005_000_i64),
            json!(1_700_000_905_000_i64)
        )
    );
}

/// TC-067 contract: `SOUND_ALARM` acked `error` → alarm `error`.
#[tokio::test]
async fn tc_067_contract_sound_alarm_error_ack_makes_the_alarm_error() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;

    ack(&env, DEV_A, command, "error").await;

    assert_eq!(current_alarm(&env, DEV_A).await["status"], "error");
}

/// TC-067 contract: `STOP_ALARM` acked `ok` → alarm `stopped`.
#[tokio::test]
async fn tc_067_contract_stop_alarm_ok_ack_makes_the_alarm_stopped() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;

    ack(&env, DEV_A, command, "ok").await;

    assert_eq!(current_alarm(&env, DEV_A).await["status"], "stopped");
}

/// TC-067 contract: `STOP_ALARM` acked `error` → alarm unchanged.
#[tokio::test]
async fn tc_067_contract_stop_alarm_error_ack_leaves_the_alarm_ringing() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;

    ack(&env, DEV_A, command, "error").await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(end_of(&alarm), (json!("ringing"), Value::Null, Value::Null));
}

/// TC-067 contract: any ack of a terminal alarm leaves it unchanged.
#[tokio::test]
async fn tc_067_contract_an_ack_of_a_terminal_alarm_leaves_it_unchanged() {
    let (env, _) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 20_000);
    report(&env, DEV_A, Some(FP_A), &stopped_body(id, "timeout")).await;
    at(&env, T0 + 30_000);

    ack(&env, DEV_A, command, "ok").await;
    let after = current_alarm(&env, DEV_A).await;

    assert_eq!(
        end_of(&after),
        (
            json!("stopped"),
            json!("timeout"),
            json!(1_700_000_020_000_i64)
        )
    );
}

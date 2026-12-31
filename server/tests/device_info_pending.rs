//! The pending request and its `REQUEST_DEVICE_INFO` (#263, server part of
//! #204): nothing expires them, they survive a restart, the command is
//! delivered by every route like any other and never mixes with the other
//! command types. Both routers in process with a manual clock; the restart
//! runs a `Server` in process on the same database file. TC-020..TC-025.

mod common;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::anti_theft::{HOUR, T0, activated, at, deactivate, expire, ok, renew};
use common::device_info::*;
use common::lock::{DEV_A, DEV_B, LockEnv, commands_of, keys};
use common::{FP_A, FP_B, HEADER, RunningServer, get_over_tcp, refresh};
use serde_json::{Value, json};

const MIN: i64 = 60_000;
const DAY: i64 = 86_400_000;

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `dev-a` active with a request pending since `T0`.
async fn active_pending() -> (LockEnv, Value) {
    let env = env().await;
    activated(&env, DEV_A).await;
    let request = current_request(&env, DEV_A).await;
    (env, request)
}

/// `dev-a` active with its first request in `error` and a new one asked by
/// the panel at `T0 + 2 min`, whose command was never delivered.
async fn panel_pending() -> (LockEnv, Value) {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    fail_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    let request = asked(&env, DEV_A).await;
    (env, request)
}

const FIVE_KEYS: [&str; 5] = ["created_at", "id", "request_id", "status", "type"];

fn five_keys() -> Vec<String> {
    FIVE_KEYS.map(String::from).to_vec()
}

// ---------------------------------------------------------------------------
// TC-020 to TC-022: nothing expires
// ---------------------------------------------------------------------------

/// TC-020
#[tokio::test]
async fn tc_020_a_pending_request_stays_pending_three_hours_after_a_deactivation() {
    let (env, request) = active_pending().await;
    at(&env, T0 + MIN);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 3 * HOUR);

    assert_eq!(current_request(&env, DEV_A).await, request);
}

/// TC-020
#[tokio::test]
async fn tc_020_its_command_is_still_delivered_after_the_mode_ended() {
    let (env, request) = active_pending().await;
    at(&env, T0 + MIN);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 3 * HOUR);

    let infos = deliver_infos(&env, DEV_A, FP_A).await;

    assert_eq!(
        infos
            .iter()
            .map(|command| (command["request_id"].clone(), command["status"].clone()))
            .collect::<Vec<_>>(),
        vec![(request["id"].clone(), json!("sent"))]
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_a_pending_request_stays_pending_30_days_after_an_expiry() {
    let (env, request) = active_pending().await;
    at(&env, T0 + HOUR + MIN);
    expire(&env).await;
    at(&env, T0 + 30 * DAY);
    expire(&env).await;

    assert_eq!(
        (
            current_request(&env, DEV_A).await,
            env.db.commands_with(DEV_A, INFO, "pending").await.len()
        ),
        (request, 1)
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_a_restart_keeps_the_request_and_delivers_its_command() {
    let (env, request) = active_pending().await;

    let (server, _) =
        RunningServer::start_with(&env.db.path, &[], Clock::manual(T0 + 2 * HOUR)).await;
    let (_, shown) = get_over_tcp(server.panel, "/anti-theft/dev-a/device-info", &[]).await;
    let (_, commands) = get_over_tcp(server.device, "/commands/dev-a", &[(HEADER, FP_A)]).await;
    server.stop().await;
    let delivered: Vec<Value> = commands["commands"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|command| command["type"] == INFO)
        .map(|command| command["request_id"].clone())
        .collect();

    assert_eq!(
        (shown["request"].clone(), delivered),
        (request.clone(), vec![request["id"].clone()])
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_the_expiry_job_changes_neither_the_request_nor_its_command() {
    let (env, request) = active_pending().await;
    let before = info_commands(&env, DEV_A).await;
    at(&env, T0 + HOUR + MIN);

    expire(&env).await;

    assert_eq!(
        (
            current_request(&env, DEV_A).await,
            info_commands(&env, DEV_A).await
        ),
        (request, before)
    );
}

// ---------------------------------------------------------------------------
// TC-023, TC-024: delivery
// ---------------------------------------------------------------------------

/// TC-023
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_023_the_command_arrives_over_the_open_connection_with_five_keys() {
    let env = env().await;
    activated(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;
    let mut client = env.connect(DEV_A, FP_A).await;

    let request = asked(&env, DEV_A).await;
    let arrived = recv_info(&mut client).await.unwrap_or(Value::Null);

    assert_eq!(
        (
            keys(&arrived),
            arrived["request_id"].clone(),
            arrived["status"].clone()
        ),
        (five_keys(), request["id"].clone(), json!("sent"))
    );
}

/// TC-023
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_023_the_ok_ack_answers_the_same_keys_and_leaves_the_request_pending() {
    let env = env().await;
    activated(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    let request = asked(&env, DEV_A).await;
    let arrived = recv_info(&mut client).await.unwrap_or(Value::Null);
    let id = arrived["id"].as_i64().unwrap_or_default();

    let acked = env.ack(DEV_A, FP_A, id, "ok").await;

    assert_eq!(
        (
            acked.status,
            keys(&acked.json()),
            acked.json()["status"].clone(),
            current_request(&env, DEV_A).await
        ),
        (StatusCode::OK, five_keys(), json!("ok"), request)
    );
}

/// TC-024
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_024_a_command_created_offline_arrives_when_the_connection_opens() {
    let (env, request) = panel_pending().await;

    let mut client = env.connect(DEV_A, FP_A).await;
    let arrived = recv_info(&mut client).await.unwrap_or(Value::Null);

    assert_eq!(
        (
            arrived["request_id"].clone(),
            current_request(&env, DEV_A).await
        ),
        (request["id"].clone(), request)
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_a_command_created_offline_is_delivered_by_the_query() {
    let (env, request) = panel_pending().await;

    let infos = deliver_infos(&env, DEV_A, FP_A).await;

    assert_eq!(
        (
            infos
                .iter()
                .map(|command| command["request_id"].clone())
                .collect::<Vec<_>>(),
            current_request(&env, DEV_A).await
        ),
        (vec![request["id"].clone()], request)
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_an_ok_ack_by_http_acks_the_command_and_keeps_the_request_pending() {
    let (env, request) = panel_pending().await;
    let id = deliver_info(&env, DEV_A, FP_A).await;

    let acked = env.ack(DEV_A, FP_A, id, "ok").await;
    let again = env.ack(DEV_A, FP_A, id, "ok").await;

    assert_eq!(
        (
            acked.status,
            again.status,
            current_request(&env, DEV_A).await
        ),
        (StatusCode::OK, StatusCode::OK, request)
    );
}

// ---------------------------------------------------------------------------
// TC-025: independence of the command types
// ---------------------------------------------------------------------------

/// TC-025
#[tokio::test]
async fn tc_025_other_commands_neither_replace_nor_join_the_info_command() {
    let (env, request) = panel_pending().await;

    let location = refresh(&env.routers.panel, DEV_A).await.status;
    let lock = env.lock(DEV_A).await.status;
    ok(renew(&env, DEV_A).await).await;
    let listed = commands_of(&env.commands(DEV_A, FP_A).await);
    let infos: Vec<Value> = listed
        .iter()
        .filter(|command| command["type"] == INFO)
        .map(|command| command["request_id"].clone())
        .collect();
    let types: Vec<Value> = listed
        .iter()
        .map(|command| command["type"].clone())
        .collect();

    assert_eq!(
        (
            location,
            lock.is_success(),
            infos,
            types.contains(&json!("REQUEST_LOCATION")),
            types.contains(&json!("LOCK"))
        ),
        (
            StatusCode::CREATED,
            true,
            vec![request["id"].clone()],
            true,
            true
        )
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_acking_the_other_commands_leaves_the_info_command_and_request() {
    let (env, request) = panel_pending().await;
    refresh(&env.routers.panel, DEV_A).await;
    ok(renew(&env, DEV_A).await).await;
    let listed = commands_of(&env.commands(DEV_A, FP_A).await);

    for command in listed.iter().filter(|command| command["type"] != INFO) {
        let id = command["id"].as_i64().unwrap_or_default();
        env.ack(DEV_A, FP_A, id, "ok").await;
    }

    assert_eq!(
        (
            env.db.commands_with(DEV_A, INFO, "sent").await.len(),
            current_request(&env, DEV_A).await
        ),
        (1, request)
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_another_devices_info_command_never_shows_in_this_list() {
    let (env, request) = panel_pending().await;
    activated(&env, DEV_B).await;

    let own = deliver_infos(&env, DEV_A, FP_A).await;
    let other = deliver_infos(&env, DEV_B, FP_B).await;

    assert_eq!(
        (
            own.iter()
                .map(|command| command["request_id"].clone())
                .collect::<Vec<_>>(),
            other
                .iter()
                .map(|command| command["request_id"].clone())
                .collect::<Vec<_>>()
        ),
        (
            vec![request["id"].clone()],
            vec![json!(current_id(&env, DEV_B).await)]
        )
    );
}

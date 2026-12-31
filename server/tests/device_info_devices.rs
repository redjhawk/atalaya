//! Devices, faults and listeners of the device information (#263, server
//! part of #204): an unknown device, two devices kept apart, the database
//! failing at each write step, each route only on its listener, the
//! deletion of a device and the retention purge. Both routers in process
//! with a manual clock. TC-047..TC-053.

mod common;

use std::time::Duration;

use atalaya_server::retention;
use axum::http::{Method, StatusCode};
use common::anti_theft::{T0, activated, at};
use common::device_info::*;
use common::lock::{DEV_A, DEV_B, LockEnv};
use common::{D, FP_A, HEADER, NAME, Reply, delete};
use serde_json::{Value, json};

const MIN: i64 = 60_000;
const UNKNOWN: &str = "no-such-device";

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

fn status_and_text(reply: &Reply) -> (StatusCode, String) {
    (reply.status, reply.text())
}

/// `dev-a` active since `T0` with its request answered; the clock at `T0 +
/// 2 min`.
async fn active_answered() -> LockEnv {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    env
}

/// The query, the list and the number of info commands of `device`.
async fn state_of(env: &LockEnv, device: &str) -> (Value, Vec<Value>, usize) {
    (
        info(env, device).await,
        replies(env, device).await,
        info_count(env, device).await,
    )
}

// ---------------------------------------------------------------------------
// TC-047, TC-048
// ---------------------------------------------------------------------------

/// TC-047
#[tokio::test]
async fn tc_047_an_unknown_device_is_404_on_the_three_routes_and_nothing_is_created() {
    let env = env().await;
    let before = env.db.all_rows().await;

    let seen = (
        status_and_text(&ask(&env, UNKNOWN).await),
        status_and_text(&info_reply(&env, UNKNOWN).await),
        status_and_text(&replies_reply(&env, UNKNOWN).await),
    );

    let not_found = (StatusCode::NOT_FOUND, "device not found\n".to_string());
    assert_eq!(
        (seen, env.db.all_rows().await),
        ((not_found.clone(), not_found.clone(), not_found), before)
    );
}

/// TC-048
#[tokio::test]
async fn tc_048_requests_replies_and_acks_of_one_device_leave_the_other_unchanged() {
    let env = env().await;
    activated(&env, DEV_B).await;
    activated(&env, DEV_A).await;
    let other = state_of(&env, DEV_B).await;
    at(&env, T0 + MIN);

    answer_current(&env, DEV_A, FP_A).await;
    asked(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;

    assert_eq!(state_of(&env, DEV_B).await, other);
}

/// TC-048
#[tokio::test]
async fn tc_048_the_requests_of_two_devices_have_distinct_ids() {
    let env = env().await;
    activated(&env, DEV_A).await;
    activated(&env, DEV_B).await;

    let ids = (current_id(&env, DEV_A).await, current_id(&env, DEV_B).await);

    assert!(ids.0 >= 1 && ids.1 >= 1 && ids.0 != ids.1, "{ids:?}");
}

// ---------------------------------------------------------------------------
// TC-049: the database failing
// ---------------------------------------------------------------------------

/// TC-049
#[tokio::test]
async fn tc_049_a_failing_request_insert_makes_the_panel_request_503_with_nothing_saved() {
    let env = active_answered().await;
    let before = state_of(&env, DEV_A).await;
    env.db.execute(REQUEST_FAULT).await;

    let reply = ask(&env, DEV_A).await;
    env.db.execute(REMOVE_REQUEST_FAULT).await;

    assert_eq!(
        (status_and_text(&reply), state_of(&env, DEV_A).await),
        (
            (StatusCode::SERVICE_UNAVAILABLE, UNAVAILABLE.to_string()),
            before
        )
    );
}

/// TC-049
#[tokio::test]
async fn tc_049_a_failing_command_insert_leaves_no_request_without_its_command() {
    let env = active_answered().await;
    let before = state_of(&env, DEV_A).await;
    env.db.execute(COMMAND_FAULT).await;

    let reply = ask(&env, DEV_A).await;
    env.db.execute(REMOVE_COMMAND_FAULT).await;

    assert_eq!(
        (reply.status, state_of(&env, DEV_A).await),
        (StatusCode::SERVICE_UNAVAILABLE, before)
    );
}

/// The reply under `fault`: its answer, then the request and the replies
/// once the fault is removed.
async fn reply_failing(
    fault: &'static str,
    remove: &'static str,
) -> ((StatusCode, String), Value, Vec<Value>) {
    let env = env().await;
    activated(&env, DEV_A).await;
    let request = current_id(&env, DEV_A).await;
    at(&env, T0 + MIN);
    env.db.execute(fault).await;

    let reply = send_reply(&env, DEV_A, FP_A, &full(request)).await;
    env.db.execute(remove).await;

    (
        status_and_text(&reply),
        current_request(&env, DEV_A).await["status"].clone(),
        replies(&env, DEV_A).await,
    )
}

/// TC-049
#[tokio::test]
async fn tc_049_a_failing_reply_insert_is_503_and_the_request_stays_pending() {
    let seen = reply_failing(REPLY_FAULT, REMOVE_REPLY_FAULT).await;

    assert_eq!(
        seen,
        (
            (StatusCode::SERVICE_UNAVAILABLE, UNAVAILABLE.to_string()),
            json!("pending"),
            vec![]
        )
    );
}

/// TC-049
#[tokio::test]
async fn tc_049_a_failing_answer_is_503_and_no_reply_is_left_stored() {
    let seen = reply_failing(ANSWER_FAULT, REMOVE_ANSWER_FAULT).await;

    assert_eq!(
        seen,
        (
            (StatusCode::SERVICE_UNAVAILABLE, UNAVAILABLE.to_string()),
            json!("pending"),
            vec![]
        )
    );
}

/// The error ack under `fault`: its status, then the request's status and
/// whether a later error ack works once the fault is removed.
async fn error_ack_failing(
    fault: &'static str,
    remove: &'static str,
) -> (StatusCode, Value, StatusCode) {
    let env = env().await;
    activated(&env, DEV_A).await;
    let command = deliver_info(&env, DEV_A, FP_A).await;
    env.db.execute(fault).await;

    let failed = env.ack(DEV_A, FP_A, command, "error").await.status;
    env.db.execute(remove).await;
    let status = current_request(&env, DEV_A).await["status"].clone();
    let retried = env.ack(DEV_A, FP_A, command, "error").await.status;

    (failed, status, retried)
}

/// TC-049
#[tokio::test]
async fn tc_049_a_failing_request_update_rolls_the_error_ack_back() {
    let seen = error_ack_failing(ERROR_FAULT, REMOVE_ERROR_FAULT).await;

    assert_eq!(
        seen,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("pending"),
            StatusCode::OK
        )
    );
}

/// TC-049
#[tokio::test]
async fn tc_049_a_failing_command_update_leaves_the_request_pending() {
    let seen = error_ack_failing(COMMAND_ERROR_FAULT, REMOVE_COMMAND_ERROR_FAULT).await;

    assert_eq!(
        seen,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("pending"),
            StatusCode::OK
        )
    );
}

/// TC-049
#[tokio::test]
async fn tc_049_the_queries_and_the_routes_answer_503_with_the_database_closed() {
    let env = active_answered().await;
    env.db.pool.close().await;

    let seen = (
        status_and_text(&ask(&env, DEV_A).await),
        status_and_text(&info_reply(&env, DEV_A).await),
        status_and_text(&replies_reply(&env, DEV_A).await),
    );

    let unavailable = (StatusCode::SERVICE_UNAVAILABLE, UNAVAILABLE.to_string());
    assert_eq!(
        seen,
        (unavailable.clone(), unavailable.clone(), unavailable)
    );
}

// ---------------------------------------------------------------------------
// TC-050, TC-051: listeners
// ---------------------------------------------------------------------------

/// TC-050
#[tokio::test]
async fn tc_050_the_panel_routes_do_not_exist_on_the_device_listener() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let before = env.db.all_rows().await;

    let mut seen = Vec::new();
    for headers in [vec![], vec![(HEADER, FP_A)]] {
        seen.push(
            env.device_api(ask_request(DEV_A, &headers, ""))
                .await
                .status,
        );
        seen.push(env.device_api(info_request(DEV_A, &headers)).await.status);
        seen.push(
            env.device_api(replies_request(DEV_A, &headers))
                .await
                .status,
        );
    }

    assert_eq!(
        (seen, env.db.all_rows().await),
        (vec![StatusCode::NOT_FOUND; 6], before)
    );
}

/// TC-051
#[tokio::test]
async fn tc_051_the_reply_route_does_not_exist_on_the_panel_listener() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let request = current_id(&env, DEV_A).await;
    let body = full(request).to_string();

    let mut seen = Vec::new();
    for headers in [
        vec![("content-type", "application/json")],
        vec![("content-type", "application/json"), (HEADER, FP_A)],
    ] {
        let reply = env
            .panel(common::request(
                Method::POST,
                "/device-info/dev-a/replies",
                &headers,
                &body,
            ))
            .await;
        seen.push(reply.status);
    }

    assert_eq!(
        (
            seen,
            current_request(&env, DEV_A).await["status"].clone(),
            replies(&env, DEV_A).await
        ),
        (vec![StatusCode::NOT_FOUND; 2], json!("pending"), vec![])
    );
}

// ---------------------------------------------------------------------------
// TC-052, TC-053: deletion and retention
// ---------------------------------------------------------------------------

/// `dev-a` with an answered request, one in `error` and a pending one;
/// `dev-b` with a pending one. The clock at `T0 + 3 min`.
async fn with_history() -> LockEnv {
    let env = env().await;
    activated(&env, DEV_B).await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    asked(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    asked(&env, DEV_A).await;
    at(&env, T0 + 3 * MIN);
    env
}

/// TC-052
#[tokio::test]
async fn tc_052_a_deleted_and_re_enrolled_device_has_no_information() {
    let env = with_history().await;
    env.db.set_last_contact(DEV_A, Some(T0 - 8 * D)).await;
    let deleted = delete(&env.routers.panel, DEV_A).await.status;

    env.db.cli().enrol(DEV_A, NAME, FP_A);

    assert_eq!(
        (deleted, state_of(&env, DEV_A).await),
        (
            StatusCode::NO_CONTENT,
            (json!({"request": null, "reply": null}), vec![], 0)
        )
    );
}

/// TC-052
#[tokio::test]
async fn tc_052_deleting_one_device_keeps_the_requests_of_another() {
    let env = with_history().await;
    let other = state_of(&env, DEV_B).await;
    env.db.set_last_contact(DEV_A, Some(T0 - 8 * D)).await;

    delete(&env.routers.panel, DEV_A).await;

    assert_eq!(state_of(&env, DEV_B).await, other);
}

/// TC-053
#[tokio::test]
async fn tc_053_the_retention_purge_keeps_old_requests_and_replies() {
    let env = with_history().await;
    let before = (info(&env, DEV_A).await, replies(&env, DEV_A).await);

    retention::purge(&env.db.pool, T0 + 400 * D, Duration::from_secs(30 * 86_400))
        .await
        .expect("the purge runs");

    assert_eq!(
        (info(&env, DEV_A).await, replies(&env, DEV_A).await),
        before
    );
}

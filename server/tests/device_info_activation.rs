//! A new activation of the anti-theft mode asks the device for its
//! information (#263, server part of #204): one request by the server and one
//! `REQUEST_DEVICE_INFO`, never a duplicate, and nothing on any other
//! operation; a database fault leaves nothing half-saved. Both routers in
//! process with a manual clock. TC-006..TC-011.

mod common;

use axum::http::StatusCode;
use common::anti_theft::{
    HOUR, T0, activate, activated, at, current, deactivate, expire, history, ok, renew, status,
};
use common::device_info::*;
use common::lock::{DEV_A, DEV_GONE, LockEnv, commands_of, keys};
use common::notice::device_activate;
use common::{FP_A, FP_F};
use serde_json::{Value, json};

const MIN: i64 = 60_000;

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// The current request's id and the number of `REQUEST_DEVICE_INFO`.
async fn snapshot(env: &LockEnv) -> (i64, usize) {
    (current_id(env, DEV_A).await, info_count(env, DEV_A).await)
}

/// `dev-a` active since `T0` with its request answered; the clock at `T0 +
/// 1 min`.
async fn active_answered() -> LockEnv {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    env
}

// ---------------------------------------------------------------------------
// TC-006, TC-007
// ---------------------------------------------------------------------------

/// TC-006
#[tokio::test]
async fn tc_006_an_activation_leaves_exactly_one_pending_info_command() {
    let env = env().await;

    activated(&env, DEV_A).await;

    assert_eq!(env.db.commands_with(DEV_A, INFO, "pending").await.len(), 1);
}

/// TC-006
#[tokio::test]
async fn tc_006_the_listed_command_has_five_keys_and_the_request_id() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let request = current_id(&env, DEV_A).await;

    let infos = deliver_infos(&env, DEV_A, FP_A).await;

    assert_eq!(
        infos
            .iter()
            .map(|command| (keys(command), command["request_id"].clone()))
            .collect::<Vec<_>>(),
        vec![(
            ["created_at", "id", "request_id", "status", "type"]
                .map(String::from)
                .to_vec(),
            json!(request)
        )]
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_no_other_new_command_type_comes_with_the_activation() {
    let env = env().await;
    activated(&env, DEV_A).await;

    let mut types: Vec<String> = commands_of(&env.commands(DEV_A, FP_A).await)
        .iter()
        .filter_map(|command| command["type"].as_str().map(str::to_string))
        .filter(|kind| kind != "ANTI_THEFT_CHANGED" && kind != "RELOAD_ANTI_THEFT")
        .collect();
    types.sort();

    assert_eq!(types, vec![INFO.to_string()]);
}

/// TC-007
#[tokio::test]
async fn tc_007_an_activation_from_the_device_also_asks_for_the_information() {
    let env = env().await;

    let reply = device_activate(&env, DEV_A, FP_A).await;
    let request = current_request(&env, DEV_A).await;

    assert_eq!(
        (reply.status, no_id(&request), info_count(&env, DEV_A).await),
        (
            StatusCode::CREATED,
            json!({"status": "pending", "requested_by": "server",
                   "requested_at": T0, "ended_at": null}),
            1
        )
    );
}

// ---------------------------------------------------------------------------
// TC-008, TC-009
// ---------------------------------------------------------------------------

/// TC-008
#[tokio::test]
async fn tc_008_a_request_pending_from_the_panel_is_kept_by_a_new_activation() {
    let env = env().await;
    activated(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + MIN);
    let panel = asked(&env, DEV_A).await;
    at(&env, T0 + 2 * MIN);
    ok(deactivate(&env, DEV_A).await).await;
    let commands = info_count(&env, DEV_A).await;
    at(&env, T0 + 3 * MIN);

    activated(&env, DEV_A).await;

    assert_eq!(
        (
            current_request(&env, DEV_A).await,
            info_count(&env, DEV_A).await
        ),
        (panel, commands)
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_a_request_pending_from_the_server_is_kept_by_a_new_activation() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let before = current_request(&env, DEV_A).await;
    at(&env, T0 + MIN);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 2 * MIN);

    activated(&env, DEV_A).await;

    assert_eq!(
        (
            current_request(&env, DEV_A).await,
            info_count(&env, DEV_A).await
        ),
        (before, 1)
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_a_new_activation_after_an_answered_request_asks_again() {
    let env = active_answered().await;
    let first = current_id(&env, DEV_A).await;
    at(&env, T0 + 2 * MIN);
    ok(deactivate(&env, DEV_A).await).await;
    let commands = info_count(&env, DEV_A).await;
    at(&env, T0 + 3 * MIN);

    activated(&env, DEV_A).await;
    let request = current_request(&env, DEV_A).await;

    assert_eq!(
        (
            request["id"].as_i64().unwrap_or_default() > first,
            no_id(&request),
            info_count(&env, DEV_A).await - commands
        ),
        (
            true,
            json!({"status": "pending", "requested_by": "server",
                   "requested_at": T0 + 3 * MIN, "ended_at": null}),
            1
        )
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_a_new_activation_after_a_request_in_error_asks_again() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let first = current_id(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + MIN);
    ok(deactivate(&env, DEV_A).await).await;
    let commands = info_count(&env, DEV_A).await;
    at(&env, T0 + 2 * MIN);

    activated(&env, DEV_A).await;
    let request = current_request(&env, DEV_A).await;

    assert_eq!(
        (
            request["id"].as_i64().unwrap_or_default() > first,
            request["status"].clone(),
            info_count(&env, DEV_A).await - commands
        ),
        (true, json!("pending"), 1)
    );
}

// ---------------------------------------------------------------------------
// TC-010: nothing else asks
// ---------------------------------------------------------------------------

/// TC-010
#[tokio::test]
async fn tc_010_activating_again_from_the_panel_creates_no_request() {
    let env = active_answered().await;
    let before = snapshot(&env).await;

    let again = activate(&env, DEV_A).await.status;

    assert_eq!((again, snapshot(&env).await), (StatusCode::OK, before));
}

/// TC-010
#[tokio::test]
async fn tc_010_activating_again_from_the_device_creates_no_request() {
    let env = active_answered().await;
    let before = snapshot(&env).await;

    let again = device_activate(&env, DEV_A, FP_A).await.status;

    assert_eq!((again, snapshot(&env).await), (StatusCode::OK, before));
}

/// TC-010
#[tokio::test]
async fn tc_010_renewing_creates_no_request() {
    let env = active_answered().await;
    let before = snapshot(&env).await;

    ok(renew(&env, DEV_A).await).await;

    assert_eq!(snapshot(&env).await, before);
}

/// TC-010
#[tokio::test]
async fn tc_010_deactivating_creates_no_request() {
    let env = active_answered().await;
    let before = snapshot(&env).await;

    ok(deactivate(&env, DEV_A).await).await;

    assert_eq!(snapshot(&env).await, before);
}

/// TC-010
#[tokio::test]
async fn tc_010_the_expiry_creates_no_request() {
    let env = active_answered().await;
    let before = snapshot(&env).await;
    at(&env, T0 + HOUR + MIN);

    expire(&env).await;

    assert_eq!(snapshot(&env).await, before);
}

/// TC-010
#[tokio::test]
async fn tc_010_rejected_activations_create_no_request() {
    let env = active_answered().await;
    let before = snapshot(&env).await;

    let rejected = (
        activate(&env, DEV_GONE).await.status,
        device_activate(&env, DEV_A, FP_F).await.status,
    );

    assert_eq!(
        (rejected, snapshot(&env).await),
        ((StatusCode::NOT_FOUND, StatusCode::UNAUTHORIZED), before)
    );
}

/// TC-010
#[tokio::test]
async fn tc_010_reads_create_no_request() {
    let env = active_answered().await;
    let before = snapshot(&env).await;

    current(&env, DEV_A).await;
    history(&env, DEV_A).await;
    status(&env, DEV_A, Some(FP_A)).await;
    replies(&env, DEV_A).await;

    assert_eq!(snapshot(&env).await, before);
}

// ---------------------------------------------------------------------------
// TC-011: all or nothing
// ---------------------------------------------------------------------------

/// What a failed activation must have left: no vigente activation, no
/// request and no `REQUEST_DEVICE_INFO`.
async fn nothing(env: &LockEnv) -> (Value, Value, usize) {
    (
        current(env, DEV_A).await.json(),
        info(env, DEV_A).await,
        info_count(env, DEV_A).await,
    )
}

/// TC-011
#[tokio::test]
async fn tc_011_a_failing_request_insert_leaves_no_activation_nor_command() {
    let env = env().await;
    env.db.execute(REQUEST_FAULT).await;

    let reply = activate(&env, DEV_A).await.status;
    env.db.execute(REMOVE_REQUEST_FAULT).await;

    assert_eq!(
        (reply, nothing(&env).await),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            (
                json!({"activation": null}),
                json!({"request": null, "reply": null}),
                0
            )
        )
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_a_failing_command_insert_leaves_no_activation_nor_request() {
    let env = env().await;
    env.db.execute(COMMAND_FAULT).await;

    let reply = activate(&env, DEV_A).await.status;
    env.db.execute(REMOVE_COMMAND_FAULT).await;

    assert_eq!(
        (reply, nothing(&env).await),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            (
                json!({"activation": null}),
                json!({"request": null, "reply": null}),
                0
            )
        )
    );
}

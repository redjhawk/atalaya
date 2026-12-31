//! The ack of a `REQUEST_DEVICE_INFO` (#263, server part of #204): `error`
//! ends the request in `error`, `ok` leaves it pending, and a late ack never
//! revives an older request. Both routers in process with a manual clock;
//! the socket ack goes over a real command connection. TC-036..TC-038.

mod common;

use axum::http::StatusCode;
use common::anti_theft::{T0, activated, at};
use common::device_info::*;
use common::lock::{DEV_A, LockEnv, eventually};
use common::{FP_A, ack_body};
use serde_json::{Value, json};

const MIN: i64 = 60_000;

/// `dev-a` active since `T0` with its request pending; its id.
async fn pending() -> (LockEnv, i64) {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;
    let request = current_id(&env, DEV_A).await;
    (env, request)
}

/// TC-036
#[tokio::test]
async fn tc_036_an_error_ack_ends_the_request_in_error_at_its_time() {
    let (env, request) = pending().await;
    let command = deliver_info(&env, DEV_A, FP_A).await;
    at(&env, T0 + 5 * MIN);

    env.ack(DEV_A, FP_A, command, "error").await;

    assert_eq!(
        info(&env, DEV_A).await,
        json!({
            "request": request_value(request, "error", "server", T0, Some(T0 + 5 * MIN)),
            "reply": null,
        })
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_after_an_error_the_panel_can_ask_again() {
    let (env, request) = pending().await;
    let command = deliver_info(&env, DEV_A, FP_A).await;
    env.ack(DEV_A, FP_A, command, "error").await;
    at(&env, T0 + 5 * MIN);

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            reply.json()["id"].as_i64().unwrap_or_default() > request
        ),
        (StatusCode::CREATED, true)
    );
}

/// TC-036
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_036_an_error_ack_over_the_connection_ends_the_request_in_error() {
    let env = LockEnv::new(T0).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    activated(&env, DEV_A).await;
    let arrived = recv_info(&mut client).await.unwrap_or(Value::Null);
    let id = arrived["id"].as_i64().unwrap_or_default();

    client.send_text(&ack_body(id, "error")).await;
    let failed =
        eventually(|| async { current_request(&env, DEV_A).await["status"] == json!("error") })
            .await;

    assert!(failed, "the request must end in error");
}

/// TC-037
#[tokio::test]
async fn tc_037_an_ok_ack_leaves_the_request_pending() {
    let (env, request) = pending().await;
    let command = deliver_info(&env, DEV_A, FP_A).await;
    at(&env, T0 + 5 * MIN);

    let acked = env.ack(DEV_A, FP_A, command, "ok").await.status;

    assert_eq!(
        (acked, current_request(&env, DEV_A).await),
        (
            StatusCode::OK,
            request_value(request, "pending", "server", T0, None)
        )
    );
}

/// TC-037
#[tokio::test]
async fn tc_037_a_reply_after_the_ok_ack_answers_the_request() {
    let (env, request) = pending().await;
    let command = deliver_info(&env, DEV_A, FP_A).await;
    env.ack(DEV_A, FP_A, command, "ok").await;
    at(&env, T0 + 5 * MIN);

    answered(&env, DEV_A, FP_A, &full(request)).await;

    assert_eq!(
        current_request(&env, DEV_A).await,
        request_value(request, "answered", "server", T0, Some(T0 + 5 * MIN))
    );
}

/// TC-038
#[tokio::test]
async fn tc_038_a_late_ack_of_a_voided_command_is_404_and_revives_nothing() {
    let (env, first) = pending().await;
    let voided = info_commands(&env, DEV_A)
        .await
        .first()
        .map(|command| command.id)
        .unwrap_or_default();
    at(&env, T0 + MIN);
    answered(&env, DEV_A, FP_A, &full(first)).await;
    at(&env, T0 + 2 * MIN);
    let second = asked(&env, DEV_A).await["id"].as_i64().unwrap_or_default();
    fail_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 3 * MIN);

    let late = env.ack(DEV_A, FP_A, voided, "ok").await.status;
    let listed: Vec<Value> = replies(&env, DEV_A)
        .await
        .iter()
        .map(|reply| reply["request_id"].clone())
        .collect();

    assert_eq!(
        (late, current_request(&env, DEV_A).await, listed),
        (
            StatusCode::NOT_FOUND,
            request_value(second, "error", "panel", T0 + 2 * MIN, Some(T0 + 2 * MIN)),
            vec![json!(first)]
        )
    );
}

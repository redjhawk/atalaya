//! Delivery of `UPDATE_CALL_POLICY` (#131) over the command connection: a
//! real WebSocket on the device router, the panel router of the same
//! registry.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

const UPDATE: &str = "UPDATE_CALL_POLICY";

fn explicit() -> String {
    policy("EXPLICIT_LIST", &["+15555550101", "+15555550102"], "ES")
}

/// `put_policy` on the panel router of `setup`, which must answer 200.
async fn change(setup: &Setup, body: &str) {
    let changed = put_policy(&setup.routers.panel, EJEMPLO, body).await;
    assert_eq!(
        changed.status,
        StatusCode::OK,
        "the policy is set: {changed:?}"
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_an_open_connection_receives_the_command_within_a_second() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;

    change(&setup, &explicit()).await;

    let arrived = client.recv_command(SECOND).await.unwrap_or_default();
    assert_eq!(
        (arrived["type"].clone(), arrived["status"].clone()),
        (json!(UPDATE), json!("sent")),
        "{arrived}"
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_the_delivered_command_is_sent() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;

    change(&setup, &explicit()).await;
    client.recv_command(SECOND).await;

    assert_eq!(
        setup.db.commands_with(EJEMPLO, UPDATE, "sent").await.len(),
        1
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_an_ack_over_the_connection_sets_ok() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    change(&setup, &explicit()).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or_default();
    let id = arrived["id"].as_i64().unwrap_or_default();

    client.send_text(&ack_body(id, "ok")).await;
    client.received_within(SECOND).await;

    // Only a command already `ok` refuses an `error` ack.
    let other = setup.ack(EJEMPLO, FP_A, id, "error").await;
    assert_eq!(other.status, StatusCode::CONFLICT);
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_without_a_connection_the_command_stays_pending() {
    let setup = Setup::with_devices().await;

    change(&setup, &explicit()).await;

    assert_eq!(
        setup
            .db
            .commands_with(EJEMPLO, UPDATE, "pending")
            .await
            .len(),
        1
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_a_pending_command_is_delivered_when_the_connection_opens() {
    let setup = Setup::with_devices().await;
    change(&setup, &explicit()).await;

    let mut client = setup.connect(EJEMPLO, FP_A).await;

    let arrived = client.recv_command(SECOND).await.unwrap_or_default();
    assert_eq!(arrived["type"], UPDATE, "{arrived}");
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_an_http_ack_also_sets_ok_and_the_device_reads_the_policy() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    change(&setup, &explicit()).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or_default();

    let acked = setup
        .ack(
            EJEMPLO,
            FP_A,
            arrived["id"].as_i64().unwrap_or_default(),
            "ok",
        )
        .await;
    let read = get_policy(&setup.routers.device, EJEMPLO, FP_A).await;

    assert_eq!(
        (acked.json()["status"].clone(), read.json()),
        (json!("ok"), json(&explicit()))
    );
}

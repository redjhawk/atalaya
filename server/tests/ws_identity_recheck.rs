//! The identity of an open command connection is checked again before every
//! command sent and every ack applied: a revoked or re-fingerprinted device
//! loses its connection, and nothing is sent or applied for it.

mod common;

use axum::http::StatusCode;
use common::ws::Event;
use common::*;
use serde_json::Value;

fn set_fingerprint(setup: &Setup, fingerprint: &str) {
    setup
        .db
        .cli()
        .expect_success(&["device", "set-fingerprint", EJEMPLO, fingerprint]);
}

/// TC-014
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_014_revoking_a_connected_device_closes_the_connection_instead_of_sending() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;

    setup.db.cli().revoke(EJEMPLO);
    let reply = setup.refresh(EJEMPLO).await;
    let received = client.received_within(SECOND).await;

    assert_eq!(
        (outcome(&reply), received),
        (
            (StatusCode::CREATED, "pending".to_string()),
            vec![Event::Closed]
        )
    );
}

/// TC-014
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_014_the_command_not_sent_to_a_revoked_device_stays_pending() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;
    setup.db.cli().revoke(EJEMPLO);
    let reply = setup.refresh(EJEMPLO).await;
    client.received_within(SECOND).await;

    set_fingerprint(&setup, FP_A);
    let after = setup.query(EJEMPLO, FP_A).await;

    assert_eq!(ids(&after), [command_id(&reply)]);
}

/// TC-015
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_015_changing_the_fingerprint_of_a_connected_device_closes_the_connection() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;

    set_fingerprint(&setup, FP_C);
    let reply = setup.refresh(EJEMPLO).await;
    let received = client.received_within(SECOND).await;

    assert_eq!(
        (outcome(&reply).1, received),
        ("pending".to_string(), vec![Event::Closed])
    );
}

/// TC-015
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_015_the_command_not_sent_after_a_fingerprint_change_goes_to_the_new_fingerprint() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;
    set_fingerprint(&setup, FP_C);
    let reply = setup.refresh(EJEMPLO).await;
    client.received_within(SECOND).await;

    let after = setup.query(EJEMPLO, FP_C).await;

    assert_eq!(ids(&after), [command_id(&reply)]);
}

/// TC-016
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_016_an_ack_after_revocation_closes_the_connection() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;

    setup.db.cli().revoke(EJEMPLO);
    client.send_text(&ack_body(x, "ok")).await;

    assert_eq!(client.received_within(SECOND).await, [Event::Closed]);
}

/// TC-016
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_016_an_ack_after_revocation_is_not_applied() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;
    setup.db.cli().revoke(EJEMPLO);
    client.send_text(&ack_body(x, "ok")).await;
    client.received_within(SECOND).await;

    set_fingerprint(&setup, FP_A);
    let later = setup.ack(EJEMPLO, FP_A, x, "error").await;

    assert_eq!(
        (later.status, later.json()["status"].clone()),
        (StatusCode::OK, Value::from("error"))
    );
}

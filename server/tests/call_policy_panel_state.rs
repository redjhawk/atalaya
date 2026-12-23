//! The application state of the call policy on the panel (#135):
//! `GET /policies/{device}/call-state`, run in process against one temporary
//! database. Acks go through the device API by HTTP or through a real
//! command connection of the same registry.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const UPDATE: &str = "UPDATE_CALL_POLICY";
const N1: &str = "+15555550101";
const NONE: &str = r#"{"state":"NONE","last_ack":null}"#;
const PENDING: &str = r#"{"state":"PENDING","last_ack":null}"#;

fn explicit() -> String {
    policy("EXPLICIT_LIST", &[N1], "ES")
}

fn all_contacts() -> String {
    policy("ALL_CONTACTS", &[], "ES")
}

/// Saves `body` for `device` on the panel; it must answer 200.
async fn change(setup: &Setup, device: &str, body: &str) {
    let changed = put_policy(&setup.routers.panel, device, body).await;
    assert_eq!(changed.status, StatusCode::OK, "the policy is saved");
}

async fn state(setup: &Setup, device: &str) -> Value {
    call_state(&setup.routers.panel, device).await.json()
}

/// Delivers every pending command of `EJEMPLO` by HTTP and returns the id of
/// the only `UPDATE_CALL_POLICY` one.
async fn fetch(setup: &Setup) -> i64 {
    let delivered = setup.query(EJEMPLO, FP_A).await.json();
    delivered["commands"]
        .as_array()
        .and_then(|commands| commands.iter().find(|command| command["type"] == UPDATE))
        .and_then(|command| command["id"].as_i64())
        .expect("an UPDATE_CALL_POLICY command is delivered")
}

/// Saves `explicit()`, delivers and acks it `status` by HTTP; returns the
/// clock window around the ack.
async fn applied(setup: &Setup, status: &str) -> (i64, i64) {
    change(setup, EJEMPLO, &explicit()).await;
    let id = fetch(setup).await;
    let t0 = now_ms();
    let acked = setup.ack(EJEMPLO, FP_A, id, status).await;
    let t1 = now_ms();
    assert_eq!(acked.status, StatusCode::OK, "the ack is applied");
    (t0, t1)
}

/// `(state, last_ack.status, last_ack.at within [t0, t1])`.
fn acked_within(body: &Value, t0: i64, t1: i64) -> (Value, Value, bool) {
    let at = body["last_ack"]["at"].as_i64().unwrap_or(-1);
    (
        body["state"].clone(),
        body["last_ack"]["status"].clone(),
        t0 <= at && at <= t1,
    )
}

/// TC-007
#[tokio::test]
async fn tc_007_a_device_without_policy_commands_is_none() {
    let setup = Setup::with_devices().await;

    let read = call_state(&setup.routers.panel, EJEMPLO).await;

    assert_eq!((read.status, read.json()), (StatusCode::OK, json(NONE)));
}

/// TC-007
#[tokio::test]
async fn tc_007_the_fingerprint_header_does_not_change_the_answer() {
    let setup = Setup::with_devices().await;

    let with = reply(
        &setup.routers.panel,
        call_state_request(EJEMPLO, &[(HEADER, FP_A)]),
    )
    .await;

    assert_eq!((with.status, with.json()), (StatusCode::OK, json(NONE)));
}

/// TC-007
#[tokio::test]
async fn tc_007_a_revoked_device_answers_200() {
    let setup = Setup::with_devices().await;
    setup.db.cli().revoke(OTRO);

    let read = call_state(&setup.routers.panel, OTRO).await;

    assert_eq!((read.status, read.json()), (StatusCode::OK, json(NONE)));
}

/// TC-008
#[tokio::test]
async fn tc_008_a_new_command_is_pending() {
    let setup = Setup::with_devices().await;
    change(&setup, EJEMPLO, &explicit()).await;

    assert_eq!(state(&setup, EJEMPLO).await, json(PENDING));
}

/// TC-008
#[tokio::test]
async fn tc_008_a_sent_command_is_still_pending() {
    let setup = Setup::with_devices().await;
    change(&setup, EJEMPLO, &explicit()).await;
    fetch(&setup).await;

    assert_eq!(state(&setup, EJEMPLO).await, json(PENDING));
}

/// TC-009
#[tokio::test]
async fn tc_009_an_ok_ack_by_http_is_applied_with_its_time() {
    let setup = Setup::with_devices().await;
    let (t0, t1) = applied(&setup, "ok").await;

    let body = state(&setup, EJEMPLO).await;

    assert_eq!(
        acked_within(&body, t0, t1),
        (json!("APPLIED"), json!("ok"), true),
        "{body}"
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_last_ack_has_exactly_status_and_at() {
    let setup = Setup::with_devices().await;
    applied(&setup, "ok").await;

    let body = state(&setup, EJEMPLO).await;

    let mut keys: Vec<String> = body["last_ack"]
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    let mut top: Vec<String> = body
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    top.sort();
    assert_eq!(
        (top, keys),
        (
            vec!["last_ack".into(), "state".into()],
            vec!["at".into(), "status".into()]
        )
    );
}

/// TC-010
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_010_an_error_ack_over_the_connection_is_error_with_its_time() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    change(&setup, EJEMPLO, &explicit()).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or_default();
    let id = arrived["id"].as_i64().unwrap_or_default();

    let t0 = now_ms();
    client.send_text(&ack_body(id, "error")).await;
    client.received_within(SECOND).await;
    let t1 = now_ms();

    let body = state(&setup, EJEMPLO).await;
    assert_eq!(
        acked_within(&body, t0, t1),
        (json!("ERROR"), json!("error"), true),
        "{body}"
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_a_new_change_is_pending_and_keeps_the_last_ack() {
    let setup = Setup::with_devices().await;
    applied(&setup, "ok").await;
    let before = state(&setup, EJEMPLO).await;

    change(&setup, EJEMPLO, &all_contacts()).await;

    let after = state(&setup, EJEMPLO).await;
    assert_eq!(
        (after["state"].clone(), after["last_ack"].clone()),
        (json!("PENDING"), before["last_ack"].clone()),
        "{before} {after}"
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_saving_the_same_policy_leaves_the_state() {
    let setup = Setup::with_devices().await;
    applied(&setup, "ok").await;
    let before = state(&setup, EJEMPLO).await;

    change(&setup, EJEMPLO, &explicit()).await;

    let after = state(&setup, EJEMPLO).await;
    assert_eq!(
        (after["state"].clone(), after.clone()),
        (json!("APPLIED"), before)
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_saving_the_default_on_a_device_in_none_stays_none() {
    let setup = Setup::with_devices().await;

    change(&setup, EJEMPLO, &policy("OFF", &[], "ES")).await;

    assert_eq!(state(&setup, EJEMPLO).await, json(NONE));
}

/// TC-012
#[tokio::test]
async fn tc_012_a_change_that_creates_no_command_leaves_both_fields() {
    let setup = Setup::with_devices().await;
    change(&setup, EJEMPLO, &explicit()).await;
    let before = state(&setup, EJEMPLO).await;

    // A second change while one is pending creates no new command.
    change(&setup, EJEMPLO, &all_contacts()).await;

    assert_eq!(
        (state(&setup, EJEMPLO).await, before),
        (json(PENDING), json(PENDING))
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_an_ack_of_an_older_command_moves_only_last_ack() {
    let setup = Setup::with_devices().await;
    let now = now_ms();
    seed_typed_command(&setup.db.path, 500, EJEMPLO, UPDATE, "sent", now - 2000).await;
    seed_typed_command(&setup.db.path, 501, EJEMPLO, UPDATE, "sent", now - 1000).await;

    let t0 = now_ms();
    let acked = setup.ack(EJEMPLO, FP_A, 500, "error").await;
    let t1 = now_ms();

    let body = state(&setup, EJEMPLO).await;
    assert_eq!(
        (acked.status, acked_within(&body, t0, t1)),
        (StatusCode::OK, (json!("PENDING"), json!("error"), true)),
        "{body}"
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_repeated_http_ack_keeps_the_first_time() {
    let setup = Setup::with_devices().await;
    applied(&setup, "ok").await;
    let before = state(&setup, EJEMPLO).await;
    let id = setup.db.commands_with(EJEMPLO, UPDATE, "ok").await[0].id;
    until_past(now_ms(), 5).await;

    setup.ack(EJEMPLO, FP_A, id, "ok").await;
    setup.ack(EJEMPLO, FP_A, id, "error").await;

    assert_eq!(state(&setup, EJEMPLO).await, before);
}

/// TC-014
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_014_a_repeated_ack_over_the_connection_keeps_the_first_time() {
    let setup = Setup::with_devices().await;
    applied(&setup, "ok").await;
    let before = state(&setup, EJEMPLO).await;
    let id = setup.db.commands_with(EJEMPLO, UPDATE, "ok").await[0].id;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    until_past(now_ms(), 5).await;

    client.send_text(&ack_body(id, "ok")).await;
    client.send_text(&ack_body(id, "error")).await;
    client.received_within(SECOND).await;

    assert_eq!(state(&setup, EJEMPLO).await, before);
}

/// TC-015
#[tokio::test]
async fn tc_015_rejected_http_acks_leave_the_state() {
    let setup = Setup::with_devices().await;
    change(&setup, EJEMPLO, &explicit()).await;
    let id = fetch(&setup).await;
    let device = &setup.routers.device;

    let statuses = vec![
        reply(device, ack_request(EJEMPLO, None, &ack_body(id, "ok")))
            .await
            .status,
        reply(
            device,
            ack_request(EJEMPLO, Some(FP_UNKNOWN), &ack_body(id, "ok")),
        )
        .await
        .status,
        reply(
            device,
            ack_request(EJEMPLO, Some(FP_B), &ack_body(id, "ok")),
        )
        .await
        .status,
        reply(
            device,
            ack_request(EJEMPLO, Some(FP_A), &ack_body(99_999, "ok")),
        )
        .await
        .status,
        reply(device, ack_request(EJEMPLO, Some(FP_A), "not json"))
            .await
            .status,
    ];

    assert_eq!(
        (statuses, state(&setup, EJEMPLO).await),
        (
            vec![
                StatusCode::UNAUTHORIZED,
                StatusCode::UNAUTHORIZED,
                StatusCode::UNAUTHORIZED,
                StatusCode::NOT_FOUND,
                StatusCode::BAD_REQUEST,
            ],
            json(PENDING)
        )
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_a_conflicting_ack_leaves_the_state_and_its_time() {
    let setup = Setup::with_devices().await;
    applied(&setup, "error").await;
    let before = state(&setup, EJEMPLO).await;
    let id = setup.db.commands_with(EJEMPLO, UPDATE, "error").await[0].id;

    let conflict = setup.ack(EJEMPLO, FP_A, id, "ok").await.status;

    assert_eq!(
        (conflict, state(&setup, EJEMPLO).await),
        (StatusCode::CONFLICT, before)
    );
}

/// TC-015
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_015_rejected_acks_over_the_connection_leave_the_state() {
    let setup = Setup::with_devices().await;
    change(&setup, OTRO, &explicit()).await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    change(&setup, EJEMPLO, &explicit()).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or_default();
    let id = arrived["id"].as_i64().unwrap_or_default();
    let other = setup.db.commands_with(OTRO, UPDATE, "pending").await[0].id;

    for message in [
        "hola".to_string(),
        "{}".to_string(),
        format!(r#"{{"id":{id}}}"#),
        format!(r#"{{"id":{id},"status":"done"}}"#),
        ack_body(99_999, "ok"),
        ack_body(other, "ok"),
    ] {
        client.send_text(&message).await;
    }
    client.received_within(SECOND).await;

    assert_eq!(state(&setup, EJEMPLO).await, json(PENDING));
}

/// TC-016
#[tokio::test]
async fn tc_016_acks_of_other_command_types_leave_none() {
    let setup = Setup::with_devices().await;
    let now = now_ms();
    let kinds = [
        "REQUEST_LOCATION",
        "LOCK",
        "UNLOCK",
        "RELOAD_LOCK_SCHEDULES",
    ];
    for (n, kind) in kinds.iter().enumerate() {
        seed_typed_command(&setup.db.path, 600 + n as i64, EJEMPLO, kind, "sent", now).await;
    }

    let mut states = Vec::new();
    for n in 0..kinds.len() {
        setup.ack(EJEMPLO, FP_A, 600 + n as i64, "ok").await;
        states.push(state(&setup, EJEMPLO).await);
    }

    assert_eq!(states, vec![json(NONE); 4]);
}

/// TC-016
#[tokio::test]
async fn tc_016_acks_of_other_types_leave_a_pending_policy_and_its_ack() {
    let setup = Setup::with_devices().await;
    applied(&setup, "ok").await;
    change(&setup, EJEMPLO, &all_contacts()).await;
    let before = state(&setup, EJEMPLO).await;
    seed_typed_command(
        &setup.db.path,
        700,
        EJEMPLO,
        "REQUEST_LOCATION",
        "sent",
        now_ms(),
    )
    .await;

    setup.ack(EJEMPLO, FP_A, 700, "error").await;

    assert_eq!(state(&setup, EJEMPLO).await, before);
}

/// TC-017
#[tokio::test]
async fn tc_017_a_command_acked_before_this_change_is_applied_without_last_ack() {
    let setup = Setup::with_devices().await;
    seed_typed_command(&setup.db.path, 800, EJEMPLO, UPDATE, "error", 1_000).await;
    seed_typed_command(&setup.db.path, 801, EJEMPLO, UPDATE, "ok", 2_000).await;

    assert_eq!(
        state(&setup, EJEMPLO).await,
        json(r#"{"state":"APPLIED","last_ack":null}"#)
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_the_latest_error_without_time_is_error_without_last_ack() {
    let setup = Setup::with_devices().await;
    seed_typed_command(&setup.db.path, 800, EJEMPLO, UPDATE, "ok", 1_000).await;
    seed_typed_command(&setup.db.path, 801, EJEMPLO, UPDATE, "error", 2_000).await;

    assert_eq!(
        state(&setup, EJEMPLO).await,
        json(r#"{"state":"ERROR","last_ack":null}"#)
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_on_equal_creation_time_the_higher_id_wins() {
    let setup = Setup::with_devices().await;
    seed_typed_command(&setup.db.path, 811, EJEMPLO, UPDATE, "error", 3_000).await;
    seed_typed_command(&setup.db.path, 810, EJEMPLO, UPDATE, "ok", 3_000).await;

    assert_eq!(state(&setup, EJEMPLO).await["state"], "ERROR");
}

/// TC-018
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_018_recording_the_ack_time_does_not_move_last_contact() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    setup
        .db
        .set_last_contact(EJEMPLO, Some(1_600_000_000_000))
        .await;
    change(&setup, EJEMPLO, &explicit()).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or_default();

    client
        .send_text(&ack_body(arrived["id"].as_i64().unwrap_or_default(), "ok"))
        .await;
    client.received_within(SECOND).await;

    assert_eq!(
        (
            state(&setup, EJEMPLO).await["state"].clone(),
            listed_last_contact(&setup.routers.panel, EJEMPLO).await
        ),
        (json!("APPLIED"), Some(1_600_000_000_000))
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_each_device_has_its_own_state() {
    let setup = Setup::with_devices().await;
    let (t0, t1) = applied(&setup, "ok").await;
    change(&setup, OTRO, &explicit()).await;

    let (a, b) = (state(&setup, EJEMPLO).await, state(&setup, OTRO).await);

    assert_eq!(
        (acked_within(&a, t0, t1), b),
        ((json!("APPLIED"), json!("ok"), true), json(PENDING))
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_an_unknown_device_answers_404() {
    let setup = Setup::with_devices().await;

    assert_eq!(
        call_state(&setup.routers.panel, "nope").await.status,
        StatusCode::NOT_FOUND
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_a_closed_database_answers_503() {
    let db = Db::migrated().await;
    db.insert_device("dev-a", NAME, Some(FP_A), Some(now_ms()), None)
        .await;
    let panel = db.panel_router();
    db.pool.close().await;

    assert_eq!(
        call_state(&panel, "dev-a").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

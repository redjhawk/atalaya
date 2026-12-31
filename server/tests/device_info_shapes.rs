//! The request and reply objects of the device information (#263, server
//! part of #204): their exact keys and the stored data. Both routers in
//! process with a manual clock. TC-001..TC-005.

mod common;

use axum::http::StatusCode;
use common::FP_A;
use common::anti_theft::{T0, activated, id_of};
use common::device_info::*;
use common::lock::{DEV_A, LockEnv, keys};
use serde_json::{Value, json};

/// One minute after `T0`, the time of the replies.
const T1: i64 = T0 + 60_000;

/// `dev-a` with the mode active since `T0`; the activation's id and the
/// pending request's id. The clock is then at `T1`.
async fn pending() -> (LockEnv, i64, i64) {
    let env = LockEnv::new(T0).await;
    let activation = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    let request = current_id(&env, DEV_A).await;
    env.clock.set(T1);
    (env, activation, request)
}

fn sorted(list: &[&str]) -> Vec<String> {
    let mut list: Vec<String> = list.iter().map(|key| key.to_string()).collect();
    list.sort();
    list
}

/// TC-001
#[tokio::test]
async fn tc_001_the_request_of_an_activation_has_exactly_five_keys() {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;

    let request = current_request(&env, DEV_A).await;

    assert_eq!(
        keys(&request),
        sorted(&["id", "status", "requested_by", "requested_at", "ended_at"])
    );
}

/// TC-001
#[tokio::test]
async fn tc_001_the_request_of_an_activation_is_pending_by_the_server_at_its_time() {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;

    let request = current_request(&env, DEV_A).await;

    assert_eq!(
        (
            no_id(&request),
            request["id"].as_i64().is_some_and(|id| id >= 1)
        ),
        (
            json!({"status": "pending", "requested_by": "server",
                   "requested_at": 1_700_000_000_000_i64, "ended_at": null}),
            true
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_a_full_reply_is_stored_with_exactly_its_keys() {
    let (env, _, request) = pending().await;

    let reply = send_reply(&env, DEV_A, FP_A, &full(request)).await;

    assert_eq!(
        (reply.status, keys(&reply.json())),
        (
            StatusCode::CREATED,
            sorted(&[
                "id",
                "request_id",
                "activation_id",
                "received_at",
                "battery",
                "network",
                "operator",
                "sim",
                "imei"
            ])
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_a_full_reply_keeps_every_value_complete() {
    let (env, activation, request) = pending().await;

    let reply = answered(&env, DEV_A, FP_A, &full(request)).await;
    let id = reply["id"].as_i64().unwrap_or_default();

    assert_eq!(
        reply,
        stored(
            id,
            request,
            Some(activation),
            1_700_000_060_000,
            &full_data()
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_the_answered_request_ends_at_the_reception() {
    let (env, _, request) = pending().await;
    answered(&env, DEV_A, FP_A, &full(request)).await;

    let shown = current_request(&env, DEV_A).await;

    assert_eq!(
        shown,
        request_value(
            request,
            "answered",
            "server",
            1_700_000_000_000,
            Some(1_700_000_060_000)
        )
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_a_reply_with_only_the_request_id_stores_every_datum_as_null() {
    let (env, activation, request) = pending().await;

    let reply = answered(&env, DEV_A, FP_A, &bare(request)).await;
    let id = reply["id"].as_i64().unwrap_or_default();

    assert_eq!(
        reply,
        stored(id, request, Some(activation), T1, &null_data())
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_explicit_nulls_are_the_same_as_missing_data() {
    let (env, activation, request) = pending().await;
    let body = json!({
        "request_id": request, "battery": null, "network": null,
        "sim": null, "operator": null, "imei": null,
    });

    let reply = answered(&env, DEV_A, FP_A, &body).await;
    let id = reply["id"].as_i64().unwrap_or_default();

    assert_eq!(
        reply,
        stored(id, request, Some(activation), T1, &null_data())
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_a_battery_level_of_zero_is_stored_as_zero() {
    let (env, _, request) = pending().await;
    let body = json!({"request_id": request, "battery": {"level": 0, "charging": false}});

    let reply = answered(&env, DEV_A, FP_A, &body).await;

    assert_eq!(reply["battery"], json!({"level": 0, "charging": false}));
}

/// TC-005
#[tokio::test]
async fn tc_005_unknown_fields_are_ignored_and_never_returned() {
    let (env, _, request) = pending().await;
    let body = json!({"request_id": request, "foo": 1, "battery": {"temp": 30}});

    let reply = send_reply(&env, DEV_A, FP_A, &body).await;
    let json = reply.json();

    assert_eq!(
        (
            reply.status,
            json.get("foo").cloned(),
            json["battery"].clone()
        ),
        (
            StatusCode::CREATED,
            None::<Value>,
            json!({"level": null, "charging": null})
        )
    );
}

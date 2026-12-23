//! The lock state and the acks that change it (#127):
//! `GET /policies/{device}/lock-state`. TC-052..TC-061.

mod common;

use axum::http::{Method, StatusCode};
use common::lock::*;
use common::{
    FP_A, FP_B, HEADER, SECOND, ack_body, ack_request, command_id, refresh_request, reply, request,
};
use serde_json::Value;

/// Mon 5 Jan 2026, 15:00 Madrid: inside `ALLDAY` and away from its changes.
const T0: &str = "2026-01-05T14:00:00Z";

/// `(state, origin, since)` of the lock state of `device`.
async fn confirmed(env: &LockEnv, device: &str) -> (Value, Value, Value) {
    let body = env.state(device).await.json();
    (
        body["state"].clone(),
        body["origin"].clone(),
        body["since"].clone(),
    )
}

fn triple(state: &str, origin: Option<&str>, since: Option<i64>) -> (Value, Value, Value) {
    (
        Value::from(state),
        origin.map_or(Value::Null, Value::from),
        since.map_or(Value::Null, Value::from),
    )
}

/// Sends `request` and acks the only `type_` command delivered, at the
/// clock's "now"; returns its id.
async fn deliver_and_ack(env: &LockEnv, device: &str, fingerprint: &str, type_: &str) -> i64 {
    let commands = commands_of(&env.commands(device, fingerprint).await);
    let id = commands
        .iter()
        .find(|c| c["type"] == type_)
        .and_then(|c| c["id"].as_i64())
        .unwrap_or_default();
    env.ack(device, fingerprint, id, "ok").await;
    id
}

/// TC-052
#[tokio::test]
async fn tc_052_a_new_device_has_the_empty_lock_state() {
    let env = LockEnv::new(at_utc(T0)).await;

    let reply = env.state(DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, empty_state())
    );
}

/// TC-053
#[tokio::test]
async fn tc_053_since_is_the_time_of_the_ack() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    env.put_ok(DEV_A, &allday()).await;
    let commands = env.commands(DEV_A, FP_A).await;
    let lock = commands_of(&commands)
        .iter()
        .find(|c| c["type"] == "LOCK")
        .and_then(|c| c["id"].as_i64())
        .unwrap_or_default();

    env.clock.set(t0 + 5_000);
    env.ack(DEV_A, FP_A, lock, "ok").await;
    let locked = env.state(DEV_A).await.json();
    env.unlock(DEV_A).await;
    env.clock.set(t0 + 9_000);
    deliver_and_ack(&env, DEV_A, FP_A, "UNLOCK").await;
    let unlocked = env.state(DEV_A).await.json();

    assert_eq!(
        (core_fields(&locked), core_fields(&unlocked)),
        (
            lock_state("LOCKED", Some("SCHEDULE"), Some(t0 + 5_000), "LOCKED"),
            lock_state("NORMAL", Some("MANUAL"), Some(t0 + 9_000), "NORMAL")
        )
    );
}

/// TC-054
#[tokio::test]
async fn tc_054_an_ack_that_keeps_the_state_keeps_since() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    env.put_ok(DEV_A, &allday()).await;
    env.clock.set(t0 + 5_000);
    deliver_and_ack(&env, DEV_A, FP_A, "LOCK").await;

    env.clock.set(t0 + 20_000);
    env.lock(DEV_A).await;
    deliver_and_ack(&env, DEV_A, FP_A, "LOCK").await;
    let relocked = confirmed(&env, DEV_A).await;
    env.clock.set(t0 + 30_000);
    env.unlock(DEV_A).await;
    deliver_and_ack(&env, DEV_A, FP_A, "UNLOCK").await;
    env.clock.set(t0 + 40_000);
    env.unlock(DEV_A).await;
    deliver_and_ack(&env, DEV_A, FP_A, "UNLOCK").await;
    let reunlocked = confirmed(&env, DEV_A).await;

    assert_eq!(
        (relocked, reunlocked),
        (
            triple("LOCKED", Some("MANUAL"), Some(t0 + 5_000)),
            triple("NORMAL", Some("MANUAL"), Some(t0 + 30_000))
        )
    );
}

/// TC-055
#[tokio::test]
async fn tc_055_an_ack_over_the_connection_updates_the_lock_state() {
    let env = LockEnv::new(at_utc(T0)).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    client.expect_nothing(SECOND).await;
    env.lock(DEV_A).await;
    let pushed = client.recv_command(SECOND).await.unwrap_or_default();

    client
        .send_text(&ack_body(pushed["id"].as_i64().unwrap_or_default(), "ok"))
        .await;
    let locked = eventually(|| async { env.state(DEV_A).await.json()["state"] == "LOCKED" }).await;

    assert!(locked, "{}", env.state(DEV_A).await.text());
}

/// TC-056
#[tokio::test]
async fn tc_056_only_the_first_valid_ok_changes_the_lock_state() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let other = command_id(&env.panel(refresh_request(DEV_B, &[], "")).await);
    let mut steps = Vec::new();

    let first = command_id(&env.lock(DEV_A).await);
    steps.push(("created", confirmed(&env, DEV_A).await));
    env.commands(DEV_A, FP_A).await;
    steps.push(("delivered", confirmed(&env, DEV_A).await));
    env.ack(DEV_A, FP_A, first, "error").await;
    steps.push(("ack error", confirmed(&env, DEV_A).await));
    env.ack(DEV_A, FP_A, first, "ok").await;
    steps.push(("ok after error", confirmed(&env, DEV_A).await));

    let second = command_id(&env.lock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;
    env.device_api(ack_request(DEV_A, Some(FP_A), "nope")).await;
    steps.push(("malformed", confirmed(&env, DEV_A).await));
    env.device_api(ack_request(DEV_A, None, &ack_body(second, "ok")))
        .await;
    steps.push(("no header", confirmed(&env, DEV_A).await));
    env.ack(DEV_A, FP_A, 999_999, "ok").await;
    steps.push(("unknown id", confirmed(&env, DEV_A).await));
    env.ack(DEV_A, FP_A, other, "ok").await;
    steps.push(("other device's id", confirmed(&env, DEV_A).await));
    env.clock.set(t0 + 1_000);
    env.ack(DEV_A, FP_A, second, "ok").await;
    steps.push(("valid ok", confirmed(&env, DEV_A).await));
    env.clock.set(t0 + 2_000);
    env.ack(DEV_A, FP_A, second, "ok").await;
    steps.push(("repeated ok", confirmed(&env, DEV_A).await));

    let unchanged = triple("NORMAL", None, None);
    let applied = triple("LOCKED", Some("MANUAL"), Some(t0 + 1_000));
    let expected: Vec<(&str, (Value, Value, Value))> = [
        "created",
        "delivered",
        "ack error",
        "ok after error",
        "malformed",
        "no header",
        "unknown id",
        "other device's id",
    ]
    .into_iter()
    .map(|step| (step, unchanged.clone()))
    .chain([("valid ok", applied.clone()), ("repeated ok", applied)])
    .collect();
    assert_eq!(steps, expected);
}

/// TC-057
#[tokio::test]
async fn tc_057_desired_and_state_differ_until_the_ack() {
    let env = LockEnv::new(at_utc(T0)).await;

    env.lock(DEV_A).await;
    let before = env.state(DEV_A).await.json();
    deliver_and_ack(&env, DEV_A, FP_A, "LOCK").await;
    let after = env.state(DEV_A).await.json();

    assert_eq!(
        (
            before["desired"].clone(),
            before["state"].clone(),
            after["state"].clone()
        ),
        (
            Value::from("LOCKED"),
            Value::from("NORMAL"),
            Value::from("LOCKED")
        )
    );
}

/// TC-058
#[tokio::test]
async fn tc_058_a_late_ack_does_not_undo_a_later_order() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    env.lock(DEV_A).await;
    deliver_and_ack(&env, DEV_A, FP_A, "LOCK").await;
    let l1 = command_id(&env.lock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;
    env.clock.set(t0 + 1_000);
    let u2 = command_id(&env.unlock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;
    env.clock.set(t0 + 2_000);
    env.ack(DEV_A, FP_A, u2, "ok").await;

    env.clock.set(t0 + 3_000);
    let late = env.ack(DEV_A, FP_A, l1, "ok").await;
    let after_late = confirmed(&env, DEV_A).await;

    // Equal `created_at`: the lower id is the earlier command.
    let l3 = command_id(&env.lock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;
    let u4 = command_id(&env.unlock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;
    env.ack(DEV_A, FP_A, u4, "ok").await;
    env.clock.set(t0 + 4_000);
    env.ack(DEV_A, FP_A, l3, "ok").await;
    let after_tie = confirmed(&env, DEV_A).await;

    assert_eq!(
        (
            late.status,
            late.json()["status"].clone(),
            after_late,
            after_tie
        ),
        (
            StatusCode::OK,
            Value::from("ok"),
            triple("NORMAL", Some("MANUAL"), Some(t0 + 2_000)),
            triple("NORMAL", Some("MANUAL"), Some(t0 + 2_000))
        )
    );
}

/// TC-059
#[tokio::test]
async fn tc_059_an_ack_changes_only_its_own_devices_lock_state() {
    let env = LockEnv::new(at_utc(T0)).await;
    env.lock(DEV_A).await;
    deliver_and_ack(&env, DEV_A, FP_A, "LOCK").await;

    let a = confirmed(&env, DEV_A).await.0;
    let b = env.state(DEV_B).await.json();

    assert_eq!((a, b), (Value::from("LOCKED"), empty_state()));
}

/// TC-060
#[tokio::test]
async fn tc_060_an_unknown_device_has_no_lock_state() {
    let env = LockEnv::new(at_utc(T0)).await;
    // Given: the route exists, so a 404 below is about the device.
    assert_eq!(env.state(DEV_A).await.status, StatusCode::OK);

    let reply = env.state(DEV_GONE).await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

/// TC-061
#[tokio::test]
async fn tc_061_a_revoked_device_has_a_lock_state_whatever_the_header() {
    let env = LockEnv::new(at_utc(T0)).await;
    env.enrol_revoked();
    let path = format!("/policies/{DEV_REV}/lock-state");

    let plain = reply(&env.routers.panel, request(Method::GET, &path, &[], "")).await;
    let with_header = reply(
        &env.routers.panel,
        request(Method::GET, &path, &[(HEADER, FP_B)], ""),
    )
    .await;

    assert_eq!(
        (
            plain.status,
            plain.json(),
            with_header.status,
            with_header.body
        ),
        (
            StatusCode::OK,
            empty_state(),
            StatusCode::OK,
            plain.body.clone()
        )
    );
}

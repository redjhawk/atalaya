//! Restarting the server (#127): the manual order is persisted, and the
//! slot changes missed while stopped give at most one command per device at
//! start-up. The restarted server is a `Server` on the same database file,
//! with a new pool and its own clock. TC-066..TC-068.

mod common;

use atalaya_server::retention::Clock;
use common::lock::*;
use common::{FP_A, FP_B, HEADER, RunningServer, exchange_over_tcp, get_over_tcp};
use serde_json::Value;

/// Mon 5 Jan 2026, 15:00 Madrid: inside `ALLDAY` and away from its changes.
fn mon_afternoon_winter() -> i64 {
    at_utc("2026-01-05T14:00:00Z")
}

/// Starts a server on `env`'s database whose clock reads `now`.
async fn restart(env: &LockEnv, now: i64) -> RunningServer {
    RunningServer::start_with(&env.db.path, &[], Clock::manual(now))
        .await
        .0
}

/// The `LOCK`/`UNLOCK` the device receives from the restarted server.
async fn received(server: &RunningServer, device: &str, fingerprint: &str) -> Vec<(Value, Value)> {
    let (_, body) = exchange_over_tcp(
        server.device,
        "GET",
        &format!("/commands/{device}"),
        &[(HEADER, fingerprint)],
        "",
    )
    .await;
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    body["commands"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|c| c["type"] == "LOCK" || c["type"] == "UNLOCK")
        .map(|c| (c["type"].clone(), c["reason"].clone()))
        .collect()
}

async fn desired_on(server: &RunningServer, device: &str) -> Value {
    let (_, body) =
        get_over_tcp(server.panel, &format!("/policies/{device}/lock-state"), &[]).await;
    body["desired"].clone()
}

/// `ALLDAY` with a manual `UNLOCK` in force, acked.
async fn unlocked_against_allday() -> LockEnv {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.put_ok(DEV_A, &allday()).await;
    env.drain(DEV_A, FP_A).await;
    env.unlock(DEV_A).await;
    env.drain(DEV_A, FP_A).await;
    env
}

fn schedule_lock() -> Vec<(Value, Value)> {
    vec![(Value::from("LOCK"), Value::from("schedule"))]
}

/// TC-066
#[tokio::test]
async fn tc_066_a_manual_order_survives_a_restart_without_slot_change() {
    let env = unlocked_against_allday().await;

    let server = restart(&env, at_utc("2026-01-05T14:30:00Z")).await;
    let desired = desired_on(&server, DEV_A).await;
    let commands = received(&server, DEV_A, FP_A).await;
    server.stop().await;

    assert_eq!((desired, commands), (Value::from("NORMAL"), vec![]));
}

/// TC-067
#[tokio::test]
async fn tc_067_a_manual_order_ends_when_a_slot_change_passes_while_stopped() {
    let env = unlocked_against_allday().await;

    // 00:00 Madrid, a change of `ALLDAY`, passed while stopped.
    let server = restart(&env, at_utc("2026-01-05T23:00:30Z")).await;
    let desired = desired_on(&server, DEV_A).await;
    let commands = received(&server, DEV_A, FP_A).await;
    server.stop().await;

    assert_eq!(
        (desired, commands),
        (Value::from("LOCKED"), schedule_lock())
    );
}

/// TC-068
#[tokio::test]
async fn tc_068_several_missed_changes_give_one_command_per_device() {
    let env = LockEnv::new(mon_noon_winter()).await;
    for (device, fingerprint) in [(DEV_A, FP_A), (DEV_B, FP_B)] {
        env.put_ok(device, &set_of(&[NIGHT])).await;
        env.drain(device, fingerprint).await;
    }

    // Mon 22:00, Tue 07:00 and Tue 22:00 passed; Tue 23:00 Madrid.
    let server = restart(&env, at_utc("2026-01-06T22:00:00Z")).await;
    let a = received(&server, DEV_A, FP_A).await;
    let b = received(&server, DEV_B, FP_B).await;
    server.stop().await;

    assert_eq!((a, b), (schedule_lock(), schedule_lock()));
}

/// TC-068
#[tokio::test]
async fn tc_068_missed_changes_with_the_same_net_state_give_no_command() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;
    env.drain(DEV_A, FP_A).await;

    // Mon 22:00 and Tue 07:00 passed; Tue 10:00 Madrid.
    let server = restart(&env, at_utc("2026-01-06T09:00:00Z")).await;
    let desired = desired_on(&server, DEV_A).await;
    let commands = received(&server, DEV_A, FP_A).await;
    server.stop().await;

    assert_eq!((desired, commands), (Value::from("NORMAL"), vec![]));
}

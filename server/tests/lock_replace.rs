//! Replacing the schedules while an order or a state is in force (#127).
//! TC-044..TC-051.

mod common;

use axum::http::StatusCode;
use common::lock::*;
use common::{FP_A, FP_B, ack, command_id};
use serde_json::Value;

/// Mon 5 Jan 2026, 15:00 Madrid: inside `ALLDAY` and away from its changes.
fn mon_afternoon_winter() -> i64 {
    at_utc("2026-01-05T14:00:00Z")
}

/// `(type, reason, status)` of every command received, sorted by type.
fn received(commands: &[Value]) -> Vec<(Value, Value, Value)> {
    let mut seen: Vec<(Value, Value, Value)> = commands
        .iter()
        .map(|c| {
            (
                c["type"].clone(),
                c.get("reason").cloned().unwrap_or(Value::Null),
                c["status"].clone(),
            )
        })
        .collect();
    seen.sort_by_key(|(kind, _, _)| kind.to_string());
    seen
}

fn entry(kind: &str, reason: Option<&str>) -> (Value, Value, Value) {
    (
        Value::from(kind),
        reason.map_or(Value::Null, Value::from),
        Value::from("sent"),
    )
}

/// TC-044
#[tokio::test]
async fn tc_044_a_put_ends_a_manual_unlock_in_force() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.put_ok(DEV_A, &allday()).await;
    env.drain(DEV_A, FP_A).await;
    env.unlock(DEV_A).await;
    env.drain(DEV_A, FP_A).await;

    env.put_ok(DEV_A, &allday()).await;
    let desired = env.desired(DEV_A).await;
    let commands = commands_of(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (desired, received(&commands)),
        (
            Value::from("LOCKED"),
            vec![
                entry("LOCK", Some("schedule")),
                entry("RELOAD_LOCK_SCHEDULES", None)
            ]
        )
    );
}

/// TC-045
#[tokio::test]
async fn tc_045_a_put_that_covers_now_creates_a_schedule_lock() {
    let env = LockEnv::new(mon_afternoon_winter()).await;

    let put = env.put_schedules(DEV_A, &allday()).await;
    let commands = commands_of(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (put.status, received(&commands)),
        (
            StatusCode::OK,
            vec![
                entry("LOCK", Some("schedule")),
                entry("RELOAD_LOCK_SCHEDULES", None)
            ]
        )
    );
}

/// TC-046
#[tokio::test]
async fn tc_046_a_put_that_uncovers_now_creates_a_schedule_unlock() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.put_ok(DEV_A, &allday()).await;
    env.drain(DEV_A, FP_A).await;

    env.put_ok(DEV_A, EMPTY_SET).await;
    let desired = env.desired(DEV_A).await;
    let commands = commands_of(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (desired, received(&commands)),
        (
            Value::from("NORMAL"),
            vec![
                entry("RELOAD_LOCK_SCHEDULES", None),
                entry("UNLOCK", Some("schedule"))
            ]
        )
    );
}

/// TC-047
#[tokio::test]
async fn tc_047_a_put_that_keeps_the_desired_state_creates_only_the_reload() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.put_ok(DEV_A, &allday()).await;
    env.drain(DEV_A, FP_A).await;

    env.put_ok(DEV_A, &set_of(&[&daily("13:00", "16:00", true)]))
        .await;
    let still_locked = received(&env.drain(DEV_A, FP_A).await);
    env.put_ok(DEV_A, EMPTY_SET).await;
    env.drain(DEV_A, FP_A).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    let still_normal = received(&env.drain(DEV_A, FP_A).await);

    assert_eq!(
        (still_locked, still_normal),
        (
            vec![entry("RELOAD_LOCK_SCHEDULES", None)],
            vec![entry("RELOAD_LOCK_SCHEDULES", None)]
        )
    );
}

/// TC-048
#[tokio::test]
async fn tc_048_a_put_replaces_a_manual_lock_with_the_schedules_state() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.drain(DEV_A, FP_A).await;
    env.lock(DEV_A).await;
    env.drain(DEV_A, FP_A).await;

    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    let desired = env.desired(DEV_A).await;
    let commands = lock_unlock(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (desired, commands),
        (
            Value::from("NORMAL"),
            vec![kind("UNLOCK", Some("schedule"))]
        )
    );
}

/// TC-049
#[tokio::test]
async fn tc_049_one_reload_is_pending_at_a_time_and_every_accepted_put_makes_one() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    let reloads = |reply: &common::Reply| {
        commands_of(reply)
            .into_iter()
            .filter(|c| c["type"] == "RELOAD_LOCK_SCHEDULES")
            .map(|c| c["id"].as_i64().unwrap_or_default())
            .collect::<Vec<i64>>()
    };

    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    let twice = reloads(&env.commands(DEV_A, FP_A).await);
    env.put_ok(DEV_B, EMPTY_SET).await;
    let empty = reloads(&env.commands(DEV_B, FP_B).await);
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    let after_delivery = reloads(&env.commands(DEV_A, FP_A).await);

    assert!(
        twice.len() == 1
            && empty.len() == 1
            && after_delivery.len() == 1
            && after_delivery[0] != twice[0],
        "{twice:?} {empty:?} {after_delivery:?}"
    );
}

/// TC-050
#[tokio::test]
async fn tc_050_the_ack_of_a_reload_does_not_change_the_lock_state() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.put_ok(DEV_A, &allday()).await;
    let commands = commands_of(&env.commands(DEV_A, FP_A).await);
    let id_of = |type_: &str| {
        commands
            .iter()
            .find(|c| c["type"] == type_)
            .and_then(|c| c["id"].as_i64())
            .unwrap_or_default()
    };
    ack(&env.routers.device, DEV_A, FP_A, id_of("LOCK"), "ok").await;
    let before = env.state(DEV_A).await.json();

    let reload_ack = ack(
        &env.routers.device,
        DEV_A,
        FP_A,
        id_of("RELOAD_LOCK_SCHEDULES"),
        "ok",
    )
    .await;
    let after = env.state(DEV_A).await.json();

    assert_eq!(
        (before["state"].clone(), reload_ack.status, after == before),
        (Value::from("LOCKED"), StatusCode::OK, true)
    );
}

/// TC-051: the commands are created and stay pending; a manual `lock` finds
/// the pending `LOCK` (`200`, same command, `pending`).
#[tokio::test]
async fn tc_051_schedule_commands_are_created_for_a_revoked_device() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.enrol_revoked();

    env.put_ok(DEV_REV, &allday()).await;
    env.tick_at(at_utc("2026-01-05T23:00:30Z")).await;
    let desired = env.desired(DEV_REV).await;
    let manual = env.lock(DEV_REV).await;

    assert_eq!(
        (
            desired,
            manual.status,
            manual.json()["type"].clone(),
            manual.json()["status"].clone(),
            command_id(&manual) > 0
        ),
        (
            Value::from("LOCKED"),
            StatusCode::OK,
            Value::from("LOCK"),
            Value::from("pending"),
            true
        )
    );
}

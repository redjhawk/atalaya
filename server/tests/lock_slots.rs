//! Commands the server creates at slot changes (#127), with the server clock
//! driven by the test and one tick run after each move. TC-033..TC-043.
//!
//! Madrid is UTC+1 in January and UTC+2 in July. 5 January 2026 is a Monday.

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::lock::*;
use common::{FP_A, SECOND};
use serde_json::Value;

/// `MON_NIGHT` stored for `dev-a` at `now`, the `PUT`'s own commands
/// consumed and acked: state `NORMAL`.
async fn mon_night_env(now: i64) -> LockEnv {
    let env = LockEnv::new(now).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.drain(DEV_A, FP_A).await;
    env
}

/// `schedules` stored for `dev-a` at `now`, commands consumed and acked.
async fn env_with(now: i64, schedules: &[&str]) -> LockEnv {
    let env = LockEnv::new(now).await;
    env.put_ok(DEV_A, &set_of(schedules)).await;
    env.drain(DEV_A, FP_A).await;
    env
}

/// Ticks at `instant` and returns the `LOCK`/`UNLOCK` the device receives.
async fn tick_and_take(env: &LockEnv, instant: &str) -> Vec<(String, Option<String>)> {
    env.tick_at(at_utc(instant)).await;
    lock_unlock(&env.commands(DEV_A, FP_A).await)
}

/// As `tick_and_take`, acking what was received.
async fn tick_and_drain(env: &LockEnv, instant: &str) -> Vec<(String, Option<String>)> {
    env.tick_at(at_utc(instant)).await;
    let commands = env.drain(DEV_A, FP_A).await;
    commands
        .iter()
        .filter(|c| c["type"] == "LOCK" || c["type"] == "UNLOCK")
        .map(|c| {
            (
                c["type"].as_str().unwrap_or_default().to_string(),
                c["reason"].as_str().map(str::to_string),
            )
        })
        .collect()
}

fn schedule_lock() -> Vec<(String, Option<String>)> {
    vec![kind("LOCK", Some("schedule"))]
}

fn schedule_unlock() -> Vec<(String, Option<String>)> {
    vec![kind("UNLOCK", Some("schedule"))]
}

/// TC-033
#[tokio::test]
async fn tc_033_slot_changes_create_schedule_commands_without_any_request() {
    let env = mon_night_env(mon_noon_winter()).await;

    env.tick_at(at_utc("2026-01-05T21:01:00Z")).await;
    let state = env.state(DEV_A).await.json();
    let at_start = lock_unlock(&env.commands(DEV_A, FP_A).await);
    let at_end = tick_and_take(&env, "2026-01-06T06:01:00Z").await;

    assert_eq!(
        (
            at_start,
            state["desired"].clone(),
            state["state"].clone(),
            at_end
        ),
        (
            schedule_lock(),
            Value::from("LOCKED"),
            Value::from("NORMAL"),
            schedule_unlock()
        )
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_a_slot_change_command_is_pushed_over_the_open_connection() {
    let env = mon_night_env(mon_noon_winter()).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    client.expect_nothing(SECOND).await;

    env.tick_at(at_utc("2026-01-05T21:01:00Z")).await;
    let pushed = client.recv_command(SECOND).await.unwrap_or_default();

    assert_eq!(
        (
            pushed["type"].clone(),
            pushed["reason"].clone(),
            pushed["status"].clone()
        ),
        (
            Value::from("LOCK"),
            Value::from("schedule"),
            Value::from("sent")
        )
    );
}

/// TC-035
#[tokio::test]
async fn tc_035_the_schedule_follows_the_summer_offset_of_madrid() {
    let env = mon_night_env(at_utc("2026-07-06T10:00:00Z")).await;

    let seen = vec![
        tick_and_drain(&env, "2026-07-06T19:59:59Z").await,
        tick_and_drain(&env, "2026-07-06T20:00:30Z").await,
        tick_and_drain(&env, "2026-07-07T04:59:59Z").await,
        tick_and_drain(&env, "2026-07-07T05:00:30Z").await,
    ];

    assert_eq!(
        seen,
        vec![vec![], schedule_lock(), vec![], schedule_unlock()]
    );
}

/// TC-035
#[tokio::test]
async fn tc_035_the_schedule_follows_the_winter_offset_of_madrid() {
    let env = mon_night_env(mon_noon_winter()).await;

    let seen = vec![
        tick_and_drain(&env, "2026-01-05T20:00:30Z").await,
        tick_and_drain(&env, "2026-01-05T20:59:59Z").await,
        tick_and_drain(&env, "2026-01-05T21:00:30Z").await,
    ];

    assert_eq!(seen, vec![vec![], vec![], schedule_lock()]);
}

/// TC-036
#[tokio::test]
async fn tc_036_repeated_ticks_create_one_command_and_none_without_a_change() {
    let env = mon_night_env(mon_noon_winter()).await;

    env.clock.set(at_utc("2026-01-05T20:59:00Z"));
    for _ in 0..=180 {
        env.tick().await;
        env.clock.advance(Duration::from_secs(1));
    }
    let across = env.drain(DEV_A, FP_A).await;
    for _ in 0..12 {
        env.clock.advance(Duration::from_secs(600));
        env.tick().await;
    }
    let without_change = lock_unlock(&env.commands(DEV_A, FP_A).await);

    let across: Vec<(Value, Value)> = across
        .iter()
        .map(|c| (c["type"].clone(), c["reason"].clone()))
        .collect();
    assert_eq!(
        (across, without_change),
        (vec![(Value::from("LOCK"), Value::from("schedule"))], vec![])
    );
}

/// TC-037
#[tokio::test]
async fn tc_037_a_manual_unlock_suppresses_the_redundant_unlock_at_the_end() {
    let env = env_with(at_utc("2026-01-06T11:00:00Z"), &[NIGHT]).await;
    tick_and_drain(&env, "2026-01-06T21:00:30Z").await;
    env.clock.set(at_utc("2026-01-06T22:00:00Z"));
    env.unlock(DEV_A).await;
    env.drain(DEV_A, FP_A).await;

    let at_seven = tick_and_take(&env, "2026-01-07T06:00:30Z").await;
    let at_ten = tick_and_take(&env, "2026-01-07T21:00:30Z").await;

    assert_eq!((at_seven, at_ten), (vec![], schedule_lock()));
}

/// TC-038
#[tokio::test]
async fn tc_038_a_manual_lock_is_followed_by_the_unlock_at_the_end() {
    let env = env_with(at_utc("2026-01-06T11:00:00Z"), &[NIGHT]).await;
    tick_and_drain(&env, "2026-01-06T21:00:30Z").await;
    env.clock.set(at_utc("2026-01-06T22:00:00Z"));
    env.lock(DEV_A).await;
    env.drain(DEV_A, FP_A).await;

    let at_seven = tick_and_take(&env, "2026-01-07T06:01:00Z").await;

    assert_eq!(at_seven, schedule_unlock());
}

/// TC-039
#[tokio::test]
async fn tc_039_a_manual_order_ends_at_the_first_slot_change() {
    let env = env_with(at_utc("2026-01-06T11:00:00Z"), &[NIGHT]).await;
    tick_and_drain(&env, "2026-01-06T21:00:30Z").await;
    env.clock.set(at_utc("2026-01-06T22:00:00Z"));
    env.unlock(DEV_A).await;
    env.drain(DEV_A, FP_A).await;

    env.tick_at(at_utc("2026-01-07T06:00:30Z")).await;
    let after_end = env.desired(DEV_A).await;
    env.clock.set(at_utc("2026-01-07T07:00:00Z"));
    let new_order = env.lock(DEV_A).await;
    let with_new_order = env.desired(DEV_A).await;
    env.drain(DEV_A, FP_A).await;
    let next_morning = tick_and_take(&env, "2026-01-08T06:00:30Z").await;

    assert_eq!(
        (after_end, new_order.status, with_new_order, next_morning),
        (
            Value::from("NORMAL"),
            StatusCode::CREATED,
            Value::from("LOCKED"),
            schedule_unlock()
        )
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_disabled_schedules_never_end_a_manual_order() {
    let disabled = NIGHT.replace("true", "false");
    let env = env_with(mon_noon_winter(), &[&disabled]).await;
    env.lock(DEV_A).await;
    env.drain(DEV_A, FP_A).await;

    for _ in 0..28 {
        env.clock.advance(Duration::from_secs(6 * 3600));
        env.tick().await;
    }
    let desired = env.desired(DEV_A).await;
    let created = lock_unlock(&env.commands(DEV_A, FP_A).await);

    assert_eq!((desired, created), (Value::from("LOCKED"), vec![]));
}

/// TC-041
#[tokio::test]
async fn tc_041_overlapping_schedules_create_no_command_at_the_inner_change() {
    let env = env_with(
        mon_noon_winter(),
        &[
            &daily("22:00", "07:00", true),
            &daily("06:00", "08:00", true),
        ],
    )
    .await;
    tick_and_drain(&env, "2026-01-05T21:00:30Z").await;

    let at_seven = tick_and_take(&env, "2026-01-06T06:00:30Z").await;
    let at_eight = tick_and_take(&env, "2026-01-06T07:00:30Z").await;

    assert_eq!((at_seven, at_eight), (vec![], schedule_unlock()));
}

/// TC-042
#[tokio::test]
async fn tc_042_chained_schedules_create_no_command_where_they_meet() {
    let env = env_with(
        mon_noon_winter(),
        &[
            &daily("20:00", "22:00", true),
            &daily("22:00", "23:00", true),
        ],
    )
    .await;
    let at_eight = tick_and_drain(&env, "2026-01-05T19:00:30Z").await;

    let at_ten = tick_and_take(&env, "2026-01-05T21:00:30Z").await;
    let at_eleven = tick_and_take(&env, "2026-01-05T22:00:30Z").await;

    assert_eq!(
        (at_eight, at_ten, at_eleven),
        (schedule_lock(), vec![], schedule_unlock())
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_disabled_schedules_create_no_command() {
    let disabled = MON_NIGHT.replace("true", "false");
    let env = env_with(mon_noon_winter(), &[&disabled]).await;

    let at_start = tick_and_take(&env, "2026-01-05T21:00:30Z").await;
    let at_end = tick_and_take(&env, "2026-01-06T06:00:30Z").await;
    let desired = env.desired(DEV_A).await;

    assert_eq!(
        (at_start, at_end, desired),
        (vec![], vec![], Value::from("NORMAL"))
    );
}

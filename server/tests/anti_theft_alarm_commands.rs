//! The alarm commands next to the other commands (#259, server part of
//! #199): alarm commands and the other types never block each other, the
//! alarm sends no SMS, makes no call and adds no anti-theft event, and one
//! device's alarm never reaches another. TC-036..TC-038.
//!
//! The routers run in process with a manual clock; `dev-a` (`FP_A`) and
//! `dev-b` (`FP_B`) are enrolled.

mod common;

use axum::http::StatusCode;
use common::alarm::*;
use common::alerts::{A, alerts, save};
use common::anti_theft::{T0, activated, at, history, stored_events};
use common::lock::{DEV_A, DEV_B, LockEnv};
use common::{policy, put_policy, refresh};
use serde_json::{Value, json};

const OTHER_TYPES: [&str; 4] = [
    "REQUEST_LOCATION",
    "UPDATE_CALL_POLICY",
    "LOCK",
    "RELOAD_ANTI_THEFT",
];

/// Requests a location refresh, a call policy change, a lock and a change
/// of the alert numbers of `dev-a`; returns whether each answered success.
async fn request_the_other_types(env: &LockEnv) -> Vec<bool> {
    let refreshed = refresh(&env.routers.panel, DEV_A).await.status.is_success();
    let policy = put_policy(
        &env.routers.panel,
        DEV_A,
        &policy("EXPLICIT_LIST", &["+15555550101"], "ES"),
    )
    .await
    .status
    .is_success();
    let locked = env.lock(DEV_A).await.status.is_success();
    save(env, DEV_A, &[A]).await;
    vec![refreshed, policy, locked, true]
}

/// Whether `dev-a` has a pending command of each of `OTHER_TYPES`.
async fn pending_of_each_type(env: &LockEnv) -> Vec<bool> {
    let mut found = Vec::new();
    for kind in OTHER_TYPES {
        found.push(
            !env.db
                .commands_with(DEV_A, kind, "pending")
                .await
                .is_empty(),
        );
    }
    found
}

// ---------------------------------------------------------------------------
// TC-036
// ---------------------------------------------------------------------------

/// TC-036
#[tokio::test]
async fn tc_036_a_pending_sound_alarm_blocks_no_other_command() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0 + 1_000).await;

    let answered = request_the_other_types(&env).await;
    let created = pending_of_each_type(&env).await;

    assert_eq!((answered, created), (vec![true; 4], vec![true; 4]));
}

/// TC-036
#[tokio::test]
async fn tc_036_a_pending_stop_alarm_blocks_no_other_command() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    assert_eq!(env.db.commands_with(DEV_A, STOP, "pending").await.len(), 1);

    let answered = request_the_other_types(&env).await;
    let created = pending_of_each_type(&env).await;

    assert_eq!((answered, created), (vec![true; 4], vec![true; 4]));
}

/// TC-036
#[tokio::test]
async fn tc_036_pending_commands_of_other_types_block_no_sound_alarm() {
    let (env, _) = active_env().await;
    request_the_other_types(&env).await;
    assert!(
        !env.db
            .commands_with(DEV_A, "ANTI_THEFT_CHANGED", "pending")
            .await
            .is_empty(),
        "the activation notice is pending"
    );
    at(&env, T0 + 1_000);

    let reply = sound(&env, DEV_A).await;
    let sounds = env.db.commands_with(DEV_A, SOUND, "pending").await.len();

    assert_eq!((reply.status, sounds), (StatusCode::CREATED, 1));
}

/// TC-036
#[tokio::test]
async fn tc_036_pending_commands_of_other_types_block_no_stop_alarm() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    ack(&env, DEV_A, command, "ok").await;
    request_the_other_types(&env).await;
    assert_eq!(current_alarm(&env, DEV_A).await["id"], alarm["id"]);
    at(&env, T0 + 10_000);

    let reply = stop(&env, DEV_A).await;
    let stops = env.db.commands_with(DEV_A, STOP, "pending").await.len();

    assert_eq!((reply.status, stops), (StatusCode::OK, 1));
}

// ---------------------------------------------------------------------------
// TC-037
// ---------------------------------------------------------------------------

/// What the alarm must never touch: the anti-theft notices and reloads of
/// `dev-a`, its stored events, its history and its alerts.
async fn untouched(env: &LockEnv) -> (usize, usize, Vec<(String, String, i64)>, Value, Value) {
    (
        rows_of(env, DEV_A, "ANTI_THEFT_CHANGED").await.len(),
        rows_of(env, DEV_A, "RELOAD_ANTI_THEFT").await.len(),
        stored_events(&env.db.path, DEV_A).await,
        history(env, DEV_A).await.json(),
        alerts(env, DEV_A).await.json(),
    )
}

/// TC-037
#[tokio::test]
async fn tc_037_sound_and_stop_add_no_notice_reload_event_or_alert() {
    let (env, _) = active_env().await;
    let before = untouched(&env).await;

    ringing(&env, DEV_A, T0 + 1_000, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 11_000);
    ack(&env, DEV_A, command, "ok").await;
    let after = untouched(&env).await;

    assert_eq!(
        (current_alarm(&env, DEV_A).await["status"].clone(), after),
        (json!("stopped"), before)
    );
}

// ---------------------------------------------------------------------------
// TC-038
// ---------------------------------------------------------------------------

/// `dev-a` and `dev-b` active; `dev-a` sounded, acked and stopped.
async fn only_a_used() -> (LockEnv, i64) {
    let (env, _) = active_env().await;
    activated(&env, DEV_B).await;
    let (id, _) = ringing(&env, DEV_A, T0 + 1_000, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    (env, id)
}

/// TC-038
#[tokio::test]
async fn tc_038_the_other_device_has_no_alarm_and_no_alarm_command() {
    let (env, _) = only_a_used().await;

    let seen = (
        alarm(&env, DEV_B).await.json(),
        alarms(&env, DEV_B).await.json(),
        alarm_commands(&env, DEV_B).await.len(),
        delivered(&env, DEV_B, SOUND).await.len() + delivered(&env, DEV_B, STOP).await.len(),
    );

    assert_eq!(
        seen,
        (json!({ "alarm": null }), json!({ "alarms": [] }), 0, 0)
    );
}

/// TC-038
#[tokio::test]
async fn tc_038_the_alarm_commands_of_the_device_carry_only_its_alarm() {
    let (env, id) = only_a_used().await;

    let ids: Vec<Value> = delivered(&env, DEV_A, STOP)
        .await
        .iter()
        .map(|command| command["alarm_id"].clone())
        .collect();

    assert_eq!(ids, vec![json!(id)]);
}

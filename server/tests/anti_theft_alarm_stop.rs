//! Stopping the anti-theft alarm from the panel (#259, server part of
//! #199): the undelivered order stopped at once, the `STOP_ALARM` created
//! once, the `409` texts, the ack of the stop, inverted ack order and the
//! voided commands. TC-016..TC-022.
//!
//! The routers run in process with a manual clock; `dev-a` (`FP_A`) is
//! activated at `T0` and the device is simulated over HTTP.

mod common;

use axum::http::StatusCode;
use common::alarm::*;
use common::anti_theft::{T0, at, deactivate};
use common::lock::{DEV_A, LockEnv};
use common::{FP_A, reply_owned};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// TC-016
// ---------------------------------------------------------------------------

/// TC-016
#[tokio::test]
async fn tc_016_stopping_an_undelivered_alarm_stops_it_at_once_by_the_panel() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    at(&env, T0 + 2_000);

    let reply = stop(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (
            reply.status,
            body["status"].clone(),
            body["stop_reason"].clone(),
            body["ended_at"].clone(),
            body["stop_request"].clone()
        ),
        (
            StatusCode::OK,
            json!("stopped"),
            json!("panel"),
            json!(1_700_000_002_000_i64),
            Value::Null
        )
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_after_it_no_alarm_command_is_delivered() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    stopped(&env, DEV_A, T0 + 2_000).await;

    let sounds = delivered(&env, DEV_A, SOUND).await;
    let stops = rows_of(&env, DEV_A, STOP).await;

    assert_eq!((sounds.len(), stops.len()), (0, 0));
}

/// TC-016
#[tokio::test]
async fn tc_016_an_ack_of_the_voided_sound_order_is_404() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = rows_of(&env, DEV_A, SOUND).await[0].id;
    stopped(&env, DEV_A, T0 + 2_000).await;

    assert_eq!(
        ack(&env, DEV_A, command, "ok").await.status,
        StatusCode::NOT_FOUND
    );
}

// ---------------------------------------------------------------------------
// TC-017
// ---------------------------------------------------------------------------

/// The stop at `T0+300000` of the current alarm; its answer and the
/// `STOP_ALARM` commands delivered after it, as raw text.
async fn stop_at_5_min(env: &LockEnv) -> (StatusCode, Value, Value, Vec<String>) {
    let reply = stop(env, DEV_A).await;
    let body = reply.json();
    let commands = delivered_raw(env, DEV_A, STOP).await;
    (
        reply.status,
        body["status"].clone(),
        body["stop_request"].clone(),
        commands,
    )
}

fn expected_stop_of(
    alarm: i64,
    status: &str,
    commands: &[String],
) -> (StatusCode, Value, Value, Vec<String>) {
    let id = commands
        .first()
        .map(|text| common::json(text)["id"].clone())
        .unwrap_or_default();
    (
        StatusCode::OK,
        json!(status),
        stop_request("panel", 1_700_000_300_000, "pending"),
        vec![
            json!({
                "id": id,
                "type": "STOP_ALARM",
                "alarm_id": alarm,
                "status": "sent",
                "created_at": 1_700_000_300_000_i64,
            })
            .to_string(),
        ],
    )
}

/// Each raw command parsed and re-serialised, so the comparison ignores
/// spacing but not content.
fn normalised(
    seen: (StatusCode, Value, Value, Vec<String>),
) -> (StatusCode, Value, Value, Vec<String>) {
    let (status, alarm, request, commands) = seen;
    let commands = commands
        .iter()
        .map(|text| common::json(text).to_string())
        .collect();
    (status, alarm, request, commands)
}

/// TC-017
#[tokio::test]
async fn tc_017_stopping_a_ringing_alarm_creates_one_stop_alarm() {
    let (env, _) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0, T0 + 5_000).await;
    at(&env, T0 + 300_000);

    let seen = stop_at_5_min(&env).await;
    let expected = expected_stop_of(id, "ringing", &seen.3);

    assert_eq!(normalised(seen), expected);
}

/// TC-017
#[tokio::test]
async fn tc_017_the_stop_alarm_has_the_five_contract_fields_in_order() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 300_000).await;

    let keys: Vec<Vec<String>> = delivered_raw(&env, DEV_A, STOP)
        .await
        .iter()
        .map(|text| raw_keys(text))
        .collect();

    assert_eq!(keys, vec![COMMAND_KEYS.map(String::from).to_vec()]);
}

/// TC-017
#[tokio::test]
async fn tc_017_stopping_a_pending_alarm_with_a_delivered_order_creates_a_stop_alarm() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 300_000);

    let seen = stop_at_5_min(&env).await;
    let expected = expected_stop_of(alarm_id(&alarm), "pending", &seen.3);

    assert_eq!(normalised(seen), expected);
}

// ---------------------------------------------------------------------------
// TC-018
// ---------------------------------------------------------------------------

/// TC-018
#[tokio::test]
async fn tc_018_repeating_stop_while_the_stop_alarm_is_pending_changes_nothing() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    let first = stopped(&env, DEV_A, T0 + 10_000).await;
    at(&env, T0 + 11_000);

    let again = stop(&env, DEV_A).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!(
        (again.status, again.json(), stops),
        (StatusCode::OK, first, 1)
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_repeating_stop_after_the_stop_alarm_was_delivered_changes_nothing() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    deliver(&env, DEV_A, STOP).await;
    let before = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 11_000);

    let again = stop(&env, DEV_A).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!(
        (
            again.status,
            again.json(),
            before["stop_request"]["status"].clone(),
            stops
        ),
        (StatusCode::OK, before.clone(), json!("sent"), 1)
    );
}

/// TC-018
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_018_five_concurrent_stops_create_one_stop_alarm() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    at(&env, T0 + 10_000);

    let calls: Vec<_> = (0..5)
        .map(|_| {
            tokio::spawn(reply_owned(
                env.routers.panel.clone(),
                alarm_post(DEV_A, "stop"),
            ))
        })
        .collect();
    let mut statuses = Vec::new();
    for call in calls {
        statuses.push(call.await.unwrap().status);
    }
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!((statuses, stops), (vec![StatusCode::OK; 5], 1));
}

/// TC-018
#[tokio::test]
async fn tc_018_after_the_stop_alarm_fails_a_new_stop_creates_a_second_one() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 11_000);
    ack(&env, DEV_A, command, "error").await;
    at(&env, T0 + 12_000);

    let reply = stop(&env, DEV_A).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!(
        (reply.status, reply.json()["stop_request"].clone(), stops),
        (
            StatusCode::OK,
            stop_request("panel", 1_700_000_012_000, "pending"),
            2
        )
    );
}

// ---------------------------------------------------------------------------
// TC-019
// ---------------------------------------------------------------------------

/// The answer to stop, and whether the alarms and the alarm commands
/// stayed as they were.
async fn refused_stop(env: &LockEnv) -> (StatusCode, String, bool) {
    let before = (listed(env, DEV_A).await, alarm_commands(env, DEV_A).await);
    let reply = stop(env, DEV_A).await;
    let after = (listed(env, DEV_A).await, alarm_commands(env, DEV_A).await);
    (reply.status, reply.text(), before == after)
}

/// TC-019
#[tokio::test]
async fn tc_019_stop_with_the_mode_inactive_is_409_mode_not_active() {
    let env = LockEnv::new(T0).await;

    assert_eq!(
        refused_stop(&env).await,
        (StatusCode::CONFLICT, NOT_ACTIVE.to_string(), true)
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_stop_with_a_ringing_alarm_after_deactivation_is_409_mode_not_active() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    at(&env, T0 + 10_000);
    deactivate(&env, DEV_A).await;

    assert_eq!(
        refused_stop(&env).await,
        (StatusCode::CONFLICT, NOT_ACTIVE.to_string(), true)
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_stop_with_no_alarm_is_409_nothing_to_stop() {
    let (env, _) = active_env().await;

    assert_eq!(
        refused_stop(&env).await,
        (StatusCode::CONFLICT, NOTHING_TO_STOP.to_string(), true)
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_stop_with_the_current_alarm_stopped_is_409_nothing_to_stop() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    stopped(&env, DEV_A, T0 + 1_000).await;
    at(&env, T0 + 2_000);

    assert_eq!(
        refused_stop(&env).await,
        (StatusCode::CONFLICT, NOTHING_TO_STOP.to_string(), true)
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_stop_with_the_current_alarm_in_error_is_409_nothing_to_stop() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    ack(&env, DEV_A, command, "error").await;
    at(&env, T0 + 2_000);

    assert_eq!(
        refused_stop(&env).await,
        (StatusCode::CONFLICT, NOTHING_TO_STOP.to_string(), true)
    );
}

/// TC-019: the two texts differ.
#[tokio::test]
async fn tc_019_the_two_409_texts_differ() {
    assert_ne!(NOT_ACTIVE, NOTHING_TO_STOP);
    let inactive = LockEnv::new(T0).await;
    let (active, _) = active_env().await;

    let first = stop(&inactive, DEV_A).await.text();
    let second = stop(&active, DEV_A).await.text();

    assert_eq!(
        (first.as_str(), second.as_str()),
        (NOT_ACTIVE, NOTHING_TO_STOP)
    );
}

// ---------------------------------------------------------------------------
// TC-020
// ---------------------------------------------------------------------------

/// TC-020
#[tokio::test]
async fn tc_020_an_ok_ack_of_the_stop_alarm_stops_the_alarm_by_the_panel() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 300_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 310_000);

    ack(&env, DEV_A, command, "ok").await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            alarm["status"].clone(),
            alarm["stop_reason"].clone(),
            alarm["ended_at"].clone(),
            alarm["stop_request"].clone()
        ),
        (
            json!("stopped"),
            json!("panel"),
            json!(1_700_000_310_000_i64),
            stop_request("panel", 1_700_000_300_000, "ok")
        )
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_an_error_ack_of_the_stop_alarm_leaves_it_ringing() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 300_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 310_000);

    ack(&env, DEV_A, command, "error").await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            alarm["status"].clone(),
            alarm["ended_at"].clone(),
            alarm["stop_request"].clone()
        ),
        (
            json!("ringing"),
            Value::Null,
            stop_request("panel", 1_700_000_300_000, "error")
        )
    );
}

// ---------------------------------------------------------------------------
// TC-021
// ---------------------------------------------------------------------------

/// TC-021
#[tokio::test]
async fn tc_021_a_sound_ack_after_the_stop_request_makes_it_ringing_not_stopped() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let sound_command = deliver(&env, DEV_A, SOUND).await;
    stopped(&env, DEV_A, T0 + 2_000).await;
    at(&env, T0 + 3_000);

    ack(&env, DEV_A, sound_command, "ok").await;

    assert_eq!(current_alarm(&env, DEV_A).await["status"], "ringing");
}

/// TC-021
#[tokio::test]
async fn tc_021_then_the_stop_ack_stops_it_by_the_panel() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let sound_command = deliver(&env, DEV_A, SOUND).await;
    stopped(&env, DEV_A, T0 + 2_000).await;
    let stop_command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 3_000);
    ack(&env, DEV_A, sound_command, "ok").await;
    at(&env, T0 + 4_000);

    ack(&env, DEV_A, stop_command, "ok").await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (alarm["status"].clone(), alarm["stop_reason"].clone()),
        (json!("stopped"), json!("panel"))
    );
}

// ---------------------------------------------------------------------------
// TC-022
// ---------------------------------------------------------------------------

/// A ringing alarm with a pending `STOP_ALARM`, then stopped by a
/// `STOPPED` "timeout" report at `T0+20000`; the stop command id.
async fn stopped_by_report_with_pending_stop(env: &LockEnv) -> i64 {
    let (id, _) = ringing(env, DEV_A, T0, T0 + 5_000).await;
    stopped(env, DEV_A, T0 + 10_000).await;
    let command = rows_of(env, DEV_A, STOP).await[0].id;
    at(env, T0 + 20_000);
    let reply = report(env, DEV_A, Some(FP_A), &stopped_body(id, "timeout")).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    at(env, T0 + 30_000);
    command
}

/// TC-022
#[tokio::test]
async fn tc_022_a_pending_stop_alarm_of_a_reported_stop_is_not_delivered() {
    let (env, _) = active_env().await;
    stopped_by_report_with_pending_stop(&env).await;

    assert_eq!(delivered(&env, DEV_A, STOP).await, Vec::<Value>::new());
}

/// TC-022
#[tokio::test]
async fn tc_022_an_ack_of_the_voided_stop_alarm_is_404_and_the_alarm_keeps_its_end() {
    let (env, _) = active_env().await;
    let command = stopped_by_report_with_pending_stop(&env).await;

    let reply = ack(&env, DEV_A, command, "ok").await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            alarm["status"].clone(),
            alarm["stop_reason"].clone(),
            alarm["ended_at"].clone()
        ),
        (
            StatusCode::NOT_FOUND,
            json!("stopped"),
            json!("timeout"),
            json!(1_700_000_020_000_i64)
        )
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_a_pending_stop_alarm_of_an_alarm_gone_to_error_is_voided() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let sound_command = deliver(&env, DEV_A, SOUND).await;
    stopped(&env, DEV_A, T0 + 2_000).await;
    let stop_command = rows_of(&env, DEV_A, STOP).await[0].id;
    at(&env, T0 + 3_000);
    ack(&env, DEV_A, sound_command, "error").await;

    let listed = delivered(&env, DEV_A, STOP).await.len();
    let reply = ack(&env, DEV_A, stop_command, "ok").await;
    let status = current_alarm(&env, DEV_A).await["status"].clone();

    assert_eq!(
        (listed, reply.status, status),
        (0, StatusCode::NOT_FOUND, json!("error"))
    );
}

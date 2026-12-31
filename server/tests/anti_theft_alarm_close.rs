//! The alarm when the anti-theft mode closes (#259, server part of #199):
//! an undelivered order is stopped `mode_ended`, an active alarm gets a
//! `STOP_ALARM` from the server once, the close and its effect are atomic,
//! the expiry adds no `ANTI_THEFT_CHANGED`, and a terminal alarm never
//! changes. TC-023..TC-029.
//!
//! The routers run in process with a manual clock; the expiry pass is driven
//! by the test, and a `Server` runs in process for the pass at startup.

mod common;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::alarm::*;
use common::anti_theft::{HOUR, T0, at, current, deactivate, expire, stored_activations};
use common::lock::{DEV_A, LockEnv};
use common::{FP_A, RunningServer, get_over_tcp};
use serde_json::{Value, json};

const CHANGED: &str = "ANTI_THEFT_CHANGED";
const RELOAD: &str = "RELOAD_ANTI_THEFT";

fn end_of(alarm: &Value) -> (Value, Value, Value) {
    (
        alarm["status"].clone(),
        alarm["stop_reason"].clone(),
        alarm["ended_at"].clone(),
    )
}

/// The status of `alarm` and its `stop_request`.
fn stop_state(alarm: &Value) -> (Value, Value) {
    (alarm["status"].clone(), alarm["stop_request"].clone())
}

// ---------------------------------------------------------------------------
// TC-023
// ---------------------------------------------------------------------------

/// TC-023
#[tokio::test]
async fn tc_023_deactivating_stops_an_undelivered_alarm_mode_ended_at_the_close() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0 + 1_000).await;
    at(&env, T0 + 120_000);

    let reply = deactivate(&env, DEV_A).await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (reply.status, end_of(&alarm)),
        (
            StatusCode::OK,
            (
                json!("stopped"),
                json!("mode_ended"),
                json!(1_700_000_120_000_i64)
            )
        )
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_after_the_close_the_order_is_not_delivered_and_its_ack_is_404() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0 + 1_000).await;
    let command = rows_of(&env, DEV_A, SOUND).await[0].id;
    at(&env, T0 + 120_000);
    deactivate(&env, DEV_A).await;

    let listed = delivered(&env, DEV_A, SOUND).await.len();
    let reply = ack(&env, DEV_A, command, "ok").await;

    assert_eq!((listed, reply.status), (0, StatusCode::NOT_FOUND));
}

// ---------------------------------------------------------------------------
// TC-024
// ---------------------------------------------------------------------------

/// TC-024
#[tokio::test]
async fn tc_024_the_expiry_of_the_mode_stops_an_undelivered_alarm_at_its_end() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0 + HOUR - 60_000).await;
    at(&env, T0 + HOUR);

    expire(&env).await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        end_of(&alarm),
        (
            json!("stopped"),
            json!("mode_ended"),
            json!(1_700_003_600_000_i64)
        )
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_the_expiry_creates_no_anti_theft_changed() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0 + HOUR - 60_000).await;
    let before = rows_of(&env, DEV_A, CHANGED).await.len();
    at(&env, T0 + HOUR);

    expire(&env).await;
    let after = rows_of(&env, DEV_A, CHANGED).await.len();

    assert_eq!(after, before);
}

/// TC-024
#[tokio::test]
async fn tc_024_an_expiry_found_at_server_start_stops_the_alarm_at_the_mode_end() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0 + HOUR - 60_000).await;
    let (server, _) =
        RunningServer::start_with(&env.db.path, &[], Clock::manual(T0 + HOUR + 5 * MIN)).await;

    let (status, body) = get_over_tcp(server.panel, "/anti-theft/dev-a/alarm", &[]).await;
    server.stop().await;

    assert_eq!(
        (status.contains(" 200 "), end_of(&body["alarm"])),
        (
            true,
            (
                json!("stopped"),
                json!("mode_ended"),
                json!(1_700_003_600_000_i64)
            )
        )
    );
}

// ---------------------------------------------------------------------------
// TC-025
// ---------------------------------------------------------------------------

/// TC-025
#[tokio::test]
async fn tc_025_deactivating_with_a_ringing_alarm_creates_a_server_stop_alarm() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    at(&env, T0 + 100_000);

    deactivate(&env, DEV_A).await;
    let alarm = current_alarm(&env, DEV_A).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!(
        (stop_state(&alarm), stops),
        (
            (
                json!("ringing"),
                stop_request("server", 1_700_000_100_000, "pending")
            ),
            1
        )
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_the_ok_ack_of_the_server_stop_alarm_stops_it_mode_ended() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    at(&env, T0 + 100_000);
    deactivate(&env, DEV_A).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 110_000);

    ack(&env, DEV_A, command, "ok").await;

    assert_eq!(
        end_of(&current_alarm(&env, DEV_A).await),
        (
            json!("stopped"),
            json!("mode_ended"),
            json!(1_700_000_110_000_i64)
        )
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_deactivating_with_a_delivered_pending_order_creates_a_server_stop_alarm() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 100_000);

    deactivate(&env, DEV_A).await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        stop_state(&alarm),
        (
            json!("pending"),
            stop_request("server", 1_700_000_100_000, "pending")
        )
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_the_expiry_with_a_ringing_alarm_creates_a_server_stop_alarm_at_the_end() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0 + HOUR - 120_000, T0 + HOUR - 60_000).await;
    at(&env, T0 + HOUR + 10_000);

    expire(&env).await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        stop_state(&alarm),
        (
            json!("ringing"),
            stop_request("server", 1_700_003_600_000, "pending")
        )
    );
}

// ---------------------------------------------------------------------------
// TC-026
// ---------------------------------------------------------------------------

/// TC-026
#[tokio::test]
async fn tc_026_a_pending_panel_stop_alarm_gets_no_second_one_on_close() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    at(&env, T0 + 20_000);

    deactivate(&env, DEV_A).await;
    let alarm = current_alarm(&env, DEV_A).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!(
        (alarm["stop_request"].clone(), stops),
        (stop_request("panel", 1_700_000_010_000, "pending"), 1)
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_a_sent_panel_stop_alarm_gets_no_second_one_and_its_ack_reason_is_panel() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 20_000);
    deactivate(&env, DEV_A).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();
    at(&env, T0 + 30_000);

    ack(&env, DEV_A, command, "ok").await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!((stops, alarm["stop_reason"].clone()), (1, json!("panel")));
}

// ---------------------------------------------------------------------------
// TC-027
// ---------------------------------------------------------------------------

/// TC-027
#[tokio::test]
async fn tc_027_a_failed_close_leaves_the_mode_open_and_no_stop_alarm() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    env.db.execute(STOP_FAULT).await;
    at(&env, T0 + 100_000);

    let reply = deactivate(&env, DEV_A).await;
    let still_open = current(&env, DEV_A).await.json()["activation"].is_object();
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!(
        (reply.status, still_open, stops),
        (StatusCode::SERVICE_UNAVAILABLE, true, 0)
    );
}

/// TC-027
#[tokio::test]
async fn tc_027_once_the_fault_is_lifted_the_close_and_the_stop_alarm_come_together() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    env.db.execute(STOP_FAULT).await;
    at(&env, T0 + 100_000);
    deactivate(&env, DEV_A).await;
    env.db.execute(REMOVE_STOP_FAULT).await;
    at(&env, T0 + 110_000);

    let reply = deactivate(&env, DEV_A).await;
    let closed = current(&env, DEV_A).await.json()["activation"].is_null();
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!((reply.status, closed, stops), (StatusCode::OK, true, 1));
}

/// TC-027
#[tokio::test]
async fn tc_027_a_failed_expiry_pass_leaves_the_activation_open_then_retries() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0 + HOUR - 120_000, T0 + HOUR - 60_000).await;
    env.db.execute(STOP_FAULT).await;
    at(&env, T0 + HOUR);
    expire(&env).await;
    let failed = (
        stored_activations(&env.db.path, DEV_A).await[0].ended_at,
        rows_of(&env, DEV_A, STOP).await.len(),
    );
    env.db.execute(REMOVE_STOP_FAULT).await;
    at(&env, T0 + HOUR + 30_000);

    expire(&env).await;
    let retried = (
        stored_activations(&env.db.path, DEV_A).await[0].ended_at,
        rows_of(&env, DEV_A, STOP).await.len(),
    );

    assert_eq!((failed, retried), ((None, 0), (Some(1_700_003_600_000), 1)));
}

// ---------------------------------------------------------------------------
// TC-028
// ---------------------------------------------------------------------------

/// TC-028
#[tokio::test]
async fn tc_028_the_expiry_of_a_ringing_alarm_creates_a_stop_alarm_and_no_anti_theft_changed() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0 + HOUR - 120_000, T0 + HOUR - 60_000).await;
    let changed_before = rows_of(&env, DEV_A, CHANGED).await.len();
    at(&env, T0 + HOUR);

    expire(&env).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();
    let changed_after = rows_of(&env, DEV_A, CHANGED).await.len();

    assert_eq!((stops, changed_after), (1, changed_before));
}

/// TC-028
#[tokio::test]
async fn tc_028_the_alarm_commands_add_no_reload_anti_theft() {
    // The activation and the expiry each record one RELOAD_ANTI_THEFT (the
    // activation's is delivered by `ringing` first); sounding and stopping
    // the alarm add none.
    let env = LockEnv::new(T0).await;
    let reloads_before = rows_of(&env, DEV_A, RELOAD).await.len();
    common::anti_theft::activated(&env, DEV_A).await;
    ringing(&env, DEV_A, T0 + HOUR - 120_000, T0 + HOUR - 60_000).await;
    at(&env, T0 + HOUR);
    expire(&env).await;

    let reloads = rows_of(&env, DEV_A, RELOAD).await.len() - reloads_before;

    assert_eq!(reloads, 2);
}

// ---------------------------------------------------------------------------
// TC-029
// ---------------------------------------------------------------------------

/// TC-029
#[tokio::test]
async fn tc_029_a_stopped_alarm_never_changes_on_close_report_or_stale_ack() {
    let (env, _) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 20_000);
    ack(&env, DEV_A, command, "ok").await;
    let stopped_end = end_of(&current_alarm(&env, DEV_A).await);

    let mut seen = Vec::new();
    at(&env, T0 + 30_000);
    deactivate(&env, DEV_A).await;
    seen.push(end_of(&current_alarm(&env, DEV_A).await));
    at(&env, T0 + 40_000);
    report(&env, DEV_A, Some(FP_A), &stopped_body(id, "timeout")).await;
    seen.push(end_of(&current_alarm(&env, DEV_A).await));
    at(&env, T0 + 50_000);
    ack(&env, DEV_A, command, "error").await;
    seen.push(end_of(&current_alarm(&env, DEV_A).await));

    let expected = (
        json!("stopped"),
        json!("panel"),
        json!(1_700_000_020_000_i64),
    );
    assert_eq!((stopped_end, seen), (expected.clone(), vec![expected; 3]));
}

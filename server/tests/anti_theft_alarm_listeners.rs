//! Listener separation and deletion of the alarm (#259, server part of
//! #199): the four panel routes do not exist on the device API and the
//! report route does not exist on the panel, the retention purge keeps the
//! alarms, and the device deletion removes them. TC-044..TC-046, TC-068.
//!
//! The routers run in process with a manual clock on a temporary database.

mod common;

use std::time::Duration;

use atalaya_server::Config;
use axum::http::{Method, StatusCode};
use common::alarm::*;
use common::anti_theft::{T0, activated, at};
use common::lock::{DEV_A, DEV_B, LockEnv};
use common::{D, Db, FP_A, FP_B, HEADER, NAME, delete, request};
use serde_json::json;

/// The four panel routes of `dev-a` as device API requests, with `fp-a`
/// in the header when `with_header`.
fn on_device_api(with_header: bool) -> Vec<axum::http::Request<axum::body::Body>> {
    let headers: Vec<(&str, &str)> = if with_header {
        vec![(HEADER, FP_A)]
    } else {
        vec![]
    };
    vec![
        request(Method::POST, "/anti-theft/dev-a/alarm/sound", &headers, ""),
        request(Method::POST, "/anti-theft/dev-a/alarm/stop", &headers, ""),
        request(Method::GET, "/anti-theft/dev-a/alarm", &headers, ""),
        request(Method::GET, "/anti-theft/dev-a/alarms", &headers, ""),
    ]
}

// ---------------------------------------------------------------------------
// TC-044, TC-068
// ---------------------------------------------------------------------------

/// TC-044
#[tokio::test]
async fn tc_044_the_panel_routes_are_404_on_the_device_api_with_or_without_header() {
    let (env, _) = active_env().await;

    let mut statuses = Vec::new();
    for with_header in [true, false] {
        for request in on_device_api(with_header) {
            statuses.push(env.device_api(request).await.status);
        }
    }

    assert_eq!(statuses, vec![StatusCode::NOT_FOUND; 8]);
}

/// TC-044
#[tokio::test]
async fn tc_044_the_device_api_creates_no_alarm_and_no_command() {
    let (env, _) = active_env().await;
    let before = env.db.all_rows().await;

    for with_header in [true, false] {
        for request in on_device_api(with_header) {
            env.device_api(request).await;
        }
    }

    assert_eq!(env.db.all_rows().await, before);
}

/// TC-044
#[tokio::test]
async fn tc_044_the_same_four_routes_work_on_the_panel() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);

    let mut statuses = Vec::new();
    for (_, request) in panel_requests(DEV_A) {
        statuses.push(env.panel(request).await.status);
    }

    assert_eq!(
        statuses,
        vec![
            StatusCode::CREATED,
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::OK
        ]
    );
}

/// TC-068 contract: both listeners.
#[tokio::test]
async fn tc_068_contract_routes_exist_only_on_their_listener() {
    let (env, _) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0, T0 + 5_000).await;

    let mut statuses = Vec::new();
    for request in on_device_api(true) {
        statuses.push(env.device_api(request).await.status);
    }
    statuses.push(
        env.panel(report_request(
            DEV_A,
            Some(FP_A),
            &stopped_body(id, "timeout"),
        ))
        .await
        .status,
    );

    assert_eq!(statuses, vec![StatusCode::NOT_FOUND; 5]);
}

// ---------------------------------------------------------------------------
// TC-045
// ---------------------------------------------------------------------------

/// TC-045
#[tokio::test]
async fn tc_045_the_report_route_is_404_on_the_panel_and_the_alarm_keeps_ringing() {
    let (env, _) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0, T0 + 5_000).await;

    let with = env
        .panel(report_request(
            DEV_A,
            Some(FP_A),
            &stopped_body(id, "timeout"),
        ))
        .await
        .status;
    let without = env
        .panel(report_request(DEV_A, None, &stopped_body(id, "timeout")))
        .await
        .status;
    let status = current_alarm(&env, DEV_A).await["status"].clone();

    assert_eq!(
        (with, without, status),
        (
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND,
            json!("ringing")
        )
    );
}

/// TC-045
#[tokio::test]
async fn tc_045_the_same_report_works_on_the_device_api() {
    let (env, _) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0, T0 + 5_000).await;

    let reply = report(&env, DEV_A, Some(FP_A), &stopped_body(id, "timeout")).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, report_answer(id, "stopped"))
    );
}

// ---------------------------------------------------------------------------
// TC-046
// ---------------------------------------------------------------------------

/// `dev-a` and `dev-b` enrolled ten days before `T0`, both activated at
/// `T0`; `dev-a` with three alarms (one stopped by the panel, one stopped by
/// a report with two PIN failures, one pending) and `dev-b` with one.
async fn with_alarms() -> LockEnv {
    let db = Db::migrated().await;
    db.insert_device(DEV_A, NAME, Some(FP_A), Some(T0 - 10 * D), None)
        .await;
    db.insert_device(DEV_B, NAME, Some(FP_B), Some(T0 - 10 * D), None)
        .await;
    let zone = Config::from_lookup(|_| None).unwrap().timezone;
    let env = LockEnv::on(db, T0, zone).await;
    activated(&env, DEV_A).await;
    activated(&env, DEV_B).await;

    sounded(&env, DEV_A, T0).await;
    stopped(&env, DEV_A, T0 + 1_000).await;
    let (id, _) = ringing(&env, DEV_A, T0 + 2_000, T0 + 3_000).await;
    report(&env, DEV_A, Some(FP_A), &pin_body(id, T0 + 4_000)).await;
    report(&env, DEV_A, Some(FP_A), &pin_body(id, T0 + 5_000)).await;
    at(&env, T0 + 6_000);
    report(&env, DEV_A, Some(FP_A), &stopped_body(id, "pin")).await;
    sounded(&env, DEV_A, T0 + 7_000).await;
    sounded(&env, DEV_B, T0 + 8_000).await;
    env
}

/// Runs the retention purge at `T0 + 8 days` with the 7-day retention.
async fn purge(env: &LockEnv) {
    atalaya_server::retention::purge(&env.db.pool, T0 + 8 * D, Duration::from_secs(7 * 86_400))
        .await
        .expect("the purge runs");
}

/// Deletes `dev-a` with the existing deletion at `T0 + 8 days`.
async fn delete_a(env: &LockEnv) {
    at(env, T0 + 8 * D);
    env.db.set_last_contact(DEV_A, None).await;
    let reply = delete(&env.routers.panel, DEV_A).await;
    assert!(reply.status.is_success(), "deleted: {}", reply.text());
}

/// TC-046
#[tokio::test]
async fn tc_046_the_retention_purge_keeps_the_alarms() {
    let env = with_alarms().await;
    let before = listed(&env, DEV_A).await;

    purge(&env).await;
    let after = listed(&env, DEV_A).await;

    assert_eq!((after.len(), after), (3, before));
}

/// TC-046
#[tokio::test]
async fn tc_046_the_deletion_removes_every_alarm_row_of_the_device() {
    let env = with_alarms().await;
    purge(&env).await;

    delete_a(&env).await;
    let left = env.db.tables_with_rows_of(DEV_A).await;
    let pin_rows = env
        .db
        .all_rows()
        .await
        .get("anti_theft_alarm_pin_failures")
        .cloned()
        .unwrap_or_default();

    assert_eq!((left, pin_rows), (Vec::<String>::new(), vec![]));
}

/// TC-046
#[tokio::test]
async fn tc_046_a_device_added_again_with_the_same_id_has_no_alarm() {
    let env = with_alarms().await;
    delete_a(&env).await;
    env.db.cli().enrol(DEV_A, NAME, FP_A);

    let seen = (
        alarms(&env, DEV_A).await.json(),
        alarm(&env, DEV_A).await.json(),
    );

    assert_eq!(seen, (json!({ "alarms": [] }), json!({ "alarm": null })));
}

/// TC-046
#[tokio::test]
async fn tc_046_the_other_device_keeps_its_alarm() {
    let env = with_alarms().await;
    let before: Vec<i64> = listed(&env, DEV_B).await.iter().map(alarm_id).collect();

    delete_a(&env).await;
    let after: Vec<i64> = listed(&env, DEV_B).await.iter().map(alarm_id).collect();

    assert_eq!((before.len(), after), (1, before.clone()));
}

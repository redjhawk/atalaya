//! The panel queries of the alarm (#259, server part of #199):
//! `GET /anti-theft/{device}/alarm` and `…/alarms`, their order, the latest
//! `stop_request`, unknown and revoked devices, and the `503` of every route
//! with its atomicity. TC-039..TC-043, TC-064.
//!
//! The routers run in process with a manual clock; `dev-a` (`FP_A`) and
//! `dev-b` (`FP_B`) are enrolled.

mod common;

use axum::http::{Method, StatusCode};
use common::alarm::*;
use common::anti_theft::{T0, activated, at, current, deactivate, history};
use common::lock::{DEV_A, LockEnv, keys};
use common::{FP_A, FP_B, FP_C, HEADER, NAME, request};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// TC-039
// ---------------------------------------------------------------------------

/// TC-039
#[tokio::test]
async fn tc_039_with_no_alarm_the_query_is_alarm_null() {
    let (env, _) = active_env().await;

    let reply = alarm(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({ "alarm": null }))
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_the_query_follows_each_effect() {
    let (env, _) = active_env().await;
    let created = sounded(&env, DEV_A, T0).await;
    let after_sound = current_alarm(&env, DEV_A).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 5_000);
    ack(&env, DEV_A, command, "ok").await;
    let after_ack = current_alarm(&env, DEV_A).await;
    let id = alarm_id(&created);
    report(&env, DEV_A, Some(FP_A), &pin_body(id, 1_700_000_006_000)).await;
    let after_pin = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 7_000);
    report(&env, DEV_A, Some(FP_A), &stopped_body(id, "pin")).await;
    let after_report = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            after_sound == created,
            (
                after_ack["status"].clone(),
                after_ack["started_at"].clone(),
                after_ack["ends_at"].clone()
            ),
            after_pin["pin_failures"].clone(),
            (
                after_report["status"].clone(),
                after_report["stop_reason"].clone(),
                after_report["ended_at"].clone()
            )
        ),
        (
            true,
            (
                json!("ringing"),
                json!(1_700_000_005_000_i64),
                json!(1_700_000_905_000_i64)
            ),
            pin_failures(&[1_700_000_006_000]),
            (json!("stopped"), json!("pin"), json!(1_700_000_007_000_i64))
        )
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_headers_and_body_of_the_query_are_ignored() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let plain = alarm(&env, DEV_A).await;

    let decorated = env
        .panel(request(
            Method::GET,
            "/anti-theft/dev-a/alarm",
            &[(HEADER, FP_B)],
            "garbage",
        ))
        .await;

    assert_eq!(
        (decorated.status, decorated.json()),
        (StatusCode::OK, plain.json())
    );
}

// ---------------------------------------------------------------------------
// TC-040
// ---------------------------------------------------------------------------

/// Four alarms over two activations: at `T0` and `T0+1000` on the first,
/// two at `T0+2000` on the second; each stopped by the panel except the
/// last. Returns the ids in creation order and both activation ids.
async fn four_alarms() -> (LockEnv, Vec<i64>, i64, i64) {
    let (env, first) = active_env().await;
    let mut ids = Vec::new();
    ids.push(alarm_id(&sounded(&env, DEV_A, T0).await));
    stopped(&env, DEV_A, T0 + 500).await;
    ids.push(alarm_id(&sounded(&env, DEV_A, T0 + 1_000).await));
    stopped(&env, DEV_A, T0 + 1_500).await;
    deactivate(&env, DEV_A).await;
    at(&env, T0 + 1_800);
    let second = activated(&env, DEV_A).await["id"]
        .as_i64()
        .unwrap_or_default();
    ids.push(alarm_id(&sounded(&env, DEV_A, T0 + 2_000).await));
    stopped(&env, DEV_A, T0 + 2_000).await;
    ids.push(alarm_id(&sounded(&env, DEV_A, T0 + 2_000).await));
    (env, ids, first, second)
}

/// TC-040
#[tokio::test]
async fn tc_040_the_list_is_newest_first_with_ties_by_id_descending() {
    let (env, ids, _, _) = four_alarms().await;

    let order: Vec<i64> = listed(&env, DEV_A).await.iter().map(alarm_id).collect();

    assert_eq!(order, vec![ids[3], ids[2], ids[1], ids[0]]);
}

/// TC-040
#[tokio::test]
async fn tc_040_each_listed_alarm_has_its_activation_and_the_panel_as_requester() {
    let (env, _, first, second) = four_alarms().await;

    let seen: Vec<(Value, Value, Value)> = listed(&env, DEV_A)
        .await
        .iter()
        .map(|alarm| {
            (
                alarm["activation_id"].clone(),
                alarm["requested_by"].clone(),
                alarm["requested_at"].clone(),
            )
        })
        .collect();

    assert_eq!(
        seen,
        vec![
            (json!(second), json!("panel"), json!(1_700_000_002_000_i64)),
            (json!(second), json!("panel"), json!(1_700_000_002_000_i64)),
            (json!(first), json!("panel"), json!(1_700_000_001_000_i64)),
            (json!(first), json!("panel"), json!(1_700_000_000_000_i64)),
        ]
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_every_listed_alarm_has_the_eleven_keys() {
    let (env, _, _, _) = four_alarms().await;
    let mut sorted = KEYS.map(String::from).to_vec();
    sorted.sort();

    let shapes: Vec<Vec<String>> = listed(&env, DEV_A).await.iter().map(keys).collect();

    assert_eq!(shapes, vec![sorted; 4]);
}

/// TC-040
#[tokio::test]
async fn tc_040_with_no_alarm_the_list_is_empty() {
    let (env, _) = active_env().await;

    let reply = alarms(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({ "alarms": [] }))
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_the_activation_objects_keep_their_six_keys() {
    let (env, _, _, _) = four_alarms().await;
    let six: Vec<String> = [
        "end_reason",
        "ended_at",
        "ends_at",
        "events",
        "id",
        "started_at",
    ]
    .map(String::from)
    .to_vec();

    let shown = keys(&current(&env, DEV_A).await.json()["activation"]);
    let listed: Vec<Vec<String>> = history(&env, DEV_A).await.json()["activations"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(keys)
        .collect();

    assert_eq!((shown, listed), (six.clone(), vec![six; 2]));
}

/// TC-040
#[tokio::test]
async fn tc_040_the_queries_change_nothing() {
    let (env, _, _, _) = four_alarms().await;
    let before = env.db.all_rows().await;

    alarm(&env, DEV_A).await;
    alarms(&env, DEV_A).await;

    assert_eq!(env.db.all_rows().await, before);
}

// ---------------------------------------------------------------------------
// TC-041
// ---------------------------------------------------------------------------

/// TC-041
#[tokio::test]
async fn tc_041_a_failed_panel_stop_shows_as_stop_request_error() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 11_000);
    ack(&env, DEV_A, command, "error").await;

    let shown = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (shown["status"].clone(), shown["stop_request"].clone()),
        (
            json!("ringing"),
            stop_request("panel", 1_700_000_010_000, "error")
        )
    );
}

/// TC-041
#[tokio::test]
async fn tc_041_a_second_stop_makes_stop_request_the_latest() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    stopped(&env, DEV_A, T0 + 10_000).await;
    let command = deliver(&env, DEV_A, STOP).await;
    at(&env, T0 + 11_000);
    ack(&env, DEV_A, command, "error").await;
    stopped(&env, DEV_A, T0 + 20_000).await;

    let shown = current_alarm(&env, DEV_A).await;

    assert_eq!(
        shown["stop_request"].clone(),
        stop_request("panel", 1_700_000_020_000, "pending")
    );
}

// ---------------------------------------------------------------------------
// TC-042, TC-064
// ---------------------------------------------------------------------------

/// TC-042
#[tokio::test]
async fn tc_042_an_unknown_device_is_404_device_not_found_on_the_four_routes() {
    let (env, _) = active_env().await;

    let mut seen = Vec::new();
    for (name, request) in panel_requests("ghost") {
        seen.push((name, status_text(&env.panel(request).await)));
    }

    let expected: Vec<(&str, (StatusCode, String))> = ["sound", "stop", "alarm", "alarms"]
        .into_iter()
        .map(|name| (name, (StatusCode::NOT_FOUND, DEVICE_NOT_FOUND.to_string())))
        .collect();
    assert_eq!(seen, expected);
}

/// TC-042
#[tokio::test]
async fn tc_042_an_unknown_device_creates_nothing() {
    let (env, _) = active_env().await;
    let before = env.db.all_rows().await;

    for (_, request) in panel_requests("ghost") {
        env.panel(request).await;
    }

    assert_eq!(env.db.all_rows().await, before);
}

/// A device without fingerprint (`dev-c`) and a revoked one (`dev-d`),
/// neither in anti-theft mode; the status of each route for each.
async fn not_unknown() -> Vec<(&'static str, Vec<StatusCode>)> {
    let env = LockEnv::new(T0).await;
    env.db
        .insert_device("dev-c", NAME, None, Some(T0), None)
        .await;
    env.db.cli().enrol("dev-d", NAME, FP_C);
    env.revoke("dev-d");
    let mut seen = Vec::new();
    for device in ["dev-c", "dev-d"] {
        let mut statuses = Vec::new();
        for (_, request) in panel_requests(device) {
            statuses.push(env.panel(request).await.status);
        }
        seen.push((device, statuses));
    }
    seen
}

/// TC-042
#[tokio::test]
async fn tc_042_devices_without_fingerprint_or_revoked_are_known() {
    let expected = vec![
        StatusCode::CONFLICT,
        StatusCode::CONFLICT,
        StatusCode::OK,
        StatusCode::OK,
    ];

    assert_eq!(
        not_unknown().await,
        vec![("dev-c", expected.clone()), ("dev-d", expected)]
    );
}

/// TC-042: a revoked device in anti-theft mode can still be sounded.
#[tokio::test]
async fn tc_042_a_revoked_device_in_anti_theft_mode_can_be_sounded() {
    let (env, _) = active_env().await;
    env.revoke(DEV_A);
    at(&env, T0 + 1_000);

    assert_eq!(sound(&env, DEV_A).await.status, StatusCode::CREATED);
}

/// TC-064 contract: the panel routes' error bodies, byte for byte.
#[tokio::test]
async fn tc_064_contract_panel_routes_errors() {
    let inactive = LockEnv::new(T0).await;
    let (active, _) = active_env().await;

    let seen = vec![
        status_text(&sound(&inactive, DEV_A).await),
        status_text(&stop(&inactive, DEV_A).await),
        status_text(&stop(&active, DEV_A).await),
    ];

    assert_eq!(
        seen,
        vec![
            (
                StatusCode::CONFLICT,
                "el modo antirrobo no está activo\n".to_string()
            ),
            (
                StatusCode::CONFLICT,
                "el modo antirrobo no está activo\n".to_string()
            ),
            (
                StatusCode::CONFLICT,
                "no hay alarma que parar\n".to_string()
            ),
        ]
    );
}

/// TC-064 contract: `ghost` is `404 device not found` on the four routes.
#[tokio::test]
async fn tc_064_contract_unknown_device_on_the_four_routes() {
    let (env, _) = active_env().await;

    let mut bodies = Vec::new();
    for (_, request) in panel_requests("ghost") {
        let reply = env.panel(request).await;
        bodies.push((reply.status, reply.body));
    }

    assert_eq!(
        bodies,
        vec![(StatusCode::NOT_FOUND, b"device not found\n".to_vec()); 4]
    );
}

/// TC-064 contract: a database failure is `503` on the four routes.
#[tokio::test]
async fn tc_064_contract_database_failure_on_the_four_routes() {
    let (env, _) = active_env().await;
    env.db.pool.close().await;

    let mut bodies = Vec::new();
    for (_, request) in panel_requests(DEV_A) {
        let reply = env.panel(request).await;
        bodies.push((reply.status, reply.body));
    }

    assert_eq!(
        bodies,
        vec![
            (
                StatusCode::SERVICE_UNAVAILABLE,
                b"database unavailable\n".to_vec()
            );
            4
        ]
    );
}

// ---------------------------------------------------------------------------
// TC-043
// ---------------------------------------------------------------------------

/// TC-043
#[tokio::test]
async fn tc_043_with_the_database_closed_every_alarm_route_is_503() {
    let (env, _) = active_env().await;
    let (id, command) = ringing(&env, DEV_A, T0, T0 + 5_000).await;
    env.db.pool.close().await;

    let mut statuses = Vec::new();
    for (_, request) in panel_requests(DEV_A) {
        statuses.push(env.panel(request).await.status);
    }
    statuses.push(ack(&env, DEV_A, command, "ok").await.status);
    statuses.push(
        report(&env, DEV_A, Some(FP_A), &stopped_body(id, "pin"))
            .await
            .status,
    );

    assert_eq!(statuses, vec![StatusCode::SERVICE_UNAVAILABLE; 6]);
}

/// TC-043
#[tokio::test]
async fn tc_043_a_failed_sound_leaves_no_alarm_without_its_order() {
    let (env, _) = active_env().await;
    env.db.execute(SOUND_FAULT).await;
    at(&env, T0 + 1_000);

    let reply = sound(&env, DEV_A).await;
    env.db.execute(REMOVE_SOUND_FAULT).await;

    assert_eq!(
        (reply.status, listed(&env, DEV_A).await),
        (StatusCode::SERVICE_UNAVAILABLE, vec![])
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_a_failed_stop_leaves_no_stop_request_and_no_stop_alarm() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0, T0 + 5_000).await;
    env.db.execute(STOP_FAULT).await;
    at(&env, T0 + 10_000);

    let reply = stop(&env, DEV_A).await;
    env.db.execute(REMOVE_STOP_FAULT).await;
    let shown = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            shown["stop_request"].clone(),
            rows_of(&env, DEV_A, STOP).await.len()
        ),
        (StatusCode::SERVICE_UNAVAILABLE, Value::Null, 0)
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_a_failed_ack_leaves_the_order_sent_and_the_alarm_pending() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    env.db.execute(ALARM_UPDATE_FAULT).await;
    at(&env, T0 + 5_000);

    let reply = ack(&env, DEV_A, command, "ok").await;
    env.db.execute(REMOVE_ALARM_UPDATE_FAULT).await;
    let order = rows_of(&env, DEV_A, SOUND).await[0].status.clone();
    let status = current_alarm(&env, DEV_A).await["status"].clone();

    assert_eq!(
        (reply.status, order, status),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "sent".to_string(),
            json!("pending")
        )
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_a_failed_report_leaves_the_alarm_unchanged() {
    let (env, _) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0, T0 + 5_000).await;
    let before = current_alarm(&env, DEV_A).await;
    env.db.execute(ALARM_UPDATE_FAULT).await;
    env.db.execute(PIN_FAULT).await;
    at(&env, T0 + 10_000);

    let stopped = report(&env, DEV_A, Some(FP_A), &stopped_body(id, "pin")).await;
    let pin = report(&env, DEV_A, Some(FP_A), &pin_body(id, T0 + 9_000)).await;
    env.db.execute(REMOVE_ALARM_UPDATE_FAULT).await;
    env.db.execute(REMOVE_PIN_FAULT).await;

    assert_eq!(
        (
            stopped.status,
            pin.status,
            current_alarm(&env, DEV_A).await == before
        ),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::SERVICE_UNAVAILABLE,
            true
        )
    );
}

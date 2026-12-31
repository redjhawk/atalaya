//! The device reports of the alarm (#259, server part of #199):
//! `POST /anti-theft-alarm/{device}/reports` with `STOPPED` and
//! `PIN_FAILED`, their effects and idempotency, body validation and its size
//! limit, the indistinguishable `404`, and the shared `401` checked before
//! the body. TC-030..TC-035, TC-058..TC-063.
//!
//! The routers run in process with a manual clock; `dev-a` (`FP_A`) and
//! `dev-b` (`FP_B`) are enrolled, `dev-a` is activated at `T0`.

mod common;

use axum::http::StatusCode;
use common::alarm::*;
use common::anti_theft::{T0, activated, at};
use common::lock::{DEV_A, DEV_B, LockEnv};
use common::{FP_A, FP_B, FP_F, Reply, VALID, padded, post};
use serde_json::{Value, json};

fn end_of(alarm: &Value) -> (Value, Value, Value) {
    (
        alarm["status"].clone(),
        alarm["stop_reason"].clone(),
        alarm["ended_at"].clone(),
    )
}

/// A report of `dev-a` with `FP_A`.
async fn send(env: &LockEnv, body: &str) -> Reply {
    report(env, DEV_A, Some(FP_A), body).await
}

/// `(status, JSON body)`.
fn answer(reply: &Reply) -> (StatusCode, Value) {
    (reply.status, reply.json())
}

/// A ringing alarm of `dev-a` (sounded at `T0`, acked at `T0+5000`); its id.
async fn ringing_a(env: &LockEnv) -> i64 {
    ringing(env, DEV_A, T0, T0 + 5_000).await.0
}

// ---------------------------------------------------------------------------
// TC-030
// ---------------------------------------------------------------------------

/// TC-030
#[tokio::test]
async fn tc_030_a_stopped_timeout_report_answers_the_alarm_id_and_stopped() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    at(&env, T0 + 900_000);

    let reply = send(&env, &stopped_body(id, "timeout")).await;

    assert_eq!(
        answer(&reply),
        (StatusCode::OK, report_answer(id, "stopped"))
    );
}

/// TC-030
#[tokio::test]
async fn tc_030_the_report_stops_the_alarm_with_its_reason_at_the_report_time() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    at(&env, T0 + 900_000);
    send(&env, &stopped_body(id, "timeout")).await;

    assert_eq!(
        end_of(&current_alarm(&env, DEV_A).await),
        (
            json!("stopped"),
            json!("timeout"),
            json!(1_700_000_900_000_i64)
        )
    );
}

/// TC-030
#[tokio::test]
async fn tc_030_the_reasons_pin_and_mode_ended_are_stored_as_sent() {
    let mut reasons = Vec::new();
    for reason in ["pin", "mode_ended"] {
        let (env, _) = active_env().await;
        let id = ringing_a(&env).await;
        at(&env, T0 + 60_000);
        send(&env, &stopped_body(id, reason)).await;
        reasons.push(current_alarm(&env, DEV_A).await["stop_reason"].clone());
    }

    assert_eq!(reasons, vec![json!("pin"), json!("mode_ended")]);
}

/// TC-030
#[tokio::test]
async fn tc_030_a_pending_alarm_with_a_delivered_order_is_stopped_by_the_report() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 60_000);

    let reply = send(&env, &stopped_body(alarm_id(&alarm), "pin")).await;

    assert_eq!(
        (answer(&reply), end_of(&current_alarm(&env, DEV_A).await)),
        (
            (StatusCode::OK, report_answer(alarm_id(&alarm), "stopped")),
            (json!("stopped"), json!("pin"), json!(1_700_000_060_000_i64))
        )
    );
}

// ---------------------------------------------------------------------------
// TC-031
// ---------------------------------------------------------------------------

/// TC-031
#[tokio::test]
async fn tc_031_a_second_stopped_report_answers_stopped_and_the_first_reason_wins() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    at(&env, T0 + 60_000);
    send(&env, &stopped_body(id, "pin")).await;
    at(&env, T0 + 70_000);

    let reply = send(&env, &stopped_body(id, "timeout")).await;

    assert_eq!(
        (answer(&reply), end_of(&current_alarm(&env, DEV_A).await)),
        (
            (StatusCode::OK, report_answer(id, "stopped")),
            (json!("stopped"), json!("pin"), json!(1_700_000_060_000_i64))
        )
    );
}

/// TC-031
#[tokio::test]
async fn tc_031_a_stopped_report_on_an_alarm_in_error_is_409_and_changes_nothing() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    ack(&env, DEV_A, command, "error").await;
    let before = current_alarm(&env, DEV_A).await;

    let reply = send(&env, &stopped_body(alarm_id(&alarm), "pin")).await;

    assert_eq!(
        (
            status_text(&reply),
            current_alarm(&env, DEV_A).await == before
        ),
        ((StatusCode::CONFLICT, STATUS_CONFLICT.to_string()), true)
    );
}

/// TC-031
#[tokio::test]
async fn tc_031_a_stopped_report_on_an_undelivered_alarm_is_409_and_changes_nothing() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    let before = current_alarm(&env, DEV_A).await;

    let reply = send(&env, &stopped_body(alarm_id(&alarm), "pin")).await;

    assert_eq!(
        (
            status_text(&reply),
            current_alarm(&env, DEV_A).await == before
        ),
        ((StatusCode::CONFLICT, STATUS_CONFLICT.to_string()), true)
    );
}

// ---------------------------------------------------------------------------
// TC-032
// ---------------------------------------------------------------------------

/// TC-032
#[tokio::test]
async fn tc_032_pin_failures_are_stored_once_ascending_and_answer_ringing() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;

    let answers = vec![
        answer(&send(&env, &pin_body(id, 1_700_000_100_000)).await),
        answer(&send(&env, &pin_body(id, 1_700_000_100_000)).await),
        answer(&send(&env, &pin_body(id, 1_700_000_050_000)).await),
    ];
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (
            answers,
            alarm["pin_failures"].clone(),
            alarm["status"].clone()
        ),
        (
            vec![(StatusCode::OK, report_answer(id, "ringing")); 3],
            pin_failures(&[1_700_000_050_000, 1_700_000_100_000]),
            json!("ringing")
        )
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_a_pin_failure_on_a_stopped_alarm_is_accepted_and_answers_stopped() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    at(&env, T0 + 60_000);
    send(&env, &stopped_body(id, "timeout")).await;

    let reply = send(&env, &pin_body(id, 1_700_000_030_000)).await;
    let alarm = current_alarm(&env, DEV_A).await;

    assert_eq!(
        (answer(&reply), alarm["pin_failures"].clone()),
        (
            (StatusCode::OK, report_answer(id, "stopped")),
            pin_failures(&[1_700_000_030_000])
        )
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_a_pin_failure_on_an_undelivered_alarm_is_409_and_changes_nothing() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    let before = current_alarm(&env, DEV_A).await;

    let reply = send(&env, &pin_body(alarm_id(&alarm), 1_700_000_030_000)).await;

    assert_eq!(
        (
            status_text(&reply),
            current_alarm(&env, DEV_A).await == before
        ),
        ((StatusCode::CONFLICT, STATUS_CONFLICT.to_string()), true)
    );
}

// ---------------------------------------------------------------------------
// TC-033
// ---------------------------------------------------------------------------

/// The invalid bodies of TC-033 for alarm `id`.
fn invalid_bodies(id: i64) -> Vec<String> {
    vec![
        "not json".to_string(),
        "{}".to_string(),
        json!({ "type": "STOPPED", "alarm_id": 0, "reason": "pin" }).to_string(),
        json!({ "type": "STOPPED", "alarm_id": -1, "reason": "pin" }).to_string(),
        json!({ "type": "STOPPED", "alarm_id": id.to_string(), "reason": "pin" }).to_string(),
        json!({ "type": "STOPPED", "alarm_id": 1.5, "reason": "pin" }).to_string(),
        json!({ "type": "RESTART", "alarm_id": id }).to_string(),
        json!({ "type": "STOPPED", "alarm_id": id }).to_string(),
        stopped_body(id, "panel"),
        stopped_body(id, "expired_undelivered"),
        stopped_body(id, "x"),
        json!({ "type": "PIN_FAILED", "alarm_id": id }).to_string(),
        json!({ "type": "PIN_FAILED", "alarm_id": id, "at": -1 }).to_string(),
        json!({ "type": "PIN_FAILED", "alarm_id": id, "at": "t" }).to_string(),
        json!({ "type": "PIN_FAILED", "alarm_id": id, "at": 1.5 }).to_string(),
    ]
}

/// TC-033
#[tokio::test]
async fn tc_033_every_invalid_body_is_400_invalid_report() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;

    let mut wrong = Vec::new();
    for body in invalid_bodies(id) {
        let seen = status_text(&send(&env, &body).await);
        if seen != (StatusCode::BAD_REQUEST, INVALID_REPORT.to_string()) {
            wrong.push((body, seen));
        }
    }

    assert!(wrong.is_empty(), "not 400 invalid report: {wrong:#?}");
}

/// TC-033
#[tokio::test]
async fn tc_033_invalid_bodies_change_nothing() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    let before = current_alarm(&env, DEV_A).await;

    for body in invalid_bodies(id) {
        send(&env, &body).await;
    }

    assert_eq!(current_alarm(&env, DEV_A).await, before);
}

/// TC-033: `at` 0 is accepted.
#[tokio::test]
async fn tc_033_a_pin_failure_at_0_is_accepted() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;

    let reply = send(&env, &pin_body(id, 0)).await;

    assert_eq!(
        answer(&reply),
        (StatusCode::OK, report_answer(id, "ringing"))
    );
}

// ---------------------------------------------------------------------------
// TC-034
// ---------------------------------------------------------------------------

/// `dev-a` and `dev-b` active, `dev-b` with a ringing alarm; its id.
async fn alarm_of_b() -> (LockEnv, i64) {
    let (env, _) = active_env().await;
    activated(&env, DEV_B).await;
    let (id, _) = ringing(&env, DEV_B, T0, T0 + 5_000).await;
    (env, id)
}

/// TC-034
#[tokio::test]
async fn tc_034_an_alarm_of_another_device_and_a_missing_one_get_the_same_404() {
    let (env, id) = alarm_of_b().await;

    let foreign = status_text(&send(&env, &stopped_body(id, "pin")).await);
    let missing = status_text(&send(&env, &stopped_body(99_999, "pin")).await);

    assert_eq!(
        (foreign.clone(), missing),
        (
            (StatusCode::NOT_FOUND, ALARM_NOT_FOUND.to_string()),
            foreign
        )
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_the_alarm_of_the_other_device_is_unchanged() {
    let (env, id) = alarm_of_b().await;
    let before = current_alarm(&env, DEV_B).await;

    send(&env, &stopped_body(id, "pin")).await;
    send(&env, &pin_body(id, 1_700_000_030_000)).await;

    assert_eq!(current_alarm(&env, DEV_B).await, before);
}

// ---------------------------------------------------------------------------
// TC-035
// ---------------------------------------------------------------------------

/// `(path device, fingerprint)` of each identity fault.
const FAULTS: [(&str, Option<&str>); 4] = [
    (DEV_A, None),
    (DEV_A, Some(FP_F)),
    (DEV_A, Some(FP_B)),
    ("ghost", Some(FP_A)),
];

/// `(status, body)` of the report and of the telemetry with the same fault.
async fn both(env: &LockEnv, device: &str, fp: Option<&str>, body: &str) -> (Reply, Reply) {
    (
        report(env, device, fp, body).await,
        post(&env.routers.device, device, fp, VALID).await,
    )
}

fn same_401(pair: &(Reply, Reply)) -> bool {
    let (report, telemetry) = pair;
    report.status == StatusCode::UNAUTHORIZED
        && telemetry.status == StatusCode::UNAUTHORIZED
        && report.body == telemetry.body
}

/// TC-035
#[tokio::test]
async fn tc_035_each_identity_fault_is_the_401_of_telemetry() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;

    let mut wrong = Vec::new();
    for (device, fp) in FAULTS {
        let pair = both(&env, device, fp, &stopped_body(id, "pin")).await;
        if !same_401(&pair) {
            wrong.push((device, fp, pair.0.status, pair.0.text()));
        }
    }

    assert!(wrong.is_empty(), "not the telemetry 401: {wrong:#?}");
}

/// TC-035
#[tokio::test]
async fn tc_035_a_revoked_device_gets_the_401_of_telemetry() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    env.revoke(DEV_A);

    let pair = both(&env, DEV_A, Some(FP_A), &stopped_body(id, "pin")).await;

    assert!(same_401(&pair), "{} {:?}", pair.0.status, pair.0.text());
}

/// TC-035
#[tokio::test]
async fn tc_035_an_invalid_body_with_a_bad_identity_is_still_401() {
    let (env, _) = active_env().await;
    ringing_a(&env).await;

    let mut statuses = Vec::new();
    for (device, fp) in FAULTS {
        statuses.push(report(&env, device, fp, "not json").await.status);
    }

    assert_eq!(statuses, vec![StatusCode::UNAUTHORIZED; 4]);
}

/// TC-035
#[tokio::test]
async fn tc_035_rejected_identities_change_nothing() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    let before = current_alarm(&env, DEV_A).await;

    for (device, fp) in FAULTS {
        report(&env, device, fp, &stopped_body(id, "pin")).await;
    }

    assert_eq!(current_alarm(&env, DEV_A).await, before);
}

/// TC-035
#[tokio::test]
async fn tc_035_a_valid_report_leaves_the_last_contact_unchanged() {
    let (env, _) = active_env().await;
    let id = ringing_a(&env).await;
    env.db.set_last_contact(DEV_A, Some(T0 + 1_000)).await;

    let reply = send(&env, &pin_body(id, 1_700_000_030_000)).await;
    let last = env.db.last_contact(DEV_A).await;

    assert_eq!(
        (reply.status, last),
        (StatusCode::OK, Some(1_700_000_001_000))
    );
}

// ---------------------------------------------------------------------------
// TC-058 .. TC-063: contract
// ---------------------------------------------------------------------------

/// A ringing alarm as in the contract example (sound at `1700000001000`,
/// ack at `1700000005000`); its id.
async fn contract_ringing(env: &LockEnv) -> i64 {
    ringing(env, DEV_A, 1_700_000_001_000, 1_700_000_005_000)
        .await
        .0
}

/// TC-058 contract: PIN_FAILED report, twice.
#[tokio::test]
async fn tc_058_contract_pin_failed_report() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;
    let body = format!(r#"{{"type":"PIN_FAILED","alarm_id":{id},"at":1700000100000}}"#);

    let first = answer(&send(&env, &body).await);
    let second = answer(&send(&env, &body).await);
    let failures = current_alarm(&env, DEV_A).await["pin_failures"].clone();

    assert_eq!(
        (first, second, failures),
        (
            (
                StatusCode::OK,
                json!({ "alarm_id": id, "status": "ringing" })
            ),
            (
                StatusCode::OK,
                json!({ "alarm_id": id, "status": "ringing" })
            ),
            json!([{ "at": 1_700_000_100_000_i64 }])
        )
    );
}

/// TC-059 contract: STOPPED report, twice.
#[tokio::test]
async fn tc_059_contract_stopped_report() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;
    let body = format!(r#"{{"type":"STOPPED","alarm_id":{id},"reason":"timeout"}}"#);

    let first = answer(&send(&env, &body).await);
    let second = answer(&send(&env, &body).await);
    let reason = current_alarm(&env, DEV_A).await["stop_reason"].clone();

    assert_eq!(
        (first, second, reason),
        (
            (
                StatusCode::OK,
                json!({ "alarm_id": id, "status": "stopped" })
            ),
            (
                StatusCode::OK,
                json!({ "alarm_id": id, "status": "stopped" })
            ),
            json!("timeout")
        )
    );
}

/// TC-060 contract: report `reason` "panel".
#[tokio::test]
async fn tc_060_contract_report_reason_panel_is_400() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;
    let before = current_alarm(&env, DEV_A).await;

    let reply = send(
        &env,
        &format!(r#"{{"type":"STOPPED","alarm_id":{id},"reason":"panel"}}"#),
    )
    .await;

    assert_eq!(
        (
            reply.status,
            reply.body.clone(),
            current_alarm(&env, DEV_A).await == before
        ),
        (StatusCode::BAD_REQUEST, b"invalid report\n".to_vec(), true)
    );
}

/// TC-061 contract: report on an unknown alarm and on another device's.
#[tokio::test]
async fn tc_061_contract_report_on_unknown_alarm() {
    let (env, b_alarm) = alarm_of_b().await;

    let missing = send(&env, r#"{"type":"STOPPED","alarm_id":99,"reason":"pin"}"#).await;
    let foreign = send(&env, &stopped_body(b_alarm, "pin")).await;

    assert_eq!(
        (
            (missing.status, missing.body),
            (foreign.status, foreign.body)
        ),
        (
            (StatusCode::NOT_FOUND, b"alarm not found\n".to_vec()),
            (StatusCode::NOT_FOUND, b"alarm not found\n".to_vec())
        )
    );
}

/// TC-062 contract: `STOPPED` on an alarm in `error`.
#[tokio::test]
async fn tc_062_contract_stopped_on_error_is_409() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    ack(&env, DEV_A, command, "error").await;

    let reply = send(&env, &stopped_body(alarm_id(&alarm), "timeout")).await;

    assert_eq!(
        status_text(&reply),
        (StatusCode::CONFLICT, "status conflict\n".to_string())
    );
}

/// TC-062 contract: `PIN_FAILED` on a pending alarm with undelivered order.
#[tokio::test]
async fn tc_062_contract_pin_failed_on_undelivered_is_409() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0).await;

    let reply = send(&env, &pin_body(alarm_id(&alarm), T0)).await;

    assert_eq!(
        status_text(&reply),
        (StatusCode::CONFLICT, "status conflict\n".to_string())
    );
}

/// TC-062 contract: an unknown `type`.
#[tokio::test]
async fn tc_062_contract_unknown_type_is_400() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;

    let reply = send(
        &env,
        &json!({ "type": "RESTART", "alarm_id": id }).to_string(),
    )
    .await;

    assert_eq!(
        status_text(&reply),
        (StatusCode::BAD_REQUEST, "invalid report\n".to_string())
    );
}

/// TC-062 contract: no fingerprint header, as `POST /telemetry/dev-a`.
#[tokio::test]
async fn tc_062_contract_no_fingerprint_is_the_telemetry_401() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;

    let pair = both(&env, DEV_A, None, &stopped_body(id, "pin")).await;

    assert!(same_401(&pair), "{} {:?}", pair.0.status, pair.0.text());
}

/// TC-062 contract: a database failure.
#[tokio::test]
async fn tc_062_contract_database_failure_is_503() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;
    env.db.pool.close().await;

    let reply = send(&env, &stopped_body(id, "pin")).await;

    assert_eq!(
        status_text(&reply),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database unavailable\n".to_string()
        )
    );
}

/// TC-063 contract: a 65536-byte body is processed.
#[tokio::test]
async fn tc_063_contract_a_64_kib_report_is_processed() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;

    let reply = send(&env, &padded(&stopped_body(id, "timeout"), 65_536)).await;

    assert_eq!(
        answer(&reply),
        (StatusCode::OK, report_answer(id, "stopped"))
    );
}

/// TC-063 contract: a 65537-byte body is rejected and changes nothing.
#[tokio::test]
async fn tc_063_contract_a_report_over_64_kib_is_rejected() {
    let (env, _) = active_env().await;
    let id = contract_ringing(&env).await;
    let before = current_alarm(&env, DEV_A).await;

    let reply = send(&env, &padded(&stopped_body(id, "timeout"), 65_537)).await;

    assert_eq!(
        (
            reply.status.is_client_error(),
            current_alarm(&env, DEV_A).await == before
        ),
        (true, true)
    );
}

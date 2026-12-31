//! The device's reply, `POST /device-info/{device}/replies` on the device API
//! (#263, server part of #204): it answers the pending request, never
//! touches the contact or the telemetry, voids an undelivered command, keeps
//! the first reply, validates the body before looking the request up, and
//! checks the identity as telemetry does. Both routers in process with a
//! manual clock. TC-026..TC-035.

mod common;

use axum::http::StatusCode;
use common::anti_theft::{HOUR, T0, activated, at, deactivate, id_of, ok};
use common::device_info::*;
use common::lock::{DEV_A, DEV_B, DEV_GONE, DEV_REV, LockEnv};
use common::{FP_A, FP_B, FP_C, FP_F, Reply, VALID, get, post};
use serde_json::{Value, json};

const MIN: i64 = 60_000;

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `dev-a` active since `T0` with its request pending; the activation's id
/// and the request's id. The clock is then at `T0 + 1 min`.
async fn pending() -> (LockEnv, i64, i64) {
    let env = env().await;
    let activation = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    let request = current_id(&env, DEV_A).await;
    at(&env, T0 + MIN);
    (env, activation, request)
}

fn status_and_text(reply: &Reply) -> (StatusCode, String) {
    (reply.status, reply.text())
}

// ---------------------------------------------------------------------------
// TC-026 to TC-029
// ---------------------------------------------------------------------------

/// TC-026
#[tokio::test]
async fn tc_026_a_reply_changes_neither_the_contact_nor_the_fixes_nor_the_samples() {
    let (env, _, request) = pending().await;
    let batch = common::batch(&[common::fix("fix-r")], &[common::sample("s-r")]);
    post(&env.routers.device, DEV_A, Some(FP_A), &batch).await;
    let before = env.db.stored(DEV_A).await;
    at(&env, T0 + 5 * MIN);

    let reply = send_reply(&env, DEV_A, FP_A, &full(request)).await;

    assert_eq!(
        (reply.status, env.db.stored(DEV_A).await),
        (StatusCode::CREATED, before)
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_a_reply_does_not_change_the_device_state_shown_by_the_panel() {
    let (env, _, request) = pending().await;
    post(&env.routers.device, DEV_A, Some(FP_A), VALID).await;
    let before = env.panel(get("/status/dev-a", &[])).await.json();
    at(&env, T0 + 5 * MIN);

    answered(&env, DEV_A, FP_A, &full(request)).await;

    assert_eq!(env.panel(get("/status/dev-a", &[])).await.json(), before);
}

/// TC-027
#[tokio::test]
async fn tc_027_a_reply_before_delivery_voids_the_command() {
    let (env, _, request) = pending().await;
    let command = info_commands(&env, DEV_A)
        .await
        .first()
        .map(|command| command.id)
        .unwrap_or_default();

    let reply = send_reply(&env, DEV_A, FP_A, &full(request)).await;
    let listed = deliver_infos(&env, DEV_A, FP_A).await;
    let acked = env.ack(DEV_A, FP_A, command, "ok").await.status;

    assert_eq!(
        (
            reply.status,
            current_request(&env, DEV_A).await["status"].clone(),
            listed,
            acked
        ),
        (
            StatusCode::CREATED,
            json!("answered"),
            vec![],
            StatusCode::NOT_FOUND
        )
    );
}

/// TC-028
#[tokio::test]
async fn tc_028_a_reply_after_delivery_keeps_the_command_and_its_later_ack_works() {
    let (env, _, request) = pending().await;
    let command = deliver_info(&env, DEV_A, FP_A).await;

    let reply = send_reply(&env, DEV_A, FP_A, &full(request)).await;
    let acked = env.ack(DEV_A, FP_A, command, "ok").await;

    assert_eq!(
        (
            reply.status,
            acked.status,
            acked.json()["status"].clone(),
            current_request(&env, DEV_A).await["status"].clone()
        ),
        (
            StatusCode::CREATED,
            StatusCode::OK,
            json!("ok"),
            json!("answered")
        )
    );
}

/// TC-028
#[tokio::test]
async fn tc_028_an_error_ack_after_the_reply_leaves_the_request_answered() {
    let (env, _, request) = pending().await;
    let command = deliver_info(&env, DEV_A, FP_A).await;
    answered(&env, DEV_A, FP_A, &full(request)).await;

    let acked = env.ack(DEV_A, FP_A, command, "error").await.status;

    assert_eq!(
        (acked, current_request(&env, DEV_A).await["status"].clone()),
        (StatusCode::OK, json!("answered"))
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_a_reply_after_the_mode_ended_has_no_activation() {
    let (env, _, request) = pending().await;
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 3 * HOUR);

    let reply = answered(&env, DEV_A, FP_A, &full(request)).await;
    let id = reply["id"].as_i64().unwrap_or_default();

    assert_eq!(
        (reply.clone(), last_reply(&env, DEV_A).await),
        (
            stored(id, request, None, T0 + 3 * HOUR, &full_data()),
            reply
        )
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_a_reply_while_a_newer_activation_is_current_gets_its_id() {
    let (env, first, request) = pending().await;
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 2 * MIN);
    let second = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    at(&env, T0 + 3 * MIN);

    let reply = answered(&env, DEV_A, FP_A, &full(request)).await;

    assert_eq!(
        (reply["activation_id"].clone(), second != first),
        (json!(second), true)
    );
}

// ---------------------------------------------------------------------------
// TC-030, TC-031
// ---------------------------------------------------------------------------

/// TC-030
#[tokio::test]
async fn tc_030_a_repeated_reply_returns_the_first_one_with_200() {
    let (env, _, request) = pending().await;
    let first = answered(&env, DEV_A, FP_A, &full(request)).await;
    at(&env, T0 + 2 * MIN);
    let mut other = full(request);
    other["battery"] = json!({"level": 10, "charging": false});

    let again = send_reply(&env, DEV_A, FP_A, &other).await;

    assert_eq!(
        (again.status, again.json(), replies(&env, DEV_A).await.len()),
        (StatusCode::OK, first, 1)
    );
}

/// TC-031
#[tokio::test]
async fn tc_031_a_reply_to_a_request_in_error_answers_409_and_stores_nothing() {
    let (env, _, request) = pending().await;
    fail_current(&env, DEV_A, FP_A).await;

    let reply = send_reply(&env, DEV_A, FP_A, &full(request)).await;

    assert_eq!(
        (
            status_and_text(&reply),
            current_request(&env, DEV_A).await["status"].clone(),
            replies(&env, DEV_A).await
        ),
        (
            (StatusCode::CONFLICT, CONFLICT.to_string()),
            json!("error"),
            vec![]
        )
    );
}

// ---------------------------------------------------------------------------
// TC-032: validation
// ---------------------------------------------------------------------------

fn text(length: usize) -> String {
    "x".repeat(length)
}

/// Every invalid body of TC-032 for `request`.
fn invalid_bodies(request: i64) -> Vec<String> {
    let with = |path: &str, value: Value| common::set(bare(request), path, value).to_string();
    let mut bodies = vec![
        "{".to_string(),
        "[]".to_string(),
        "null".to_string(),
        "\"text\"".to_string(),
        "{}".to_string(),
        json!({"request_id": 0}).to_string(),
        json!({"request_id": -1}).to_string(),
        json!({"request_id": 1.5}).to_string(),
        json!({"request_id": request.to_string()}).to_string(),
        json!({"request_id": null}).to_string(),
        with("battery", json!([])),
        with("battery", json!(5)),
        with("network", json!("mobile")),
        with("sim", json!([true])),
    ];
    for level in [json!(101), json!(-1), json!("57"), json!(57.5)] {
        bodies.push(with("battery", json!({ "level": level })));
    }
    bodies.push(with("battery", json!({"charging": "yes"})));
    bodies.push(with("network", json!({"type": "ethernet"})));
    for generation in ["6G", "4g"] {
        bodies.push(with(
            "network",
            json!({"type": "mobile", "generation": generation}),
        ));
    }
    bodies.push(with("network", json!({"type": "wifi", "generation": "4G"})));
    bodies.push(with("network", json!({"type": null, "generation": "4G"})));
    bodies.push(with("network", json!({"generation": "4G"})));
    for operator in [json!(""), json!(text(65)), json!(5)] {
        bodies.push(with("operator", operator));
    }
    for iccid in [json!(""), json!(text(33))] {
        bodies.push(with("sim", json!({ "iccid": iccid })));
    }
    bodies.push(with("sim", json!({ "number": text(33) })));
    for imei in [json!(""), json!(text(33))] {
        bodies.push(with("imei", imei));
    }
    bodies.push(with("sim", json!({"inserted": false, "iccid": ICCID})));
    bodies.push(with("sim", json!({"inserted": false, "number": NUMBER})));
    bodies.push(with("sim", json!({"inserted": "yes"})));
    bodies
}

/// TC-032
#[tokio::test]
async fn tc_032_every_invalid_body_answers_400_invalid_reply() {
    let (env, _, request) = pending().await;

    let mut accepted = Vec::new();
    for body in invalid_bodies(request) {
        let reply = post_reply(&env, DEV_A, Some(FP_A), &body).await;
        if status_and_text(&reply) != (StatusCode::BAD_REQUEST, INVALID.to_string()) {
            accepted.push((body, reply.status, reply.text()));
        }
    }

    assert!(
        accepted.is_empty(),
        "not rejected as invalid: {accepted:#?}"
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_invalid_bodies_leave_the_request_pending_and_store_nothing() {
    let (env, _, request) = pending().await;
    let before = current_request(&env, DEV_A).await;

    for body in invalid_bodies(request) {
        post_reply(&env, DEV_A, Some(FP_A), &body).await;
    }

    assert_eq!(
        (
            current_request(&env, DEV_A).await,
            replies(&env, DEV_A).await
        ),
        (before, vec![])
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_the_valid_boundaries_are_accepted() {
    let (env, _, _) = pending().await;
    let boundaries = [
        ("battery", json!({"level": 0})),
        ("battery", json!({"level": 100})),
        ("operator", json!(text(1))),
        ("operator", json!(text(64))),
        ("sim", json!({"iccid": text(32)})),
        ("sim", json!({"number": text(32)})),
        ("imei", json!(text(32))),
        ("sim", json!({"inserted": false, "iccid": null})),
        ("network", json!({"type": "wifi"})),
        ("operator", json!("ñ".repeat(64))),
    ];

    let mut refused = Vec::new();
    for (field, value) in boundaries {
        let request = current_id(&env, DEV_A).await;
        let body = common::set(bare(request), field, value.clone());
        let reply = send_reply(&env, DEV_A, FP_A, &body).await;
        if reply.status != StatusCode::CREATED {
            refused.push((field, value, reply.status, reply.text()));
        }
        ask(&env, DEV_A).await;
    }

    assert!(refused.is_empty(), "valid boundaries refused: {refused:#?}");
}

// ---------------------------------------------------------------------------
// TC-033 to TC-035: look-up and identity
// ---------------------------------------------------------------------------

/// TC-033
#[tokio::test]
async fn tc_033_an_unknown_request_and_another_devices_answer_the_same_404() {
    let (env, _, _) = pending().await;
    activated(&env, DEV_B).await;
    let other = current_id(&env, DEV_B).await;

    let unknown = send_reply(&env, DEV_A, FP_A, &full(99_999)).await;
    let foreign = send_reply(&env, DEV_A, FP_A, &full(other)).await;

    assert_eq!(
        (
            (unknown.status, unknown.body.clone()),
            (foreign.status, foreign.body.clone()),
            current_request(&env, DEV_B).await["status"].clone()
        ),
        (
            (StatusCode::NOT_FOUND, NOT_FOUND.as_bytes().to_vec()),
            (StatusCode::NOT_FOUND, NOT_FOUND.as_bytes().to_vec()),
            json!("pending")
        )
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_an_invalid_body_with_an_unknown_request_is_400_not_404() {
    let (env, _, _) = pending().await;

    let reply = send_reply(
        &env,
        DEV_A,
        FP_A,
        &json!({"request_id": 99_999, "battery": {"level": 101}}),
    )
    .await;

    assert_eq!(
        status_and_text(&reply),
        (StatusCode::BAD_REQUEST, INVALID.to_string())
    );
}

/// The identity cases of TC-035 as `(device, fingerprint)`.
fn identity_cases() -> Vec<(&'static str, Option<&'static str>)> {
    vec![
        (DEV_A, None),
        (DEV_A, Some(FP_F)),
        (DEV_A, Some(FP_B)),
        (DEV_GONE, Some(FP_A)),
        (DEV_REV, Some(FP_C)),
    ]
}

/// TC-035
#[tokio::test]
async fn tc_035_identity_failures_answer_401_exactly_as_telemetry() {
    let (env, _, request) = pending().await;
    env.enrol_revoked();

    let mut differing = Vec::new();
    for (device, fingerprint) in identity_cases() {
        let telemetry = post(&env.routers.device, device, fingerprint, VALID).await;
        for body in [full(request).to_string(), "{".to_string()] {
            let reply = post_reply(&env, device, fingerprint, &body).await;
            let same =
                (reply.status, reply.body.clone()) == (telemetry.status, telemetry.body.clone());
            if !same || reply.status != StatusCode::UNAUTHORIZED {
                differing.push((device, fingerprint, body, reply.status, reply.text()));
            }
        }
    }

    assert!(differing.is_empty(), "not as telemetry: {differing:#?}");
}

/// TC-035
#[tokio::test]
async fn tc_035_identity_failures_change_nothing() {
    let (env, _, request) = pending().await;
    env.enrol_revoked();
    let before = (
        current_request(&env, DEV_A).await,
        env.db.last_contact(DEV_A).await,
    );

    for (device, fingerprint) in identity_cases() {
        post_reply(&env, device, fingerprint, &full(request).to_string()).await;
    }

    assert_eq!(
        (
            (
                current_request(&env, DEV_A).await,
                env.db.last_contact(DEV_A).await
            ),
            replies(&env, DEV_A).await
        ),
        (before, vec![])
    );
}

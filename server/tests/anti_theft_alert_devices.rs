//! The device side of the anti-theft alerts (#242, server part of #151):
//! `GET /anti-theft-alerts/{device}` (the query), `POST
//! /anti-theft-alerts/{device}/results` (the results), the shared identity
//! check, the `RELOAD_ANTI_THEFT` command as any other command, and the split
//! of the routes between the listeners. Both routers in process with a
//! manual clock. TC-023..TC-031.

mod common;

use axum::http::StatusCode;
use common::alerts::*;
use common::anti_theft::{T0, activated, at, id_of, ok, renew, status};
use common::lock::{DEV_A, DEV_B, FOUR_KEYS, LockEnv, eventually, keys};
use common::{FP_A, FP_B, FP_F, HEADER, Reply, SECOND, VALID, ack_body, post, reply};
use serde_json::{Value, json};

/// `T0 + 10 min`.
const T10: i64 = T0 + 600_000;

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `dev-a` with `list` saved, activated at `T0`, every command acked;
/// returns the activation id.
async fn activated_with(list: &[(&str, &str)]) -> (LockEnv, i64) {
    let env = env().await;
    save(&env, DEV_A, list).await;
    let id = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    ack_all(&env, DEV_A, FP_A).await;
    (env, id)
}

/// The panel's view of the `ACTIVATED` event at `T0` and the device's
/// `pending`, to check that nothing changed.
async fn state_of(env: &LockEnv) -> (Value, Value) {
    (
        alerts(env, DEV_A).await.json(),
        pending_of(env, DEV_A, FP_A).await,
    )
}

/// The `ACTIVATED` results body of one element.
fn activated_result(id: i64, element: Value) -> Value {
    results(id, "ACTIVATED", T0, &[element])
}

// ---------------------------------------------------------------------------
// TC-023, TC-024: the query
// ---------------------------------------------------------------------------

/// TC-023
#[tokio::test]
async fn tc_023_without_activation_the_query_has_exactly_the_six_fields() {
    let env = env().await;
    save(&env, DEV_A, &[B, A]).await;

    let reply = query(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            json!({
                "device_name": "Móvil de ejemplo",
                "activation_id": null,
                "active": false,
                "ends_at": null,
                "numbers": [number(B), number(A)],
                "pending": [],
            })
        )
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_with_an_activation_the_query_is_active_with_the_status_end_and_pending() {
    let (env, id) = activated_with(&[A, B]).await;
    let ends_at = status(&env, DEV_A, Some(FP_A)).await.json()["ends_at"].clone();

    let body = query(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (
            body["active"].clone(),
            body["ends_at"].clone() == ends_at,
            body["activation_id"].clone(),
            body["pending"].clone()
        ),
        (
            json!(true),
            true,
            json!(id),
            json!([pending_event(id, "ACTIVATED", T0)])
        )
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_after_the_first_accepted_result_the_event_leaves_pending() {
    let (env, id) = activated_with(&[A, B]).await;
    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &activated_result(
            id,
            result(A, Some(st("sent", Some(T0 + 4_000), None)), None),
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());

    assert_eq!(pending_of(&env, DEV_A, FP_A).await, json!([]));
}

/// TC-024
#[tokio::test]
async fn tc_024_an_event_without_recipients_is_never_pending() {
    let (env, _) = activated_with(&[]).await;

    assert_eq!(pending_of(&env, DEV_A, FP_A).await, json!([]));
}

/// TC-024
#[tokio::test]
async fn tc_024_several_pending_events_are_listed_by_at() {
    let (env, id) = activated_with(&[A]).await;
    at(&env, T10);
    ok(renew(&env, DEV_A).await).await;

    assert_eq!(
        pending_of(&env, DEV_A, FP_A).await,
        json!([
            pending_event(id, "ACTIVATED", T0),
            pending_event(id, "RENEWED", T10)
        ])
    );
}

// ---------------------------------------------------------------------------
// TC-025: identity
// ---------------------------------------------------------------------------

/// `(status, content type, body)` of a reply.
fn whole(reply: &Reply) -> (StatusCode, Option<String>, Vec<u8>) {
    (reply.status, reply.content_type.clone(), reply.body.clone())
}

/// TC-025
#[tokio::test]
async fn tc_025_every_identity_failure_is_the_telemetry_401_on_both_routes() {
    let (env, id) = activated_with(&[A]).await;
    let body = activated_result(id, result(A, Some(st("sent", Some(T0), None)), None)).to_string();
    let cases: [Option<&str>; 3] = [None, Some(FP_F), Some(FP_B)];

    let mut seen = Vec::new();
    let mut expected = Vec::new();
    for fingerprint in cases {
        let telemetry = post(&env.routers.device, DEV_A, fingerprint, VALID).await;
        expected.push((whole(&telemetry), whole(&telemetry)));
        seen.push((
            whole(&query(&env, DEV_A, fingerprint).await),
            whole(&post_results(&env, DEV_A, fingerprint, &body).await),
        ));
    }

    assert_eq!(
        (seen, expected[0].0.0),
        (expected, StatusCode::UNAUTHORIZED)
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_a_rejected_result_changes_nothing() {
    let (env, id) = activated_with(&[A]).await;
    let before = state_of(&env).await;
    let body = activated_result(id, result(A, Some(st("sent", Some(T0), None)), None)).to_string();

    for fingerprint in [None, Some(FP_F), Some(FP_B)] {
        post_results(&env, DEV_A, fingerprint, &body).await;
    }

    assert_eq!(state_of(&env).await, before);
}

/// TC-025
#[tokio::test]
async fn tc_025_the_query_leaves_the_last_contact_unchanged() {
    let env = env().await;
    env.db.set_last_contact(DEV_A, Some(T0 - 1_000)).await;

    let reply = query(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, env.db.last_contact(DEV_A).await),
        (StatusCode::OK, Some(T0 - 1_000))
    );
}

// ---------------------------------------------------------------------------
// TC-026 to TC-029: the results
// ---------------------------------------------------------------------------

/// TC-026
#[tokio::test]
async fn tc_026_an_sms_result_answers_the_event_with_the_call_still_pending() {
    let (env, id) = activated_with(&[A, B]).await;
    let sent = st("sent", Some(T0 + 4_000), None);

    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &activated_result(id, result(A, Some(sent.clone()), None)),
    )
    .await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            alert_event(
                "ACTIVATED",
                T0,
                vec![recipient(A, sent, pending()), fresh(B)]
            )
        )
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_a_later_call_result_keeps_the_sms_result() {
    let (env, id) = activated_with(&[A, B]).await;
    let sent = st("sent", Some(T0 + 4_000), None);
    let done = st("done", Some(T0 + 6_000), None);
    send_results(
        &env,
        DEV_A,
        FP_A,
        &activated_result(id, result(A, Some(sent.clone()), None)),
    )
    .await;

    send_results(
        &env,
        DEV_A,
        FP_A,
        &activated_result(id, result(A, None, Some(done.clone()))),
    )
    .await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![alert_event(
            "ACTIVATED",
            T0,
            vec![recipient(A, sent, done), fresh(B)]
        )]
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_repeating_a_result_leaves_the_same_state() {
    let (env, id) = activated_with(&[A, B]).await;
    let body = activated_result(
        id,
        result(A, Some(st("sent", Some(T0 + 4_000), None)), None),
    );
    let first = send_results(&env, DEV_A, FP_A, &body).await.json();
    let after_first = state_of(&env).await;

    let again = send_results(&env, DEV_A, FP_A, &body).await;

    assert_eq!(
        (
            again.status,
            again.json() == first,
            state_of(&env).await == after_first
        ),
        (StatusCode::OK, true, true)
    );
}

/// TC-027
#[tokio::test]
async fn tc_027_one_element_may_bring_both_the_sms_and_the_call() {
    let (env, id) = activated_with(&[A, B]).await;
    let sent = st("sent", Some(T0 + 4_000), None);
    let failed = st("failed", Some(T0 + 6_000), Some("no_service"));

    send_results(
        &env,
        DEV_A,
        FP_A,
        &activated_result(id, result(B, Some(sent.clone()), Some(failed.clone()))),
    )
    .await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![alert_event(
            "ACTIVATED",
            T0,
            vec![fresh(A), recipient(B, sent, failed)]
        )]
    );
}

/// TC-028
#[tokio::test]
async fn tc_028_a_number_outside_the_recipients_is_appended_last() {
    let (env, id) = activated_with(&[A, B]).await;
    let sent = st("sent", Some(T0 + 4_000), None);

    send_results(
        &env,
        DEV_A,
        FP_A,
        &activated_result(id, result(Z, Some(sent.clone()), None)),
    )
    .await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![alert_event(
            "ACTIVATED",
            T0,
            vec![fresh(A), fresh(B), recipient(Z, sent, pending())]
        )]
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_invalid_bodies_are_400_and_change_nothing() {
    let (env, id) = activated_with(&[A, B]).await;
    let before = state_of(&env).await;
    let at_ms = Some(T0 + 4_000);
    let element = |sms: Option<Value>, call: Option<Value>| {
        activated_result(id, result(A, sms, call)).to_string()
    };
    let mut missing_type = activated_result(id, result(A, Some(st("sent", at_ms, None)), None));
    missing_type
        .as_object_mut()
        .expect("an object")
        .remove("type");
    let bodies = vec![
        element(Some(pending()), None),
        element(Some(st("sent", at_ms, Some("error"))), None),
        element(Some(st("failed", at_ms, None)), None),
        element(Some(st("failed", at_ms, Some("other"))), None),
        element(Some(st("done", at_ms, None)), None),
        element(None, Some(st("sent", at_ms, None))),
        element(None, None),
        activated_result(
            id,
            result(
                ("Ejemplo A", "600000000"),
                Some(st("sent", at_ms, None)),
                None,
            ),
        )
        .to_string(),
        missing_type.to_string(),
        "not json".to_string(),
    ];

    let mut statuses = Vec::new();
    for body in &bodies {
        statuses.push(post_results(&env, DEV_A, Some(FP_A), body).await.status);
    }

    assert_eq!(
        (statuses, state_of(&env).await == before),
        (vec![StatusCode::BAD_REQUEST; bodies.len()], true)
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_an_event_not_of_this_device_is_404_and_changes_nothing() {
    let (env, id) = activated_with(&[A, B]).await;
    save(&env, DEV_B, &[A]).await;
    at(&env, T10);
    let other = id_of(&activated(&env, DEV_B).await).unwrap_or_default();
    let before = state_of(&env).await;
    let sms = Some(st("sent", Some(T0 + 4_000), None));

    let unknown = send_results(
        &env,
        DEV_A,
        FP_A,
        &results(id, "RENEWED", T0, &[result(A, sms.clone(), None)]),
    )
    .await
    .status;
    let foreign = send_results(
        &env,
        DEV_A,
        FP_A,
        &results(other, "ACTIVATED", T10, &[result(A, sms, None)]),
    )
    .await
    .status;

    assert_eq!(
        (
            unknown,
            foreign,
            state_of(&env).await == before,
            pending_of(&env, DEV_B, FP_B).await
        ),
        (
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND,
            true,
            json!([pending_event(other, "ACTIVATED", T10)])
        )
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_a_database_failure_is_503_with_no_partial_write() {
    let (env, id) = activated_with(&[A, B]).await;
    let before = state_of(&env).await;
    env.db.execute(RESULT_FAULT).await;
    let sms = Some(st("sent", Some(T0 + 4_000), None));

    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &results(
            id,
            "ACTIVATED",
            T0,
            &[result(Z, sms.clone(), None), result(A, sms, None)],
        ),
    )
    .await;
    env.db.execute(REMOVE_RESULT_FAULT).await;

    assert_eq!(
        (reply.status, state_of(&env).await == before),
        (StatusCode::SERVICE_UNAVAILABLE, true)
    );
}

// ---------------------------------------------------------------------------
// TC-030: the command
// ---------------------------------------------------------------------------

/// TC-030
#[tokio::test]
async fn tc_030_the_reload_is_listed_with_exactly_four_keys() {
    let env = env().await;
    save(&env, DEV_A, &[A]).await;

    let listed = reloads_of(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        listed
            .iter()
            .map(|command| (keys(command), command["status"].clone()))
            .collect::<Vec<_>>(),
        vec![(FOUR_KEYS.map(String::from).to_vec(), json!("sent"))]
    );
}

/// TC-030
#[tokio::test]
async fn tc_030_the_reload_is_sent_once_over_the_connection_and_its_ack_marks_it_ok() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;

    save(&env, DEV_A, &[A]).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or(Value::Null);
    let id = arrived["id"].as_i64().unwrap_or_default();
    client.send_text(&ack_body(id, "ok")).await;
    let confirmed = eventually(|| async { reloads_in(&env, DEV_A, "ok").await == 1 }).await;
    let again = reloads_of(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (arrived["type"].clone(), confirmed, again),
        (json!(RELOAD), true, vec![])
    );
}

// ---------------------------------------------------------------------------
// TC-031: listeners
// ---------------------------------------------------------------------------

/// TC-031
#[tokio::test]
async fn tc_031_the_device_routes_do_not_exist_on_the_panel() {
    let (env, id) = activated_with(&[A]).await;
    let before = state_of(&env).await;
    let body = activated_result(id, result(A, Some(st("sent", Some(T0), None)), None)).to_string();

    let mut found = Vec::new();
    for headers in [None, Some(FP_A)] {
        for request in [
            query_request(DEV_A, headers),
            results_request(DEV_A, headers, &body),
        ] {
            let path = request.uri().to_string();
            let status = reply(&env.routers.panel, request).await.status;
            if status != StatusCode::NOT_FOUND {
                found.push((path, status));
            }
        }
    }

    assert_eq!((found, state_of(&env).await == before), (vec![], true));
}

/// TC-031
#[tokio::test]
async fn tc_031_the_panel_routes_do_not_exist_on_the_device_api() {
    let (env, _) = activated_with(&[A]).await;

    let mut found = Vec::new();
    for headers in [&[][..], &[(HEADER, FP_A)][..]] {
        for request in [
            numbers_get(DEV_A, headers),
            numbers_put(DEV_A, headers, &numbers_body(&[B])),
            alerts_get(DEV_A, headers),
        ] {
            let path = request.uri().to_string();
            let status = reply(&env.routers.device, request).await.status;
            if status != StatusCode::NOT_FOUND {
                found.push((path, status));
            }
        }
    }

    assert_eq!((found, saved(&env, DEV_A).await), (vec![], numbers(&[A])));
}

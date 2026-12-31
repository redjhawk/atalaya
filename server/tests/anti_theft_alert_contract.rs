//! Provider side of `docs/specifications/anti-theft-alerts/contract.md`
//! (#242, server part of #151): route 1 (`GET /anti-theft-alerts/{device}`),
//! route 2 (`POST /anti-theft-alerts/{device}/results`) and the command
//! `RELOAD_ANTI_THEFT`, answered with the contract's examples. Both routers
//! in process with a manual clock. TC-075..TC-089.

mod common;

use axum::http::StatusCode;
use common::alerts::*;
use common::anti_theft::{HOUR, T0, activated, at, deactivate, id_of, ok, renew};
use common::lock::{DEV_A, DEV_B, LockEnv, eventually, keys};
use common::{
    D, FP_A, FP_B, FP_C, FP_F, NAME, Reply, SECOND, VALID, ack_body, delete, get, padded, post,
    reply,
};
use serde_json::{Value, json};

/// `T0 + 5 min`: the renewal of the contract's offline example.
const T5: i64 = T0 + 300_000;
/// The plain-text content type.
const TEXT: &str = "text/plain; charset=utf-8";

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `dev-a` with `[A, B]`, activated at `T0`, every command acked; returns
/// the activation id.
async fn activated_ab() -> (LockEnv, i64) {
    let env = env().await;
    save(&env, DEV_A, &[A, B]).await;
    let id = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    ack_all(&env, DEV_A, FP_A).await;
    (env, id)
}

/// The panel's alerts and the device's query, to check that nothing changed.
async fn state_of(env: &LockEnv) -> (Value, Value) {
    (
        alerts(env, DEV_A).await.json(),
        query(env, DEV_A, Some(FP_A)).await.json(),
    )
}

fn sent(at: i64) -> Value {
    st("sent", Some(at), None)
}

/// The `ACTIVATED` body at `T0` with `list`.
fn on_activated(id: i64, list: &[Value]) -> Value {
    results(id, "ACTIVATED", T0, list)
}

/// `400` with a plain-text body that starts with `invalid result: ` and ends
/// with a newline.
fn is_invalid_result(reply: &Reply) -> bool {
    let text = reply.text();
    reply.status == StatusCode::BAD_REQUEST
        && text.starts_with("invalid result: ")
        && text.ends_with('\n')
        && reply.content_type.as_deref() == Some(TEXT)
}

/// Sends each body; returns, per body, whether it was an `invalid result`
/// rejection and whether the state stayed as before it.
async fn rejected_each(env: &LockEnv, bodies: &[String]) -> Vec<(bool, bool)> {
    let mut seen = Vec::new();
    for body in bodies {
        let before = state_of(env).await;
        let reply = post_results(env, DEV_A, Some(FP_A), body).await;
        seen.push((is_invalid_result(&reply), state_of(env).await == before));
    }
    seen
}

// ---------------------------------------------------------------------------
// Route 1
// ---------------------------------------------------------------------------

/// TC-075
#[tokio::test]
async fn tc_075_route_1_answers_the_first_example() {
    let (env, id) = activated_ab().await;

    let reply = query(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.content_type.clone(), reply.json()),
        (
            StatusCode::OK,
            Some("application/json".to_string()),
            json!({
                "device_name": "Móvil de ejemplo",
                "activation_id": id,
                "active": true,
                "ends_at": T0 + HOUR,
                "numbers": [
                    { "name": "Ejemplo A", "number": "+34600000000" },
                    { "name": "Ejemplo B", "number": "+33600000000" }
                ],
                "pending": [ { "activation_id": id, "type": "ACTIVATED", "at": T0 } ]
            })
        )
    );
}

/// TC-076
#[tokio::test]
async fn tc_076_route_1_answers_the_second_example() {
    let env = env().await;

    let reply = query(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            json!({ "device_name": "Móvil de ejemplo", "activation_id": null, "active": false,
                    "ends_at": null, "numbers": [], "pending": [] })
        )
    );
}

/// `(status, body)` of a reply.
fn status_body(reply: &Reply) -> (StatusCode, Vec<u8>) {
    (reply.status, reply.body.clone())
}

/// TC-077
#[tokio::test]
async fn tc_077_every_identity_failure_on_both_routes_is_unauthorized() {
    let (env, id) = activated_ab().await;
    env.db.cli().enrol("dev-gone-later", NAME, FP_C);
    env.db
        .set_last_contact("dev-gone-later", Some(T0 - 8 * D))
        .await;
    let deleted = delete(&env.routers.panel, "dev-gone-later").await.status;
    assert_eq!(deleted, StatusCode::NO_CONTENT, "the device is deleted");
    let body = on_activated(id, &[result(A, Some(sent(T0)), None)]).to_string();
    let cases = [
        (DEV_A, None),
        (DEV_A, Some(FP_F)),
        (DEV_A, Some(FP_B)),
        ("dev-gone-later", Some(FP_C)),
    ];

    let mut seen = Vec::new();
    for (device, fingerprint) in cases {
        let telemetry = status_body(&post(&env.routers.device, device, fingerprint, VALID).await);
        seen.push((
            status_body(&query(&env, device, fingerprint).await) == telemetry,
            status_body(&post_results(&env, device, fingerprint, &body).await),
        ));
    }

    assert_eq!(
        seen,
        vec![(true, (StatusCode::UNAUTHORIZED, b"unauthorized\n".to_vec())); 4]
    );
}

/// TC-078
#[tokio::test]
async fn tc_078_a_failing_write_after_the_identity_is_503_and_changes_nothing() {
    let (env, id) = activated_ab().await;
    let before = state_of(&env).await;
    env.db.execute(RESULT_FAULT).await;

    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(id, &[result(A, Some(sent(T0 + 4_000)), None)]),
    )
    .await;
    env.db.execute(REMOVE_RESULT_FAULT).await;

    assert_eq!(
        (reply.status, reply.text(), state_of(&env).await == before),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database unavailable\n".to_string(),
            true
        )
    );
}

/// TC-078
#[tokio::test]
async fn tc_078_both_routes_with_the_database_closed_are_503() {
    let (env, id) = activated_ab().await;
    let body = on_activated(id, &[result(A, Some(sent(T0)), None)]).to_string();
    env.db.pool.close().await;

    let seen = (
        status_body(&query(&env, DEV_A, Some(FP_A)).await),
        status_body(&post_results(&env, DEV_A, Some(FP_A), &body).await),
    );

    let unavailable = (
        StatusCode::SERVICE_UNAVAILABLE,
        b"database unavailable\n".to_vec(),
    );
    assert_eq!(seen, (unavailable.clone(), unavailable));
}

/// TC-079
#[tokio::test]
async fn tc_079_route_1_changes_nothing() {
    let (env, _) = activated_ab().await;
    env.db.set_last_contact(DEV_A, Some(T0 - 1_000)).await;
    let before = (
        env.db.last_contact(DEV_A).await,
        env.db.commands(DEV_A).await,
        alerts(&env, DEV_A).await.json(),
    );

    query(&env, DEV_A, Some(FP_A)).await;
    query(&env, DEV_A, Some(FP_A)).await;

    let after = (
        env.db.last_contact(DEV_A).await,
        env.db.commands(DEV_A).await,
        alerts(&env, DEV_A).await.json(),
    );
    assert_eq!(after, before);
}

/// TC-079
#[tokio::test]
async fn tc_079_a_query_string_or_a_body_do_not_change_the_answer() {
    let (env, _) = activated_ab().await;
    let plain = query(&env, DEV_A, Some(FP_A)).await.json();

    let with_query = env
        .device_api(get(
            "/anti-theft-alerts/dev-a?active=false&pending=none",
            &[(common::HEADER, FP_A)],
        ))
        .await
        .json();
    let with_body = env
        .device_api(common::request(
            axum::http::Method::GET,
            "/anti-theft-alerts/dev-a",
            &[(common::HEADER, FP_A), ("content-type", "application/json")],
            r#"{"pending":[]}"#,
        ))
        .await
        .json();

    assert_eq!((with_query, with_body), (plain.clone(), plain));
}

// ---------------------------------------------------------------------------
// Route 2
// ---------------------------------------------------------------------------

/// TC-080
#[tokio::test]
async fn tc_080_route_2_answers_the_request_example_with_the_response_example() {
    let (env, id) = activated_ab().await;
    let body = json!({ "activation_id": id, "type": "ACTIVATED", "at": T0,
      "results": [ { "name": "Ejemplo A", "number": "+34600000000",
                     "sms": { "status": "sent", "at": 1700000004000_i64, "reason": null } },
                   { "name": "Ejemplo B", "number": "+33600000000",
                     "sms":  { "status": "failed", "at": 1700000005000_i64, "reason": "no_service" },
                     "call": { "status": "done", "at": 1700000006000_i64, "reason": null } } ] });

    let reply = send_results(&env, DEV_A, FP_A, &body).await;

    assert_eq!(
        (reply.status, reply.content_type.clone(), reply.json()),
        (
            StatusCode::OK,
            Some("application/json".to_string()),
            json!({ "type": "ACTIVATED", "at": T0,
              "recipients": [
                { "name": "Ejemplo A", "number": "+34600000000",
                  "sms":  { "status": "sent", "at": 1700000004000_i64, "reason": null },
                  "call": { "status": "pending", "at": null, "reason": null } },
                { "name": "Ejemplo B", "number": "+33600000000",
                  "sms":  { "status": "failed", "at": 1700000005000_i64, "reason": "no_service" },
                  "call": { "status": "done", "at": 1700000006000_i64, "reason": null } } ] })
        )
    );
}

/// `dev-a` with `[A, B]` activated at `T0` and renewed at `T5`, the
/// `ACTIVATED` already answered; returns the activation id.
async fn renewed_ab() -> (LockEnv, i64) {
    let (env, id) = activated_ab().await;
    send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(id, &[result(A, Some(sent(T0 + 4_000)), None)]),
    )
    .await;
    at(&env, T5);
    ok(renew(&env, DEV_A).await).await;
    (env, id)
}

/// The contract's offline example.
fn offline(id: i64) -> Value {
    json!({ "activation_id": id, "type": "RENEWED", "at": T5,
      "results": [ { "name": "Ejemplo A", "number": "+34600000000",
                     "sms":  { "status": "not_sent_offline", "at": null, "reason": null },
                     "call": { "status": "not_sent_offline", "at": null, "reason": null } } ] })
}

/// TC-081
#[tokio::test]
async fn tc_081_the_offline_example_is_accepted_with_b_still_pending() {
    let (env, id) = renewed_ab().await;

    let reply = send_results(&env, DEV_A, FP_A, &offline(id)).await;

    let offline_status = st("not_sent_offline", None, None);
    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            alert_event(
                "RENEWED",
                T5,
                vec![
                    recipient(A, offline_status.clone(), offline_status),
                    fresh(B)
                ]
            )
        )
    );
}

/// TC-081
#[tokio::test]
async fn tc_081_the_answered_event_leaves_pending_for_good() {
    let (env, id) = renewed_ab().await;
    assert_eq!(
        pending_of(&env, DEV_A, FP_A).await,
        json!([pending_event(id, "RENEWED", T5)]),
        "the renewal is pending"
    );

    send_results(&env, DEV_A, FP_A, &offline(id)).await;
    let first = pending_of(&env, DEV_A, FP_A).await;
    let later = pending_of(&env, DEV_A, FP_A).await;

    assert_eq!((first, later), (json!([]), json!([])));
}

/// TC-082
#[tokio::test]
async fn tc_082_every_accepted_row_of_the_status_table_is_200() {
    let (env, id) = activated_ab().await;
    let mut rows = vec![
        ("sms", st("sent", Some(T0), None)),
        ("call", st("done", Some(T0), None)),
        ("sms", st("not_sent_offline", None, None)),
        ("call", st("not_sent_offline", None, None)),
        ("sms", st("sent", Some(0), None)),
    ];
    for reason in ["no_service", "radio_off", "no_permission", "error"] {
        rows.push(("sms", st("failed", Some(T0), Some(reason))));
        rows.push(("call", st("failed", Some(T0), Some(reason))));
    }

    let mut statuses = Vec::new();
    for (key, status) in &rows {
        let element = if *key == "sms" {
            result(A, Some(status.clone()), None)
        } else {
            result(A, None, Some(status.clone()))
        };
        statuses.push(
            send_results(&env, DEV_A, FP_A, &on_activated(id, &[element]))
                .await
                .status,
        );
    }

    assert_eq!(statuses, vec![StatusCode::OK; rows.len()]);
}

/// TC-082
#[tokio::test]
async fn tc_082_every_rejected_row_of_the_status_table_is_an_invalid_result() {
    let (env, id) = activated_ab().await;
    let status = |status: &str, at: Value, reason: Value| json!({ "status": status, "at": at, "reason": reason });
    let rows: Vec<(&str, Value)> = vec![
        ("sms", status("done", json!(T0), Value::Null)),
        ("call", status("sent", json!(T0), Value::Null)),
        ("sms", status("sent", json!(T0), json!("error"))),
        ("call", status("done", json!(T0), json!("error"))),
        ("sms", status("failed", json!(T0), Value::Null)),
        ("call", status("failed", json!(T0), json!("other"))),
        ("sms", status("failed", Value::Null, json!("error"))),
        ("sms", status("not_sent_offline", json!(T0), Value::Null)),
        (
            "call",
            status("not_sent_offline", Value::Null, json!("error")),
        ),
        ("sms", status("pending", Value::Null, Value::Null)),
        ("call", status("pending", Value::Null, Value::Null)),
        ("sms", status("sent", json!(-1), Value::Null)),
        ("sms", status("sent", json!("1700000000000"), Value::Null)),
        ("call", status("done", json!(1.5), Value::Null)),
    ];
    let bodies: Vec<String> = rows
        .iter()
        .map(|(key, status)| {
            let mut element = json!({ "name": A.0, "number": A.1 });
            element[*key] = status.clone();
            on_activated(id, &[element]).to_string()
        })
        .collect();

    assert_eq!(
        rejected_each(&env, &bodies).await,
        vec![(true, true); bodies.len()]
    );
}

/// `count` results with distinct example numbers, none of them a recipient.
fn many(count: usize) -> Vec<Value> {
    (0..count)
        .map(|n| {
            json!({ "name": format!("Ejemplo {n}"), "number": format!("+3460000{n:04}"),
                    "sms": { "status": "sent", "at": T0, "reason": null } })
        })
        .collect()
}

/// TC-083
#[tokio::test]
async fn tc_083_shape_errors_are_invalid_results_and_change_nothing() {
    let (env, id) = activated_ab().await;
    let good = || result(A, Some(sent(T0)), None);
    let valid = on_activated(id, &[good()]);
    let without = |key: &str| {
        let mut body = valid.clone();
        body.as_object_mut().expect("an object").remove(key);
        body.to_string()
    };
    let with = |path: &[&str], value: Value| {
        let mut body = valid.clone();
        let mut target = &mut body;
        for key in &path[..path.len() - 1] {
            target = if let Ok(index) = key.parse::<usize>() {
                &mut target[index]
            } else {
                &mut target[*key]
            };
        }
        target[path[path.len() - 1]] = value;
        body.to_string()
    };
    let named = |name: &str| on_activated(id, &[result((name, A.1), Some(sent(T0)), None)]);
    let bodies = vec![
        "not json".to_string(),
        json!([valid.clone()]).to_string(),
        without("activation_id"),
        without("type"),
        without("at"),
        without("results"),
        with(&["extra"], json!(1)),
        with(&["results", "0", "extra"], json!(1)),
        with(&["results", "0", "sms", "extra"], json!(1)),
        with(&["activation_id"], json!(id.to_string())),
        with(&["results"], json!({ "0": good() })),
        with(&["type"], json!("OTHER")),
        with(&["type"], json!("activated")),
        with(&["results"], json!([])),
        on_activated(id, &many(21)).to_string(),
        on_activated(
            id,
            &[good(), result(("Ejemplo Z", A.1), Some(sent(T0)), None)],
        )
        .to_string(),
        named("").to_string(),
        named("   ").to_string(),
        named(&"n".repeat(51)).to_string(),
        on_activated(
            id,
            &[result(("Ejemplo A", "600 000 000"), Some(sent(T0)), None)],
        )
        .to_string(),
        on_activated(
            id,
            &[result(("Ejemplo A", "+493000000000"), Some(sent(T0)), None)],
        )
        .to_string(),
        padded(&valid.to_string(), 64 * 1024 + 1),
    ];

    assert_eq!(
        rejected_each(&env, &bodies).await,
        vec![(true, true); bodies.len()]
    );
}

/// TC-083
#[tokio::test]
async fn tc_083_twenty_results_are_accepted() {
    let (env, id) = activated_ab().await;

    let reply = send_results(&env, DEV_A, FP_A, &on_activated(id, &many(20))).await;

    assert_eq!(reply.status, StatusCode::OK);
}

/// TC-083
#[tokio::test]
async fn tc_083_a_name_of_fifty_characters_is_accepted_and_stored_trimmed() {
    let (env, id) = activated_ab().await;
    let fifty = "n".repeat(50);

    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(
            id,
            &[result((&format!("  {fifty} "), Z.1), Some(sent(T0)), None)],
        ),
    )
    .await;

    assert_eq!(
        (reply.status, reply.json()["recipients"][2]["name"].clone()),
        (StatusCode::OK, json!(fifty))
    );
}

/// TC-083
#[tokio::test]
async fn tc_083_a_valid_body_of_exactly_64_kib_is_accepted() {
    let (env, id) = activated_ab().await;
    let body = padded(
        &on_activated(id, &[result(A, Some(sent(T0)), None)]).to_string(),
        64 * 1024,
    );

    let reply = post_results(&env, DEV_A, Some(FP_A), &body).await;

    assert_eq!(reply.status, StatusCode::OK);
}

/// TC-084
#[tokio::test]
async fn tc_084_a_recipient_keeps_its_registered_name() {
    let (env, id) = activated_ab().await;

    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(id, &[result(("Otro nombre", A.1), Some(sent(T0)), None)]),
    )
    .await;

    assert_eq!(reply.json()["recipients"][0]["name"], json!("Ejemplo A"));
}

/// TC-084
#[tokio::test]
async fn tc_084_a_later_different_result_replaces_the_earlier_one() {
    let (env, id) = activated_ab().await;
    let failed = st("failed", Some(T0 + 1_000), Some("radio_off"));
    send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(id, &[result(A, Some(failed), None)]),
    )
    .await;

    send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(id, &[result(A, Some(sent(T0 + 2_000)), None)]),
    )
    .await;

    assert_eq!(
        first_event(&env, DEV_A).await["recipients"][0]["sms"],
        sent(T0 + 2_000)
    );
}

/// TC-084
#[tokio::test]
async fn tc_084_a_number_outside_the_recipients_is_appended_with_its_trimmed_name() {
    let (env, id) = activated_ab().await;

    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(
            id,
            &[result(
                ("  Ejemplo Z ", Z.1),
                None,
                Some(st("done", Some(T0), None)),
            )],
        ),
    )
    .await;

    assert_eq!(
        reply.json()["recipients"],
        json!([
            fresh(A),
            fresh(B),
            recipient(Z, pending(), st("done", Some(T0), None))
        ])
    );
}

/// TC-084
#[tokio::test]
async fn tc_084_one_invalid_element_rejects_the_whole_request() {
    let (env, id) = activated_ab().await;
    let before = state_of(&env).await;

    let reply = send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(
            id,
            &[
                result(A, Some(sent(T0)), None),
                result(B, Some(st("done", Some(T0), None)), None),
            ],
        ),
    )
    .await;

    assert_eq!(
        (is_invalid_result(&reply), state_of(&env).await == before),
        (true, true)
    );
}

/// TC-084
#[tokio::test]
async fn tc_084_repeating_a_request_leaves_the_same_state() {
    let (env, id) = activated_ab().await;
    let body = on_activated(
        id,
        &[
            result(A, Some(sent(T0)), None),
            result(Z, None, Some(st("done", Some(T0), None))),
        ],
    );
    send_results(&env, DEV_A, FP_A, &body).await;
    let once = state_of(&env).await;

    send_results(&env, DEV_A, FP_A, &body).await;

    assert_eq!(state_of(&env).await, once);
}

/// TC-085
#[tokio::test]
async fn tc_085_an_event_that_differs_in_any_key_or_is_foreign_is_event_not_found() {
    let (env, id) = activated_ab().await;
    save(&env, DEV_B, &[A]).await;
    at(&env, T5);
    let other = id_of(&activated(&env, DEV_B).await).unwrap_or_default();
    let before = state_of(&env).await;
    let list = [result(A, Some(sent(T0)), None)];
    let bodies = [
        results(id + 1000, "ACTIVATED", T0, &list),
        results(id, "RENEWED", T0, &list),
        results(id, "ACTIVATED", T0 + 1, &list),
        results(other, "ACTIVATED", T5, &list),
    ];

    let mut seen = Vec::new();
    for body in &bodies {
        seen.push(status_body(&send_results(&env, DEV_A, FP_A, body).await));
    }

    assert_eq!(
        (seen, state_of(&env).await == before),
        (
            vec![(StatusCode::NOT_FOUND, b"event not found\n".to_vec()); 4],
            true
        )
    );
}

/// TC-086
#[tokio::test]
async fn tc_086_both_routes_are_404_on_the_panel_listener() {
    let (env, id) = activated_ab().await;
    let body = on_activated(id, &[result(A, Some(sent(T0)), None)]).to_string();

    let mut seen = Vec::new();
    for fingerprint in [None, Some(FP_A)] {
        seen.push(
            reply(&env.routers.panel, query_request(DEV_A, fingerprint))
                .await
                .status,
        );
        seen.push(
            reply(
                &env.routers.panel,
                results_request(DEV_A, fingerprint, &body),
            )
            .await
            .status,
        );
    }

    assert_eq!(seen, vec![StatusCode::NOT_FOUND; 4]);
}

// ---------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------

/// TC-087
#[tokio::test]
async fn tc_087_an_event_leaves_a_pending_reload_with_exactly_four_keys() {
    let env = env().await;
    activated(&env, DEV_A).await;

    let listed = reloads_of(&env.commands(DEV_A, FP_A).await);
    let seen: Vec<(Vec<String>, Value, Value)> = listed
        .iter()
        .map(|command| {
            (
                keys(command),
                command["type"].clone(),
                command["created_at"].clone(),
            )
        })
        .collect();

    assert_eq!(
        seen,
        vec![(
            ["created_at", "id", "status", "type"]
                .map(String::from)
                .to_vec(),
            json!("RELOAD_ANTI_THEFT"),
            json!(T0)
        )]
    );
}

/// TC-087
#[tokio::test]
async fn tc_087_the_reload_is_pending_before_delivery() {
    let env = env().await;

    activated(&env, DEV_A).await;

    assert_eq!(reloads_in(&env, DEV_A, "pending").await, 1);
}

/// TC-087
#[tokio::test]
async fn tc_087_delivered_over_the_connection_it_is_sent_and_an_ok_ack_makes_it_ok() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    save(&env, DEV_A, &[A]).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or(Value::Null);
    let id = arrived["id"].as_i64().unwrap_or_default();
    let was_sent = eventually(|| async { reloads_in(&env, DEV_A, "sent").await == 1 }).await;

    client.send_text(&ack_body(id, "ok")).await;
    let ok_now = eventually(|| async { reloads_in(&env, DEV_A, "ok").await == 1 }).await;

    assert_eq!(
        (
            arrived["type"].clone(),
            arrived["status"].clone(),
            was_sent,
            ok_now
        ),
        (json!(RELOAD), json!("sent"), true, true)
    );
}

/// TC-087
#[tokio::test]
async fn tc_087_an_error_ack_makes_it_error() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    save(&env, DEV_A, &[A]).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or(Value::Null);
    let id = arrived["id"].as_i64().unwrap_or_default();

    client.send_text(&ack_body(id, "error")).await;
    let failed = eventually(|| async { reloads_in(&env, DEV_A, "error").await == 1 }).await;

    assert!(failed, "the reload must become error");
}

/// TC-088
#[tokio::test]
async fn tc_088_two_events_before_any_delivery_leave_one_pending_reload() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T5);

    ok(renew(&env, DEV_A).await).await;

    assert_eq!(reload_count(&env, DEV_A).await, 1);
}

/// TC-088
#[tokio::test]
async fn tc_088_a_sent_reload_does_not_count_as_pending_for_an_event() {
    let env = env().await;
    activated(&env, DEV_A).await;
    env.commands(DEV_A, FP_A).await;
    at(&env, T5);

    ok(renew(&env, DEV_A).await).await;
    let statuses: Vec<String> = reloads(&env, DEV_A)
        .await
        .into_iter()
        .map(|command| command.status)
        .collect();

    assert_eq!(statuses, vec!["sent".to_string(), "pending".to_string()]);
}

/// TC-088
#[tokio::test]
async fn tc_088_a_sent_reload_does_not_count_as_pending_for_a_put() {
    let env = env().await;
    save(&env, DEV_A, &[A]).await;
    env.commands(DEV_A, FP_A).await;

    save(&env, DEV_A, &[B]).await;
    let statuses: Vec<String> = reloads(&env, DEV_A)
        .await
        .into_iter()
        .map(|command| command.status)
        .collect();

    assert_eq!(statuses, vec!["sent".to_string(), "pending".to_string()]);
}

/// TC-089
#[tokio::test]
async fn tc_089_pending_is_ordered_by_at_then_registration() {
    let (env, first) = activated_ab().await;
    at(&env, T5);
    ok(deactivate(&env, DEV_A).await).await;
    let second = id_of(&activated(&env, DEV_A).await).unwrap_or_default();

    assert_eq!(
        pending_of(&env, DEV_A, FP_A).await,
        json!([
            pending_event(first, "ACTIVATED", T0),
            pending_event(first, "DEACTIVATED", T5),
            pending_event(second, "ACTIVATED", T5)
        ])
    );
}

/// TC-089
#[tokio::test]
async fn tc_089_after_results_for_the_earliest_the_rest_keep_their_order() {
    let (env, first) = activated_ab().await;
    at(&env, T5);
    ok(deactivate(&env, DEV_A).await).await;
    let second = id_of(&activated(&env, DEV_A).await).unwrap_or_default();

    send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(first, &[result(A, Some(sent(T0 + 4_000)), None)]),
    )
    .await;

    assert_eq!(
        pending_of(&env, DEV_A, FP_A).await,
        json!([
            pending_event(first, "DEACTIVATED", T5),
            pending_event(second, "ACTIVATED", T5)
        ])
    );
}

/// TC-089
#[tokio::test]
async fn tc_089_after_a_deactivation_the_query_is_inactive_with_the_event_pending() {
    let (env, id) = activated_ab().await;
    send_results(
        &env,
        DEV_A,
        FP_A,
        &on_activated(id, &[result(A, Some(sent(T0 + 4_000)), None)]),
    )
    .await;
    at(&env, T5);
    ok(deactivate(&env, DEV_A).await).await;

    let body = query(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (
            body["activation_id"].clone(),
            body["active"].clone(),
            body["ends_at"].clone(),
            body["pending"].clone()
        ),
        (
            Value::Null,
            json!(false),
            Value::Null,
            json!([pending_event(id, "DEACTIVATED", T5)])
        )
    );
}

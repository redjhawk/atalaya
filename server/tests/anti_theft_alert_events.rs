//! The alert of each anti-theft event (#242, server part of #151): every
//! registered event snapshots the alert numbers as its recipients and creates
//! a `RELOAD_ANTI_THEFT`; `GET /anti-theft/{device}/alerts` shows the most
//! recent activation with its events, recipients and statuses. Both routers
//! in process with a manual clock; the startup expiry runs a `Server` in
//! process on the same database. TC-014..TC-022, TC-074.

mod common;

use atalaya_server::Config;
use atalaya_server::retention::Clock;
use axum::http::{Method, StatusCode};
use common::alerts::*;
use common::anti_theft::{HOUR, T0, activate, activated, at, deactivate, expire, id_of, ok, renew};
use common::lock::{DEV_A, LockEnv, keys};
use common::notice::{NOTICE, device_activate};
use common::ws::Event;
use common::{Db, FP_A, HEADER, NAME, RunningServer, SECOND, request, seed_typed_command};
use serde_json::{Value, json};

/// `T0 + 10 min`.
const T10: i64 = T0 + 600_000;
/// `T0 + 20 min`.
const T20: i64 = T0 + 1_200_000;

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `dev-a` with `[A, B]` saved and that save's command acked.
async fn with_numbers(list: &[(&str, &str)]) -> LockEnv {
    let env = env().await;
    save(&env, DEV_A, list).await;
    ack_all(&env, DEV_A, FP_A).await;
    env
}

/// Whether a `RELOAD_ANTI_THEFT` arrives on `client` within one second.
async fn reload_arrives(client: &mut common::ws::WsClient) -> bool {
    client
        .received_within(SECOND)
        .await
        .iter()
        .any(|event| match event {
            Event::Text(text) => {
                serde_json::from_str::<Value>(text).unwrap_or(Value::Null)["type"] == RELOAD
            }
            _ => false,
        })
}

// ---------------------------------------------------------------------------
// TC-014 to TC-016, TC-074: one alert per event
// ---------------------------------------------------------------------------

/// TC-014
#[tokio::test]
async fn tc_014_activate_renew_and_deactivate_each_record_the_recipients_in_pending() {
    let env = with_numbers(&[A, B]).await;
    activated(&env, DEV_A).await;
    at(&env, T10);
    ok(renew(&env, DEV_A).await).await;
    at(&env, T20);
    ok(deactivate(&env, DEV_A).await).await;

    let events = alert_events(&env, DEV_A).await;

    let both = || vec![fresh(A), fresh(B)];
    assert_eq!(
        events,
        vec![
            alert_event("ACTIVATED", T0, both()),
            alert_event("RENEWED", T10, both()),
            alert_event("DEACTIVATED", T20, both()),
        ]
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_each_event_creates_a_reload_once_the_previous_one_is_acked() {
    let env = with_numbers(&[A, B]).await;

    let mut created = Vec::new();
    let before = reload_count(&env, DEV_A).await;
    activated(&env, DEV_A).await;
    created.push(reload_count(&env, DEV_A).await - before);
    ack_all(&env, DEV_A, FP_A).await;
    at(&env, T10);
    let before = reload_count(&env, DEV_A).await;
    ok(renew(&env, DEV_A).await).await;
    created.push(reload_count(&env, DEV_A).await - before);
    ack_all(&env, DEV_A, FP_A).await;
    at(&env, T20);
    let before = reload_count(&env, DEV_A).await;
    ok(deactivate(&env, DEV_A).await).await;
    created.push(reload_count(&env, DEV_A).await - before);

    assert_eq!(created, vec![1, 1, 1]);
}

/// TC-015
#[tokio::test]
async fn tc_015_activating_over_a_vigente_activation_adds_no_event_and_no_reload() {
    let env = with_numbers(&[A, B]).await;
    activated(&env, DEV_A).await;
    ack_all(&env, DEV_A, FP_A).await;
    let events_before = alert_events(&env, DEV_A).await;
    let reloads_before = reload_count(&env, DEV_A).await;
    at(&env, T10);

    let again = activate(&env, DEV_A).await.status;

    assert_eq!(
        (
            again,
            alert_events(&env, DEV_A).await == events_before,
            reload_count(&env, DEV_A).await - reloads_before
        ),
        (StatusCode::OK, true, 0)
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_the_expiry_pass_records_expired_with_the_then_current_recipients() {
    let env = with_numbers(&[A]).await;
    activated(&env, DEV_A).await;
    save(&env, DEV_A, &[A, B]).await;
    ack_all(&env, DEV_A, FP_A).await;
    at(&env, T0 + HOUR + 1_000);

    expire(&env).await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![
            alert_event("ACTIVATED", T0, vec![fresh(A)]),
            alert_event("EXPIRED", T0 + HOUR, vec![fresh(A), fresh(B)]),
        ]
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_the_expiry_pass_creates_a_reload() {
    let env = with_numbers(&[A, B]).await;
    activated(&env, DEV_A).await;
    ack_all(&env, DEV_A, FP_A).await;
    at(&env, T0 + HOUR + 1_000);

    expire(&env).await;

    assert_eq!(reloads_in(&env, DEV_A, "pending").await, 1);
}

/// TC-016
#[tokio::test]
async fn tc_016_the_expiry_pass_delivers_its_reload_over_the_connection() {
    let env = with_numbers(&[A, B]).await;
    activated(&env, DEV_A).await;
    ack_all(&env, DEV_A, FP_A).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    at(&env, T0 + HOUR + 1_000);

    expire(&env).await;

    assert!(reload_arrives(&mut client).await);
}

/// TC-016
#[tokio::test]
async fn tc_016_the_expiry_recorded_at_start_has_recipients_and_a_reload() {
    let db = Db::migrated().await;
    db.cli().enrol(DEV_A, NAME, FP_A);
    let path = db.path.clone();
    let zone = Config::from_lookup(|_| None).unwrap().timezone;
    let env = LockEnv::on(db, T0, zone).await;
    save(&env, DEV_A, &[A, B]).await;
    activated(&env, DEV_A).await;
    ack_all(&env, DEV_A, FP_A).await;

    let (server, _) = RunningServer::start_with(&path, &[], Clock::manual(T0 + 5 * HOUR)).await;
    // The listeners accept only after the start-up expiry is committed.
    let (served, _) = common::get_over_tcp(server.panel, "/healthz", &[]).await;
    assert!(served.contains(" 200 "), "the server serves: {served}");
    let events = alert_events(&env, DEV_A).await;
    let pending_reloads = reloads_in(&env, DEV_A, "pending").await;
    server.stop().await;

    assert_eq!(
        (events.get(1).cloned(), pending_reloads),
        (
            Some(alert_event("EXPIRED", T0 + HOUR, vec![fresh(A), fresh(B)])),
            1
        )
    );
}

/// TC-074
#[tokio::test]
async fn tc_074_a_device_activation_records_activated_with_the_recipients() {
    let env = with_numbers(&[A, B]).await;

    let created = device_activate(&env, DEV_A, FP_A).await.status;

    assert_eq!(
        (created, alert_events(&env, DEV_A).await),
        (
            StatusCode::CREATED,
            vec![alert_event("ACTIVATED", T0, vec![fresh(A), fresh(B)])]
        )
    );
}

/// TC-074
#[tokio::test]
async fn tc_074_a_device_activation_delivers_a_reload_despite_a_pending_notice() {
    let env = with_numbers(&[A, B]).await;
    seed_typed_command(&env.db.path, 900, DEV_A, NOTICE, "pending", T0).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    // The pending notice arrives when the connection opens.
    client.received_within(SECOND).await;

    device_activate(&env, DEV_A, FP_A).await;

    assert!(reload_arrives(&mut client).await);
}

/// TC-074
#[tokio::test]
async fn tc_074_a_second_device_activation_creates_no_event_and_no_reload() {
    let env = with_numbers(&[A, B]).await;
    device_activate(&env, DEV_A, FP_A).await;
    ack_all(&env, DEV_A, FP_A).await;
    let reloads_before = reload_count(&env, DEV_A).await;
    at(&env, T10);

    let again = device_activate(&env, DEV_A, FP_A).await.status;

    assert_eq!(
        (
            again,
            alert_events(&env, DEV_A).await.len(),
            reload_count(&env, DEV_A).await - reloads_before
        ),
        (StatusCode::OK, 1, 0)
    );
}

// ---------------------------------------------------------------------------
// TC-017 to TC-019
// ---------------------------------------------------------------------------

/// TC-017
#[tokio::test]
async fn tc_017_changing_the_list_does_not_change_the_recipients_already_recorded() {
    let env = with_numbers(&[A]).await;
    activated(&env, DEV_A).await;
    save(&env, DEV_A, &[B, C]).await;
    at(&env, T10);

    ok(renew(&env, DEV_A).await).await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![
            alert_event("ACTIVATED", T0, vec![fresh(A)]),
            alert_event("RENEWED", T10, vec![fresh(B), fresh(C)]),
        ]
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_no_body_header_or_query_skips_the_alerts() {
    let env = with_numbers(&[A, B]).await;
    let skip = [("x-skip-alerts", "1"), ("content-type", "application/json")];
    let body = r#"{"alerts":false,"silent":true,"recipients":[]}"#;
    let actions = [
        (T0, "/anti-theft/dev-a/activate?alerts=off&silent=1"),
        (T10, "/anti-theft/dev-a/renew?alerts=off"),
        (T20, "/anti-theft/dev-a/deactivate?alerts=off"),
    ];
    let mut statuses = Vec::new();
    for (now, path) in actions {
        at(&env, now);
        statuses.push(
            env.panel(request(Method::POST, path, &skip, body))
                .await
                .status,
        );
    }

    let recipients: Vec<Value> = alert_events(&env, DEV_A)
        .await
        .iter()
        .map(|event| event["recipients"].clone())
        .collect();

    assert_eq!(
        (statuses, recipients),
        (
            vec![StatusCode::CREATED, StatusCode::OK, StatusCode::OK],
            vec![json!([fresh(A), fresh(B)]); 3]
        )
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_a_device_activation_with_extra_fields_still_records_the_recipients() {
    let env = with_numbers(&[A, B]).await;

    env.device_api(request(
        Method::POST,
        "/anti-theft-status/dev-a/activate?alerts=off",
        &[
            (HEADER, FP_A),
            ("x-skip-alerts", "1"),
            ("content-type", "application/json"),
        ],
        r#"{"alerts":false}"#,
    ))
    .await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![alert_event("ACTIVATED", T0, vec![fresh(A), fresh(B)])]
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_the_device_api_cannot_reach_the_panel_actions() {
    let env = with_numbers(&[A, B]).await;
    let before = env.db.all_rows().await;

    let mut found = Vec::new();
    for action in ["activate", "renew", "deactivate"] {
        let path = format!("/anti-theft/{DEV_A}/{action}");
        let status = env
            .device_api(request(Method::POST, &path, &[(HEADER, FP_A)], ""))
            .await
            .status;
        if status != StatusCode::NOT_FOUND {
            found.push((path, status));
        }
    }

    assert_eq!((found, env.db.all_rows().await == before), (vec![], true));
}

/// TC-019
#[tokio::test]
async fn tc_019_with_no_numbers_the_cycle_keeps_its_codes_and_six_field_activation() {
    let env = env().await;
    let six: Vec<String> = [
        "end_reason",
        "ended_at",
        "ends_at",
        "events",
        "id",
        "started_at",
    ]
    .map(String::from)
    .into();

    let mut seen = Vec::new();
    let reply = activate(&env, DEV_A).await;
    seen.push((reply.status, keys(&reply.json())));
    at(&env, T10);
    let reply = renew(&env, DEV_A).await;
    seen.push((reply.status, keys(&reply.json())));
    at(&env, T20);
    let reply = deactivate(&env, DEV_A).await;
    seen.push((reply.status, keys(&reply.json())));

    assert_eq!(
        seen,
        vec![
            (StatusCode::CREATED, six.clone()),
            (StatusCode::OK, six.clone()),
            (StatusCode::OK, six),
        ]
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_with_no_numbers_every_event_has_no_recipients() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T10);
    ok(renew(&env, DEV_A).await).await;
    at(&env, T10 + HOUR + 1_000);
    expire(&env).await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![
            alert_event("ACTIVATED", T0, vec![]),
            alert_event("RENEWED", T10, vec![]),
            alert_event("EXPIRED", T10 + HOUR, vec![]),
        ]
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_with_no_numbers_a_deactivation_has_no_recipients() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T10);

    ok(deactivate(&env, DEV_A).await).await;

    assert_eq!(
        alert_events(&env, DEV_A).await,
        vec![
            alert_event("ACTIVATED", T0, vec![]),
            alert_event("DEACTIVATED", T10, vec![]),
        ]
    );
}

// ---------------------------------------------------------------------------
// TC-020 to TC-022: the panel's view
// ---------------------------------------------------------------------------

/// TC-020
#[tokio::test]
async fn tc_020_the_alerts_have_exactly_the_documented_keys() {
    let env = with_numbers(&[A]).await;
    let id = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    send_results(
        &env,
        DEV_A,
        FP_A,
        &results(
            id,
            "ACTIVATED",
            T0,
            &[result(A, Some(st("sent", Some(T0 + 4_000), None)), None)],
        ),
    )
    .await;

    let body = alerts(&env, DEV_A).await.json();
    let event = &body["events"][0];
    let recipient = &event["recipients"][0];

    assert_eq!(
        (
            keys(&body),
            keys(event),
            keys(recipient),
            keys(&recipient["sms"]),
            keys(&recipient["call"])
        ),
        (
            vec!["activation_id".to_string(), "events".to_string()],
            vec![
                "at".to_string(),
                "recipients".to_string(),
                "type".to_string()
            ],
            vec![
                "call".to_string(),
                "name".to_string(),
                "number".to_string(),
                "sms".to_string()
            ],
            vec!["at".to_string(), "reason".to_string(), "status".to_string()],
            vec!["at".to_string(), "reason".to_string(), "status".to_string()],
        )
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_only_the_most_recent_activation_is_shown() {
    let env = with_numbers(&[A]).await;
    activated(&env, DEV_A).await;
    at(&env, T10);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T20);
    let newest = id_of(&activated(&env, DEV_A).await).unwrap_or_default();

    let body = alerts(&env, DEV_A).await.json();

    assert_eq!(
        body,
        json!({
            "activation_id": newest,
            "events": [alert_event("ACTIVATED", T20, vec![fresh(A)])],
        })
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_a_closed_most_recent_activation_is_still_shown() {
    let env = with_numbers(&[A]).await;
    let id = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    at(&env, T10);
    ok(deactivate(&env, DEV_A).await).await;

    let body = alerts(&env, DEV_A).await.json();

    assert_eq!(
        body,
        json!({
            "activation_id": id,
            "events": [
                alert_event("ACTIVATED", T0, vec![fresh(A)]),
                alert_event("DEACTIVATED", T10, vec![fresh(A)]),
            ],
        })
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_a_device_without_activations_has_no_events() {
    let env = env().await;

    let reply = alerts(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({"activation_id": null, "events": []}))
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_every_status_and_reason_round_trips_to_the_panel() {
    let env = with_numbers(&[A]).await;
    let id = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    let at_ms = Some(T0 + 4_000);
    let cases: Vec<(&str, Value)> = vec![
        ("sms", st("sent", at_ms, None)),
        ("sms", st("failed", at_ms, Some("no_service"))),
        ("sms", st("failed", at_ms, Some("radio_off"))),
        ("sms", st("failed", at_ms, Some("no_permission"))),
        ("sms", st("failed", at_ms, Some("error"))),
        ("sms", st("not_sent_offline", None, None)),
        ("call", st("done", at_ms, None)),
        ("call", st("failed", at_ms, Some("no_service"))),
        ("call", st("not_sent_offline", None, None)),
    ];

    let mut seen = Vec::new();
    for (key, status) in &cases {
        let element = if *key == "sms" {
            result(A, Some(status.clone()), None)
        } else {
            result(A, None, Some(status.clone()))
        };
        send_results(&env, DEV_A, FP_A, &results(id, "ACTIVATED", T0, &[element])).await;
        seen.push(first_event(&env, DEV_A).await["recipients"][0][*key].clone());
    }

    let expected: Vec<Value> = cases.into_iter().map(|(_, status)| status).collect();
    assert_eq!(seen, expected);
}

/// TC-022
#[tokio::test]
async fn tc_022_pending_has_a_null_time_and_reason() {
    let env = with_numbers(&[A]).await;
    activated(&env, DEV_A).await;

    let recipient = first_event(&env, DEV_A).await["recipients"][0].clone();

    assert_eq!(
        (recipient["sms"].clone(), recipient["call"].clone()),
        (
            json!({"status": "pending", "at": null, "reason": null}),
            json!({"status": "pending", "at": null, "reason": null})
        )
    );
}

//! The anti-theft mode cycle on the panel and the device API (#145):
//! activate, renew, deactivate, the panel queries, the device's status,
//! errors, concurrency, isolation and listeners. Both routers of one server
//! run in process on a temporary database, with a manual clock.
//! TC-001..TC-008, TC-010..TC-014, TC-021..TC-039.

mod common;

use axum::http::{Method, StatusCode};
use common::anti_theft::*;
use common::lock::{DEV_A, DEV_B, DEV_GONE, DEV_REV, LockEnv};
use common::{
    FP_A, FP_B, FP_C, FP_F, HEADER, NAME, VALID, fix_request, listed_ids, listed_last_contact,
    request,
};
use serde_json::{Value, json};

const GHOST: &str = "ghost";

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `env` with `dev-a` activated at `T0`.
async fn active_env() -> (LockEnv, Value) {
    let env = env().await;
    let body = activated(&env, DEV_A).await;
    (env, body)
}

fn is_conflict(reply: &common::Reply) -> bool {
    reply.status == StatusCode::CONFLICT && reply.text().contains(NO_ACTIVE)
}

// ---------------------------------------------------------------------------
// Activate
// ---------------------------------------------------------------------------

/// TC-001
#[tokio::test]
async fn tc_001_activate_creates_an_activation_of_one_hour_with_one_event() {
    let env = env().await;

    let reply = activate(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (reply.status, id_of(&body).is_some(), without_id(&body)),
        (
            StatusCode::CREATED,
            true,
            open(
                1_700_000_000_000,
                1_700_003_600_000,
                &[event("ACTIVATED", "panel", 1_700_000_000_000)]
            )
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_activating_a_vigente_activation_returns_it_unchanged() {
    let (env, first) = active_env().await;
    at(&env, T0 + 300_000);

    let reply = activate(&env, DEV_A).await;
    let body = reply.json();
    let listed = activations(&history(&env, DEV_A).await).len();

    assert_eq!(
        (reply.status, id_of(&body), without_id(&body), listed),
        (
            StatusCode::OK,
            id_of(&first),
            open(
                1_700_000_000_000,
                1_700_003_600_000,
                &[event("ACTIVATED", "panel", 1_700_000_000_000)]
            ),
            1
        )
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_activating_after_a_deactivation_creates_a_new_activation() {
    let (env, first) = active_env().await;
    at(&env, T0 + 1_000);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 2_000);

    let reply = activate(&env, DEV_A).await;
    let old = activations(&history(&env, DEV_A).await)
        .into_iter()
        .find(|activation| id_of(activation) == id_of(&first))
        .map(|activation| without_id(&activation));

    assert_eq!(
        (reply.status, id_of(&reply.json()) != id_of(&first), old),
        (
            StatusCode::CREATED,
            true,
            Some(closed(
                1_700_000_000_000,
                1_700_003_600_000,
                1_700_000_001_000,
                "DEACTIVATED",
                &[
                    event("ACTIVATED", "panel", 1_700_000_000_000),
                    event("DEACTIVATED", "panel", 1_700_000_001_000)
                ]
            ))
        )
    );
}

/// The old activation, as history shows it, after an activation at `when`
/// that follows an expiry; `expired_by_job` runs the job before.
async fn activate_after_expiry(
    expired_by_job: bool,
    when: i64,
) -> (StatusCode, bool, Option<Value>) {
    let (env, first) = active_env().await;
    at(&env, T0 + HOUR);
    if expired_by_job {
        expire(&env).await;
    }
    at(&env, when);

    let reply = activate(&env, DEV_A).await;
    let old = activations(&history(&env, DEV_A).await)
        .into_iter()
        .find(|activation| id_of(activation) == id_of(&first))
        .map(|activation| without_id(&activation));
    (reply.status, id_of(&reply.json()) != id_of(&first), old)
}

fn expired_at_t0_plus_h() -> Value {
    closed(
        1_700_000_000_000,
        1_700_003_600_000,
        1_700_003_600_000,
        "EXPIRED",
        &[
            event("ACTIVATED", "panel", 1_700_000_000_000),
            event("EXPIRED", "server", 1_700_003_600_000),
        ],
    )
}

/// TC-003
#[tokio::test]
async fn tc_003_activating_after_an_expiry_creates_a_new_activation() {
    let outcome = activate_after_expiry(true, T0 + HOUR + 1_000).await;

    assert_eq!(
        outcome,
        (StatusCode::CREATED, true, Some(expired_at_t0_plus_h()))
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_activating_at_the_end_before_the_job_creates_a_new_activation() {
    let outcome = activate_after_expiry(false, T0 + HOUR).await;

    assert_eq!(
        outcome,
        (StatusCode::CREATED, true, Some(expired_at_t0_plus_h()))
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_activate_ignores_the_body_the_headers_and_the_identity_state() {
    let env = env().await;
    type Variant<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);
    let variants: [Variant; 7] = [
        ("dev-1", &[], ""),
        (
            "dev-2",
            &[("content-type", "application/json")],
            r#"{"x":1}"#,
        ),
        ("dev-3", &[], "\u{1}garbage{{"),
        ("dev-4", &[(HEADER, FP_A)], ""),
        ("dev-5", &[(HEADER, FP_F)], ""),
        ("dev-6", &[], ""),
        ("dev-7", &[], ""),
    ];
    for (device, _, _) in &variants[..5] {
        env.db.insert_device(device, NAME, None, None, None).await;
    }
    env.db.cli().enrol("dev-6", NAME, FP_C);
    env.db.cli().revoke("dev-6");
    // `dev-7` enrolled with no fingerprint.
    env.db.insert_device("dev-7", NAME, None, None, None).await;

    let mut seen = Vec::new();
    for (device, headers, body) in variants {
        let reply = env
            .panel(request(
                Method::POST,
                &format!("/anti-theft/{device}/activate"),
                headers,
                body,
            ))
            .await;
        seen.push((reply.status, without_id(&reply.json())));
    }

    let expected = (
        StatusCode::CREATED,
        open(
            1_700_000_000_000,
            1_700_003_600_000,
            &[event("ACTIVATED", "panel", 1_700_000_000_000)],
        ),
    );
    assert_eq!(seen, vec![expected; 7]);
}

/// TC-005
#[tokio::test]
async fn tc_005_activating_an_unknown_device_is_404_and_creates_nothing() {
    let env = env().await;
    let devices_before = listed_ids(&env.panel(common::get("/devices", &[])).await.json());

    let reply = activate(&env, GHOST).await;
    let devices_after = listed_ids(&env.panel(common::get("/devices", &[])).await.json());
    let history_a = history(&env, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            devices_after == devices_before,
            history_a.status,
            history_a.json()
        ),
        (
            StatusCode::NOT_FOUND,
            true,
            StatusCode::OK,
            json!({ "activations": [] })
        )
    );
}

// ---------------------------------------------------------------------------
// Renew
// ---------------------------------------------------------------------------

/// TC-006
#[tokio::test]
async fn tc_006_renewal_counts_one_hour_from_the_renewal() {
    let (env, first) = active_env().await;
    at(&env, T0 + 600_000);

    let reply = renew(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (reply.status, id_of(&body), without_id(&body)),
        (
            StatusCode::OK,
            id_of(&first),
            open(
                1_700_000_000_000,
                1_700_004_200_000,
                &[
                    event("ACTIVATED", "panel", 1_700_000_000_000),
                    event("RENEWED", "panel", 1_700_000_600_000)
                ]
            )
        )
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_five_renewals_are_all_recorded_in_order() {
    let (env, _) = active_env().await;

    let mut statuses = Vec::new();
    for k in 1..=5 {
        at(&env, T0 + 600_000 * k);
        statuses.push(renew(&env, DEV_A).await.status);
    }
    let listed = activations_without_ids(&history(&env, DEV_A).await);

    assert_eq!(
        (statuses, listed),
        (
            vec![StatusCode::OK; 5],
            vec![open(
                1_700_000_000_000,
                1_700_006_600_000,
                &[
                    event("ACTIVATED", "panel", 1_700_000_000_000),
                    event("RENEWED", "panel", 1_700_000_600_000),
                    event("RENEWED", "panel", 1_700_001_200_000),
                    event("RENEWED", "panel", 1_700_001_800_000),
                    event("RENEWED", "panel", 1_700_002_400_000),
                    event("RENEWED", "panel", 1_700_003_000_000),
                ]
            )]
        )
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_renewing_a_device_never_activated_is_409() {
    let env = env().await;

    let reply = renew(&env, DEV_A).await;
    let listed = history(&env, DEV_A).await.json();

    assert_eq!(
        (is_conflict(&reply), listed),
        (true, json!({ "activations": [] }))
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_renewing_after_a_deactivation_is_409_and_changes_nothing() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);
    ok(deactivate(&env, DEV_A).await).await;
    let before = history(&env, DEV_A).await.json();
    at(&env, T0 + 2_000);

    let reply = renew(&env, DEV_A).await;
    let after = history(&env, DEV_A).await.json();

    assert_eq!((is_conflict(&reply), after == before), (true, true));
}

/// Renews at `when` after an activation at `T0`, with no expiry job.
async fn renew_past_the_end(when: i64) -> (bool, Vec<Value>) {
    let (env, _) = active_env().await;
    at(&env, when);

    let reply = renew(&env, DEV_A).await;
    (
        is_conflict(&reply),
        activations_without_ids(&history(&env, DEV_A).await),
    )
}

/// TC-008
#[tokio::test]
async fn tc_008_renewing_at_the_exact_end_is_409_and_does_not_reopen() {
    let outcome = renew_past_the_end(T0 + HOUR).await;

    assert_eq!(outcome, (true, vec![expired_at_t0_plus_h()]));
}

/// TC-008
#[tokio::test]
async fn tc_008_renewing_past_the_end_before_the_job_is_409_and_does_not_reopen() {
    let outcome = renew_past_the_end(T0 + HOUR + 5_000).await;

    assert_eq!(outcome, (true, vec![expired_at_t0_plus_h()]));
}

/// TC-010
#[tokio::test]
async fn tc_010_renewing_an_unknown_device_is_404() {
    let env = env().await;

    let ghost = renew(&env, GHOST).await;
    let known = renew(&env, DEV_A).await;

    assert_eq!(
        (ghost.status, known.status),
        (StatusCode::NOT_FOUND, StatusCode::CONFLICT)
    );
}

// ---------------------------------------------------------------------------
// Deactivate
// ---------------------------------------------------------------------------

/// TC-011
#[tokio::test]
async fn tc_011_deactivate_closes_the_activation_without_moving_its_end() {
    let (env, first) = active_env().await;
    at(&env, T0 + 120_000);

    let reply = deactivate(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (reply.status, id_of(&body), without_id(&body)),
        (
            StatusCode::OK,
            id_of(&first),
            closed(
                1_700_000_000_000,
                1_700_003_600_000,
                1_700_000_120_000,
                "DEACTIVATED",
                &[
                    event("ACTIVATED", "panel", 1_700_000_000_000),
                    event("DEACTIVATED", "panel", 1_700_000_120_000)
                ]
            )
        )
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_deactivating_a_device_never_activated_is_409() {
    let env = env().await;

    let reply = deactivate(&env, DEV_A).await;
    let listed = history(&env, DEV_A).await.json();

    assert_eq!(
        (is_conflict(&reply), listed),
        (true, json!({ "activations": [] }))
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_deactivating_twice_is_409_and_changes_nothing() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);
    ok(deactivate(&env, DEV_A).await).await;
    let before = history(&env, DEV_A).await.json();
    at(&env, T0 + 2_000);

    let reply = deactivate(&env, DEV_A).await;
    let after = history(&env, DEV_A).await.json();

    assert_eq!((is_conflict(&reply), after == before), (true, true));
}

/// TC-012
#[tokio::test]
async fn tc_012_deactivating_an_expired_activation_is_409_and_changes_nothing() {
    let (env, _) = active_env().await;
    at(&env, T0 + HOUR);
    expire(&env).await;
    at(&env, T0 + HOUR + 1_000);

    let reply = deactivate(&env, DEV_A).await;
    let listed = activations_without_ids(&history(&env, DEV_A).await);

    assert_eq!(
        (is_conflict(&reply), listed),
        (true, vec![expired_at_t0_plus_h()])
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_a_deactivated_activation_never_expires_afterwards() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 2 * HOUR);
    expire(&env).await;

    let listed = activations_without_ids(&history(&env, DEV_A).await);

    assert_eq!(
        listed,
        vec![closed(
            1_700_000_000_000,
            1_700_003_600_000,
            1_700_000_001_000,
            "DEACTIVATED",
            &[
                event("ACTIVATED", "panel", 1_700_000_000_000),
                event("DEACTIVATED", "panel", 1_700_000_001_000)
            ]
        )]
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_an_expired_activation_takes_no_event_after_its_end() {
    let (env, _) = active_env().await;
    at(&env, T0 + HOUR);
    expire(&env).await;
    at(&env, T0 + HOUR + 1_000);

    let deactivated = deactivate(&env, DEV_A).await;
    let renewed = renew(&env, DEV_A).await;
    let listed = activations_without_ids(&history(&env, DEV_A).await);

    assert_eq!(
        (is_conflict(&deactivated), is_conflict(&renewed), listed),
        (true, true, vec![expired_at_t0_plus_h()])
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_deactivating_an_unknown_device_is_404() {
    let env = env().await;

    let ghost = deactivate(&env, GHOST).await;
    let known = deactivate(&env, DEV_A).await;

    assert_eq!(
        (ghost.status, known.status),
        (StatusCode::NOT_FOUND, StatusCode::CONFLICT)
    );
}

// ---------------------------------------------------------------------------
// Panel queries
// ---------------------------------------------------------------------------

/// TC-021
#[tokio::test]
async fn tc_021_the_vigente_activation_is_shown() {
    let (env, first) = active_env().await;

    let reply = current(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (
            reply.status,
            keys_of(&body),
            id_of(&body["activation"]),
            without_id(&body["activation"])
        ),
        (
            StatusCode::OK,
            vec!["activation".to_string()],
            id_of(&first),
            open(
                1_700_000_000_000,
                1_700_003_600_000,
                &[event("ACTIVATED", "panel", 1_700_000_000_000)]
            )
        )
    );
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

/// TC-021
#[tokio::test]
async fn tc_021_a_device_never_activated_shows_no_activation() {
    let env = env().await;

    let reply = current(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({ "activation": null }))
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_a_closed_activation_is_not_shown_as_vigente() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);
    ok(deactivate(&env, DEV_A).await).await;

    let reply = current(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({ "activation": null }))
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_history_lists_every_activation_newest_first_with_all_events() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + 600_000);
    ok(renew(&env, DEV_A).await).await;
    at(&env, T0 + 1_200_000);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 2 * HOUR);
    activated(&env, DEV_A).await;
    at(&env, T0 + 3 * HOUR);
    expire(&env).await;
    at(&env, T0 + 4 * HOUR);
    activated(&env, DEV_A).await;
    at(&env, T0 + 4 * HOUR + 60_000);
    ok(renew(&env, DEV_A).await).await;

    let reply = history(&env, DEV_A).await;

    assert_eq!(
        (reply.status, activations_without_ids(&reply)),
        (
            StatusCode::OK,
            vec![
                open(
                    1_700_014_400_000,
                    1_700_018_060_000,
                    &[
                        event("ACTIVATED", "panel", 1_700_014_400_000),
                        event("RENEWED", "panel", 1_700_014_460_000)
                    ]
                ),
                closed(
                    1_700_007_200_000,
                    1_700_010_800_000,
                    1_700_010_800_000,
                    "EXPIRED",
                    &[
                        event("ACTIVATED", "panel", 1_700_007_200_000),
                        event("EXPIRED", "server", 1_700_010_800_000)
                    ]
                ),
                closed(
                    1_700_000_000_000,
                    1_700_004_200_000,
                    1_700_001_200_000,
                    "DEACTIVATED",
                    &[
                        event("ACTIVATED", "panel", 1_700_000_000_000),
                        event("RENEWED", "panel", 1_700_000_600_000),
                        event("DEACTIVATED", "panel", 1_700_001_200_000)
                    ]
                ),
            ]
        )
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_history_of_a_device_without_activations_is_empty() {
    let env = env().await;

    let reply = history(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({ "activations": [] }))
    );
}

/// The entry of `history` with the id of `activation`.
async fn in_history(env: &LockEnv, activation: &Value) -> Option<Value> {
    activations(&history(env, DEV_A).await)
        .into_iter()
        .find(|entry| id_of(entry) == id_of(activation))
}

/// TC-024
#[tokio::test]
async fn tc_024_the_activate_answer_equals_history_and_the_current_view() {
    let (env, body) = active_env().await;

    let listed = in_history(&env, &body).await;
    let shown = current(&env, DEV_A).await.json()["activation"].clone();

    assert_eq!((listed, shown), (Some(body.clone()), body));
}

/// TC-024
#[tokio::test]
async fn tc_024_the_renew_answer_equals_history_and_the_current_view() {
    let (env, _) = active_env().await;
    at(&env, T0 + 60_000);
    let body = ok(renew(&env, DEV_A).await).await;

    let listed = in_history(&env, &body).await;
    let shown = current(&env, DEV_A).await.json()["activation"].clone();

    assert_eq!((listed, shown), (Some(body.clone()), body));
}

/// TC-024
#[tokio::test]
async fn tc_024_the_deactivate_answer_equals_history() {
    let (env, _) = active_env().await;
    at(&env, T0 + 60_000);
    let body = ok(deactivate(&env, DEV_A).await).await;

    let listed = in_history(&env, &body).await;

    assert_eq!(listed, Some(body));
}

/// TC-025
#[tokio::test]
async fn tc_025_panel_queries_ignore_any_fingerprint_header_and_change_nothing() {
    let (env, _) = active_env().await;
    at(&env, T0 + 60_000);
    ok(renew(&env, DEV_A).await).await;
    let before = history(&env, DEV_A).await;

    let mut seen = Vec::new();
    for headers in [vec![], vec![(HEADER, FP_F)], vec![(HEADER, FP_B)]] {
        for path in ["/anti-theft/dev-a", "/anti-theft/dev-a/history"] {
            let reply = env.panel(request(Method::GET, path, &headers, "")).await;
            seen.push((path, reply.status, reply.json()));
        }
    }
    let after = history(&env, DEV_A).await;
    let shown = current(&env, DEV_A).await;
    let expected = [
        ("/anti-theft/dev-a", StatusCode::OK, shown.json()),
        ("/anti-theft/dev-a/history", StatusCode::OK, before.json()),
    ];

    assert_eq!(
        (seen, before.status, after.json() == before.json()),
        (
            expected.iter().cycle().take(6).cloned().collect::<Vec<_>>(),
            StatusCode::OK,
            true
        )
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_panel_queries_of_an_unknown_device_are_404() {
    let env = env().await;

    let statuses = [
        current(&env, GHOST).await.status,
        history(&env, GHOST).await.status,
        current(&env, DEV_A).await.status,
        history(&env, DEV_A).await.status,
    ];

    assert_eq!(
        statuses,
        [
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND,
            StatusCode::OK,
            StatusCode::OK
        ]
    );
}

/// TC-027
#[tokio::test]
async fn tc_027_events_in_the_same_millisecond_keep_the_order_they_happened() {
    let (env, _) = active_env().await;
    ok(renew(&env, DEV_A).await).await;

    let listed = activations_without_ids(&history(&env, DEV_A).await);

    assert_eq!(
        listed,
        vec![open(
            1_700_000_000_000,
            1_700_003_600_000,
            &[
                event("ACTIVATED", "panel", 1_700_000_000_000),
                event("RENEWED", "panel", 1_700_000_000_000)
            ]
        )]
    );
}

// ---------------------------------------------------------------------------
// Device API status
// ---------------------------------------------------------------------------

/// TC-028
#[tokio::test]
async fn tc_028_the_device_sees_its_vigente_activation_and_its_end() {
    let (env, _) = active_env().await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;
    let panel_end = current(&env, DEV_A).await.json()["activation"]["ends_at"].clone();

    assert_eq!(
        (reply.status, reply.json(), panel_end),
        (
            StatusCode::OK,
            device_state(true, Some(1_700_003_600_000)),
            Value::from(1_700_003_600_000_i64)
        )
    );
}

/// TC-028
#[tokio::test]
async fn tc_028_a_device_without_activation_sees_it_inactive() {
    let env = env().await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!((reply.status, reply.json()), (StatusCode::OK, inactive()));
}

/// TC-029
#[tokio::test]
async fn tc_029_the_device_sees_the_new_end_after_a_renewal() {
    let (env, _) = active_env().await;
    at(&env, T0 + 600_000);
    ok(renew(&env, DEV_A).await).await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, device_state(true, Some(1_700_004_200_000)))
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_the_device_sees_it_inactive_after_a_deactivation() {
    let (env, _) = active_env().await;
    at(&env, T0 + 600_000);
    ok(deactivate(&env, DEV_A).await).await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!((reply.status, reply.json()), (StatusCode::OK, inactive()));
}

/// TC-029
#[tokio::test]
async fn tc_029_the_device_sees_it_inactive_at_the_end_before_the_job() {
    let (env, _) = active_env().await;
    at(&env, T0 + HOUR);

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!((reply.status, reply.json()), (StatusCode::OK, inactive()));
}

/// TC-030
#[tokio::test]
async fn tc_030_every_identity_failure_is_the_same_401_as_telemetry() {
    let (env, _) = active_env().await;
    env.enrol_revoked();
    activated(&env, DEV_REV).await;
    let cases: [(&str, Option<&str>); 5] = [
        (DEV_A, None),
        (DEV_A, Some(FP_F)),
        (DEV_A, Some(FP_B)),
        (DEV_GONE, Some(FP_A)),
        (DEV_REV, Some(FP_C)),
    ];

    let mut differing = Vec::new();
    for (device, fingerprint) in cases {
        let state = status(&env, device, fingerprint).await;
        let telemetry = env
            .device_api(fix_request(device, fingerprint, VALID))
            .await;
        let seen = (state.status, state.headers.clone(), state.body.clone());
        let expected = (StatusCode::UNAUTHORIZED, telemetry.headers, telemetry.body);
        if seen != expected || telemetry.status != StatusCode::UNAUTHORIZED {
            differing.push((device, fingerprint, state.status, state.text()));
        }
    }

    assert_eq!(differing, vec![]);
}

/// TC-031
#[tokio::test]
async fn tc_031_each_device_sees_only_its_own_state_with_two_keys() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 2_000);
    activated(&env, DEV_A).await;
    at(&env, T0 + 3_000);
    ok(renew(&env, DEV_A).await).await;
    at(&env, T0 + 5_000);
    activated(&env, DEV_B).await;

    let a = status(&env, DEV_A, Some(FP_A)).await;
    let b = status(&env, DEV_B, Some(FP_B)).await;

    assert_eq!(
        (a.json(), b.json()),
        (
            json!({ "active": true, "ends_at": 1_700_003_603_000_i64 }),
            json!({ "active": true, "ends_at": 1_700_003_605_000_i64 })
        )
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_reading_the_status_does_not_change_the_last_contact() {
    let (env, _) = active_env().await;
    env.db
        .set_last_contact(DEV_A, Some(1_699_000_000_000))
        .await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;
    let last_contact = listed_last_contact(&env.routers.panel, DEV_A).await;

    assert_eq!(
        (reply.status, last_contact),
        (StatusCode::OK, Some(1_699_000_000_000))
    );
}

// ---------------------------------------------------------------------------
// Errors, concurrency, isolation
// ---------------------------------------------------------------------------

/// What `dev-b` sees on every route.
async fn view_of_b(env: &LockEnv) -> (Value, Value, Value) {
    (
        current(env, DEV_B).await.json(),
        history(env, DEV_B).await.json(),
        status(env, DEV_B, Some(FP_B)).await.json(),
    )
}

/// TC-033
#[tokio::test]
async fn tc_033_actions_on_one_device_never_change_another() {
    let env = env().await;
    let mut statuses = Vec::new();
    let mut views = Vec::new();

    statuses.push(activate(&env, DEV_A).await.status);
    views.push(view_of_b(&env).await);
    at(&env, T0 + 60_000);
    statuses.push(renew(&env, DEV_A).await.status);
    views.push(view_of_b(&env).await);
    at(&env, T0 + 120_000);
    statuses.push(deactivate(&env, DEV_A).await.status);
    views.push(view_of_b(&env).await);
    statuses.push(activate(&env, DEV_A).await.status);
    at(&env, T0 + 120_000 + HOUR);
    expire(&env).await;
    views.push(view_of_b(&env).await);

    let untouched = (
        json!({ "activation": null }),
        json!({ "activations": [] }),
        inactive(),
    );
    assert_eq!(
        (statuses, views),
        (
            vec![
                StatusCode::CREATED,
                StatusCode::OK,
                StatusCode::OK,
                StatusCode::CREATED
            ],
            vec![untouched; 4]
        )
    );
}

const REPETITIONS: usize = 20;

/// TC-034
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_034_two_concurrent_activations_create_exactly_one() {
    let env = env().await;
    let mut wrong = Vec::new();
    for rep in 0..REPETITIONS {
        let device = format!("dev-c{rep}");
        env.db.insert_device(&device, NAME, None, None, None).await;
        let path = format!("/anti-theft/{device}/activate");
        let first = tokio::spawn(common::reply_owned(
            env.routers.panel.clone(),
            request(Method::POST, &path, &[], ""),
        ));
        let second = tokio::spawn(common::reply_owned(
            env.routers.panel.clone(),
            request(Method::POST, &path, &[], ""),
        ));
        let (first, second) = (first.await.unwrap(), second.await.unwrap());
        let mut statuses = vec![first.status.as_u16(), second.status.as_u16()];
        statuses.sort_unstable();
        let listed = env
            .panel(request(
                Method::GET,
                &format!("/anti-theft/{device}/history"),
                &[],
                "",
            ))
            .await;
        let listed = activations_without_ids(&listed);
        let one = vec![open(
            1_700_000_000_000,
            1_700_003_600_000,
            &[event("ACTIVATED", "panel", 1_700_000_000_000)],
        )];
        let same_id =
            id_of(&first.json()).is_some() && id_of(&first.json()) == id_of(&second.json());
        if statuses != [200, 201] || !same_id || listed != one {
            wrong.push((rep, statuses, same_id, listed.len()));
        }
    }

    assert_eq!(wrong, vec![]);
}

/// TC-035
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_035_concurrent_renew_and_deactivate_never_leave_an_event_after_the_close() {
    let env = env().await;
    let mut wrong = Vec::new();
    for rep in 0..REPETITIONS {
        let device = format!("dev-c{rep}");
        env.db.insert_device(&device, NAME, None, None, None).await;
        activated(&env, &device).await;
        let renewing = tokio::spawn(common::reply_owned(
            env.routers.panel.clone(),
            request(
                Method::POST,
                &format!("/anti-theft/{device}/renew"),
                &[],
                "",
            ),
        ));
        let closing = tokio::spawn(common::reply_owned(
            env.routers.panel.clone(),
            request(
                Method::POST,
                &format!("/anti-theft/{device}/deactivate"),
                &[],
                "",
            ),
        ));
        let (renewed, closed_reply) = (renewing.await.unwrap(), closing.await.unwrap());
        let events: Vec<String> = stored_events(&env.db.path, &device)
            .await
            .into_iter()
            .map(|(kind, _, _)| kind)
            .collect();
        let renew_first =
            renewed.status == StatusCode::OK && events == ["ACTIVATED", "RENEWED", "DEACTIVATED"];
        let close_first =
            renewed.status == StatusCode::CONFLICT && events == ["ACTIVATED", "DEACTIVATED"];
        if closed_reply.status != StatusCode::OK || !(renew_first || close_first) {
            wrong.push((rep, renewed.status, closed_reply.status, events));
        }
    }

    assert_eq!(wrong, vec![]);
}

/// TC-036
#[tokio::test]
async fn tc_036_a_failing_activation_is_503_and_leaves_no_activation() {
    let env = env().await;
    env.db.execute(EVENT_FAULT).await;

    let reply = activate(&env, DEV_A).await;
    env.db.execute(REMOVE_EVENT_FAULT).await;
    let listed = history(&env, DEV_A).await.json();

    assert_eq!(
        (reply.status, listed),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({ "activations": [] })
        )
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_a_failing_renewal_is_503_and_does_not_move_the_end() {
    let (env, _) = active_env().await;
    let before = history(&env, DEV_A).await;
    env.db.execute(EVENT_FAULT).await;
    at(&env, T0 + 60_000);

    let reply = renew(&env, DEV_A).await;
    env.db.execute(REMOVE_EVENT_FAULT).await;
    let after = history(&env, DEV_A).await;

    assert_eq!(
        (reply.status, before.status, after.json() == before.json()),
        (StatusCode::SERVICE_UNAVAILABLE, StatusCode::OK, true)
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_a_failing_deactivation_is_503_and_does_not_close() {
    let (env, _) = active_env().await;
    let before = history(&env, DEV_A).await;
    env.db.execute(EVENT_FAULT).await;
    at(&env, T0 + 60_000);

    let reply = deactivate(&env, DEV_A).await;
    env.db.execute(REMOVE_EVENT_FAULT).await;
    let after = history(&env, DEV_A).await;

    assert_eq!(
        (reply.status, before.status, after.json() == before.json()),
        (StatusCode::SERVICE_UNAVAILABLE, StatusCode::OK, true)
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_every_route_is_503_when_the_database_is_closed() {
    let (env, _) = active_env().await;
    env.db.pool.close().await;

    let statuses = [
        activate(&env, DEV_A).await.status,
        renew(&env, DEV_A).await.status,
        deactivate(&env, DEV_A).await.status,
        current(&env, DEV_A).await.status,
        history(&env, DEV_A).await.status,
        status(&env, DEV_A, Some(FP_A)).await.status,
    ];

    assert_eq!(statuses, [StatusCode::SERVICE_UNAVAILABLE; 6]);
}

/// The violations of the one-hour bound in the stored rows at `now`.
async fn bound_violations(env: &LockEnv, now: i64) -> Vec<String> {
    let rows = stored_activations(&env.db.path, DEV_A).await;
    let mut connection_events = Vec::new();
    for activation in &rows {
        connection_events.push(events_of_activation(env, activation.id).await);
    }
    let mut violations = Vec::new();
    for (activation, events) in rows.iter().zip(connection_events) {
        let Some(ends_at) = activation.ends_at else {
            violations.push(format!("activation {} has no end", activation.id));
            continue;
        };
        let vigente = activation.ended_at.is_none() && ends_at > now;
        let last = events
            .iter()
            .filter(|(kind, _)| kind == "ACTIVATED" || kind == "RENEWED")
            .map(|(_, at)| *at)
            .max();
        if vigente && last.map(|at| at + HOUR) != Some(ends_at) {
            violations.push(format!(
                "activation {} ends at {ends_at}, last start {last:?}",
                activation.id
            ));
        }
    }
    violations
}

async fn events_of_activation(env: &LockEnv, id: i64) -> Vec<(String, i64)> {
    let all = activations(&history(env, DEV_A).await);
    all.iter()
        .find(|activation| id_of(activation) == Some(id))
        .and_then(|activation| activation["events"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|event| {
            (
                event["type"].as_str().unwrap_or_default().to_string(),
                event["at"].as_i64().unwrap_or_default(),
            )
        })
        .collect()
}

/// TC-037
#[tokio::test]
async fn tc_037_every_vigente_activation_ends_one_hour_after_its_last_start() {
    let env = env().await;
    let mut statuses = Vec::new();
    let mut violations = Vec::new();

    statuses.push(activate(&env, DEV_A).await.status);
    violations.extend(bound_violations(&env, T0).await);
    for k in 1..=3 {
        at(&env, T0 + 600_000 * k);
        statuses.push(renew(&env, DEV_A).await.status);
        violations.extend(bound_violations(&env, T0 + 600_000 * k).await);
    }
    at(&env, T0 + 2_400_000);
    statuses.push(deactivate(&env, DEV_A).await.status);
    violations.extend(bound_violations(&env, T0 + 2_400_000).await);
    at(&env, T0 + 3_000_000);
    statuses.push(activate(&env, DEV_A).await.status);
    violations.extend(bound_violations(&env, T0 + 3_000_000).await);
    at(&env, T0 + 3_000_000 + HOUR);
    expire(&env).await;
    violations.extend(bound_violations(&env, T0 + 3_000_000 + HOUR).await);
    let stored = stored_activations(&env.db.path, DEV_A).await.len();

    assert_eq!(
        (statuses, stored, violations),
        (
            vec![
                StatusCode::CREATED,
                StatusCode::OK,
                StatusCode::OK,
                StatusCode::OK,
                StatusCode::OK,
                StatusCode::CREATED
            ],
            2,
            Vec::<String>::new()
        )
    );
}

// ---------------------------------------------------------------------------
// Listeners
// ---------------------------------------------------------------------------

/// TC-038
#[tokio::test]
async fn tc_038_panel_routes_do_not_exist_on_the_device_api() {
    let env = env().await;
    let routes = [
        (Method::POST, "/anti-theft/dev-a/activate"),
        (Method::POST, "/anti-theft/dev-a/renew"),
        (Method::POST, "/anti-theft/dev-a/deactivate"),
        (Method::GET, "/anti-theft/dev-a"),
        (Method::GET, "/anti-theft/dev-a/history"),
    ];

    let mut statuses = Vec::new();
    for headers in [vec![(HEADER, FP_A)], vec![]] {
        for (method, path) in &routes {
            let reply = env
                .device_api(request(method.clone(), path, &headers, ""))
                .await;
            statuses.push(reply.status);
        }
    }
    let listed = history(&env, DEV_A).await;

    assert_eq!(
        (statuses, listed.status, listed.json()),
        (
            vec![StatusCode::NOT_FOUND; 10],
            StatusCode::OK,
            json!({ "activations": [] })
        )
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_the_device_route_does_not_exist_on_the_panel() {
    let env = env().await;

    let with_header = env.panel(status_request(DEV_A, Some(FP_A))).await;
    let without = env.panel(status_request(DEV_A, None)).await;
    let device_api = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (with_header.status, without.status, device_api.status),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND, StatusCode::OK)
    );
}

//! The device activates its own anti-theft mode on the device API (#232,
//! part of #150): `POST /anti-theft-status/{device}/activate`, its effect on
//! the panel and on the device's status, the routes the device does not
//! have, identity, last contact, concurrency, faults, expiry, deletion and
//! the README. Both routers of one server run in process on a temporary
//! database, with a manual clock. TC-001..TC-016.

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::anti_theft::*;
use common::lock::{DEV_A, DEV_B, DEV_GONE, DEV_REV, LockEnv};
use common::{
    D, FP_A, FP_B, FP_C, FP_F, HEADER, Reply, VALID, delete, fix_request, listed_last_contact,
    reply_owned, request,
};
use serde_json::{Value, json};

/// `T` of the test cases.
const T: i64 = 1_893_495_900_000;
/// `T + 1h`.
const T_1H: i64 = 1_893_499_500_000;
/// `T + 2h`.
const T_2H: i64 = 1_893_503_100_000;
/// `T + 10 min`.
const T_10M: i64 = 1_893_496_500_000;

async fn env() -> LockEnv {
    LockEnv::new(T).await
}

/// `POST /anti-theft-status/{device}/{action}` with the fingerprint, when
/// given, and no body.
fn device_post(device: &str, action: &str, fingerprint: Option<&str>) -> Request<Body> {
    let headers: Vec<(&str, &str)> = fingerprint.map(|fp| (HEADER, fp)).into_iter().collect();
    request(
        Method::POST,
        &format!("/anti-theft-status/{device}/{action}"),
        &headers,
        "",
    )
}

/// The device's activation on the device API.
async fn device_activate(env: &LockEnv, device: &str, fingerprint: Option<&str>) -> Reply {
    env.device_api(device_post(device, "activate", fingerprint))
        .await
}

/// `dev-a` activates itself; the reply must be `201`.
async fn device_activated(env: &LockEnv) -> Reply {
    let reply = device_activate(env, DEV_A, Some(FP_A)).await;
    assert_eq!(
        reply.status,
        StatusCode::CREATED,
        "the device activation must create: {}",
        reply.text()
    );
    reply
}

fn active_until(ends_at: i64) -> Value {
    device_state(true, Some(ends_at))
}

// ---------------------------------------------------------------------------
// Activate
// ---------------------------------------------------------------------------

/// TC-001
#[tokio::test]
async fn tc_001_device_activation_creates_one_activation_and_one_device_event() {
    let env = env().await;

    let reply = device_activate(&env, DEV_A, Some(FP_A)).await;
    let rows: Vec<(i64, Option<i64>)> = stored_activations(&env.db.path, DEV_A)
        .await
        .into_iter()
        .map(|row| (row.started_at, row.ends_at))
        .collect();
    let events = stored_events(&env.db.path, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json(), rows, events),
        (
            StatusCode::CREATED,
            json!({ "active": true, "ends_at": 1_893_499_500_000_i64 }),
            vec![(1_893_495_900_000, Some(1_893_499_500_000))],
            vec![row("ACTIVATED", "device", 1_893_495_900_000)]
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_activating_again_is_200_with_the_same_end_and_nothing_new() {
    let env = env().await;
    device_activated(&env).await;
    at(&env, T_10M);

    let second = device_activate(&env, DEV_A, Some(FP_A)).await;
    let third = device_activate(&env, DEV_A, Some(FP_A)).await;
    let ends: Vec<Option<i64>> = stored_activations(&env.db.path, DEV_A)
        .await
        .into_iter()
        .map(|row| row.ends_at)
        .collect();
    let events = stored_events(&env.db.path, DEV_A).await;

    assert_eq!(
        (
            second.status,
            second.json(),
            third.status,
            third.json(),
            ends,
            events
        ),
        (
            StatusCode::OK,
            active_until(1_893_499_500_000),
            StatusCode::OK,
            active_until(1_893_499_500_000),
            vec![Some(1_893_499_500_000)],
            vec![row("ACTIVATED", "device", 1_893_495_900_000)]
        )
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_activating_over_a_panel_activation_is_200_and_logs_nothing() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T_10M);

    let reply = device_activate(&env, DEV_A, Some(FP_A)).await;
    let events = stored_events(&env.db.path, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json(), events),
        (
            StatusCode::OK,
            active_until(1_893_499_500_000),
            vec![row("ACTIVATED", "panel", 1_893_495_900_000)]
        )
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_the_panel_and_the_status_show_the_device_activation() {
    let env = env().await;
    let created = device_activated(&env).await;

    let shown = without_id(&current(&env, DEV_A).await.json()["activation"]);
    let listed = activations_without_ids(&history(&env, DEV_A).await);
    let state = status(&env, DEV_A, Some(FP_A)).await;

    let expected = open(
        1_893_495_900_000,
        1_893_499_500_000,
        &[event("ACTIVATED", "device", 1_893_495_900_000)],
    );
    assert_eq!(
        (shown, listed, state.status, state.json()),
        (
            expected.clone(),
            vec![expected],
            StatusCode::OK,
            created.json()
        )
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_the_panel_renews_and_deactivates_a_device_activation() {
    let env = env().await;
    device_activated(&env).await;
    at(&env, T + 600_000);
    let renewed = renew(&env, DEV_A).await.status;
    at(&env, T + 1_200_000);
    let deactivated = deactivate(&env, DEV_A).await.status;

    let listed = activations_without_ids(&history(&env, DEV_A).await);
    let state = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (renewed, deactivated, listed, state),
        (
            StatusCode::OK,
            StatusCode::OK,
            vec![closed(
                1_893_495_900_000,
                1_893_500_100_000,
                1_893_497_100_000,
                "DEACTIVATED",
                &[
                    event("ACTIVATED", "device", 1_893_495_900_000),
                    event("RENEWED", "panel", 1_893_496_500_000),
                    event("DEACTIVATED", "panel", 1_893_497_100_000)
                ]
            )],
            json!({ "active": false, "ends_at": null })
        )
    );
}

/// Sends `action` on the device API twice (with the fingerprint and without
/// it) after an activation made by `by_device` or by the panel; returns the
/// statuses, whether the stored rows changed, and the device status.
async fn device_cannot(action: &str, by_device: bool) -> (Vec<StatusCode>, bool, Value) {
    let env = env().await;
    if by_device {
        device_activated(&env).await;
    } else {
        activated(&env, DEV_A).await;
    }
    let before = (
        stored_activations(&env.db.path, DEV_A).await,
        stored_events(&env.db.path, DEV_A).await,
    );
    at(&env, T_10M);

    let mut statuses = Vec::new();
    for fingerprint in [Some(FP_A), None] {
        statuses.push(
            env.device_api(device_post(DEV_A, action, fingerprint))
                .await
                .status,
        );
    }
    let after = (
        stored_activations(&env.db.path, DEV_A).await,
        stored_events(&env.db.path, DEV_A).await,
    );
    let state = status(&env, DEV_A, Some(FP_A)).await.json();
    (statuses, after != before, state)
}

/// TC-006
#[tokio::test]
async fn tc_006_the_device_cannot_deactivate_its_own_activation() {
    let outcome = device_cannot("deactivate", true).await;

    assert_eq!(
        outcome,
        (
            vec![StatusCode::NOT_FOUND; 2],
            false,
            active_until(1_893_499_500_000)
        )
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_the_device_cannot_deactivate_a_panel_activation() {
    let outcome = device_cannot("deactivate", false).await;

    assert_eq!(
        outcome,
        (
            vec![StatusCode::NOT_FOUND; 2],
            false,
            active_until(1_893_499_500_000)
        )
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_the_device_cannot_renew() {
    let outcome = device_cannot("renew", true).await;

    assert_eq!(
        outcome,
        (
            vec![StatusCode::NOT_FOUND; 2],
            false,
            active_until(1_893_499_500_000)
        )
    );
}

// ---------------------------------------------------------------------------
// Listeners
// ---------------------------------------------------------------------------

/// TC-008
#[tokio::test]
async fn tc_008_panel_anti_theft_routes_are_absent_from_the_device_api() {
    let env = env().await;
    let routes = [
        (Method::POST, "/anti-theft/dev-a/activate"),
        (Method::POST, "/anti-theft/dev-a/renew"),
        (Method::POST, "/anti-theft/dev-a/deactivate"),
        (Method::GET, "/anti-theft/dev-a"),
        (Method::GET, "/anti-theft/dev-a/history"),
    ];

    let mut statuses = Vec::new();
    for (method, path) in routes {
        let reply = env
            .device_api(request(method, path, &[(HEADER, FP_A)], ""))
            .await;
        statuses.push(reply.status);
    }

    assert_eq!(
        (statuses, counts(&env.db.path).await),
        (vec![StatusCode::NOT_FOUND; 5], (0, 0))
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_the_device_activate_route_is_absent_from_the_panel() {
    let env = env().await;

    let with_header = env
        .panel(device_post(DEV_A, "activate", Some(FP_A)))
        .await
        .status;
    let without = env.panel(device_post(DEV_A, "activate", None)).await.status;

    assert_eq!(
        (with_header, without, counts(&env.db.path).await),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND, (0, 0))
    );
}

// ---------------------------------------------------------------------------
// Identity and last contact
// ---------------------------------------------------------------------------

/// TC-010
#[tokio::test]
async fn tc_010_every_identity_failure_is_the_telemetry_401_and_creates_nothing() {
    let env = env().await;
    env.enrol_revoked();
    let cases: [(&str, Option<&str>); 5] = [
        (DEV_A, None),
        (DEV_A, Some(FP_F)),
        (DEV_A, Some(FP_B)),
        (DEV_GONE, Some(FP_A)),
        (DEV_REV, Some(FP_C)),
    ];

    let mut differing = Vec::new();
    for (device, fingerprint) in cases {
        let activation = device_activate(&env, device, fingerprint).await;
        let telemetry = env
            .device_api(fix_request(device, fingerprint, VALID))
            .await;
        let seen = (activation.status, activation.body.clone());
        let expected = (StatusCode::UNAUTHORIZED, telemetry.body.clone());
        if seen != expected || telemetry.status != StatusCode::UNAUTHORIZED {
            differing.push((device, fingerprint, activation.status, activation.text()));
        }
    }
    let state = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (differing, counts(&env.db.path).await, state),
        (vec![], (0, 0), inactive())
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_activating_does_not_change_the_last_contact() {
    let env = env().await;
    env.db
        .set_last_contact(DEV_A, Some(1_893_000_000_000))
        .await;

    let first = device_activate(&env, DEV_A, Some(FP_A)).await.status;
    let second = device_activate(&env, DEV_A, Some(FP_A)).await.status;
    let queried = status(&env, DEV_A, Some(FP_A)).await.status;
    let last_contact = listed_last_contact(&env.routers.panel, DEV_A).await;

    assert_eq!(
        (first, second, queried, last_contact),
        (
            StatusCode::CREATED,
            StatusCode::OK,
            StatusCode::OK,
            Some(1_893_000_000_000)
        )
    );
}

// ---------------------------------------------------------------------------
// Concurrency and faults
// ---------------------------------------------------------------------------

const REPETITIONS: usize = 10;

/// TC-012
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_012_two_concurrent_device_activations_answer_one_201_and_one_200() {
    let mut wrong = Vec::new();
    for rep in 0..REPETITIONS {
        let env = env().await;
        let first = tokio::spawn(reply_owned(
            env.routers.device.clone(),
            device_post(DEV_A, "activate", Some(FP_A)),
        ));
        let second = tokio::spawn(reply_owned(
            env.routers.device.clone(),
            device_post(DEV_A, "activate", Some(FP_A)),
        ));
        let (first, second) = (first.await.unwrap(), second.await.unwrap());
        let mut statuses = vec![first.status.as_u16(), second.status.as_u16()];
        statuses.sort_unstable();
        let bodies = (first.json(), second.json());
        let events = stored_events(&env.db.path, DEV_A).await;
        let expected_body = active_until(1_893_499_500_000);
        if statuses != [200, 201]
            || bodies != (expected_body.clone(), expected_body)
            || counts(&env.db.path).await != (1, 1)
            || events != vec![row("ACTIVATED", "device", 1_893_495_900_000)]
        {
            wrong.push((rep, statuses, events));
        }
    }

    assert_eq!(wrong, vec![]);
}

/// TC-012
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_012_concurrent_panel_and_device_activations_create_exactly_one() {
    let mut wrong = Vec::new();
    for rep in 0..REPETITIONS {
        let env = env().await;
        let device = tokio::spawn(reply_owned(
            env.routers.device.clone(),
            device_post(DEV_A, "activate", Some(FP_A)),
        ));
        let panel = tokio::spawn(reply_owned(
            env.routers.panel.clone(),
            request(Method::POST, "/anti-theft/dev-a/activate", &[], ""),
        ));
        let (device, panel) = (device.await.unwrap(), panel.await.unwrap());
        let events = stored_events(&env.db.path, DEV_A).await;
        let pair = (device.status.as_u16(), panel.status.as_u16());
        let winner_by = match pair {
            (201, 200) => Some("device"),
            (200, 201) => Some("panel"),
            _ => None,
        };
        let consistent = winner_by.is_some_and(|by| {
            events == vec![row("ACTIVATED", by, 1_893_495_900_000)]
                && device.json() == active_until(1_893_499_500_000)
                && panel.json()["ends_at"] == json!(1_893_499_500_000_i64)
        });
        if !consistent || counts(&env.db.path).await != (1, 1) {
            wrong.push((rep, pair, events));
        }
    }

    assert_eq!(wrong, vec![]);
}

/// TC-013
#[tokio::test]
async fn tc_013_a_failing_device_activation_is_503_and_leaves_nothing() {
    let env = env().await;
    env.db.execute(EVENT_FAULT).await;

    let reply = device_activate(&env, DEV_A, Some(FP_A)).await;
    env.db.execute(REMOVE_EVENT_FAULT).await;
    let plain = reply
        .content_type
        .as_deref()
        .is_some_and(|value| value.starts_with("text/plain"));
    let state = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (
            reply.status,
            plain,
            reply.text().ends_with('\n'),
            counts(&env.db.path).await,
            state
        ),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            true,
            true,
            (0, 0),
            json!({ "active": false, "ends_at": null })
        )
    );
}

// ---------------------------------------------------------------------------
// Expiry and deletion
// ---------------------------------------------------------------------------

/// TC-014
#[tokio::test]
async fn tc_014_a_device_activation_expires_and_a_new_one_can_follow() {
    let env = env().await;
    device_activated(&env).await;
    at(&env, T_1H);

    let state = status(&env, DEV_A, Some(FP_A)).await.json();
    let again = device_activate(&env, DEV_A, Some(FP_A)).await;
    let listed = activations_without_ids(&history(&env, DEV_A).await);

    assert_eq!(
        (state, again.status, again.json(), listed),
        (
            json!({ "active": false, "ends_at": null }),
            StatusCode::CREATED,
            active_until(T_2H),
            vec![
                open(
                    1_893_499_500_000,
                    1_893_503_100_000,
                    &[event("ACTIVATED", "device", 1_893_499_500_000)]
                ),
                closed(
                    1_893_495_900_000,
                    1_893_499_500_000,
                    1_893_499_500_000,
                    "EXPIRED",
                    &[
                        event("ACTIVATED", "device", 1_893_495_900_000),
                        event("EXPIRED", "server", 1_893_499_500_000)
                    ]
                )
            ]
        )
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_deleting_the_device_removes_its_device_activations() {
    let env = env().await;
    device_activated(&env).await;
    env.db.set_last_contact(DEV_A, Some(T - 8 * D)).await;

    let deleted = delete(&env.routers.panel, DEV_A).await;

    assert_eq!(
        (deleted.status, counts_of(&env.db.path, DEV_A).await),
        (StatusCode::NO_CONTENT, (0, 0))
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_the_status_after_an_activation_equals_the_201_body() {
    let env = env().await;
    let before = status(&env, DEV_A, Some(FP_A)).await.json();

    let created = device_activated(&env).await;
    let after = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (before, after.status, after.json(), created.json()),
        (
            json!({ "active": false, "ends_at": null }),
            StatusCode::OK,
            json!({ "active": true, "ends_at": 1_893_499_500_000_i64 }),
            json!({ "active": true, "ends_at": 1_893_499_500_000_i64 })
        )
    );
}

// ---------------------------------------------------------------------------
// README
// ---------------------------------------------------------------------------

fn readme() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    std::fs::read_to_string(path).expect("server/README.md is readable")
}

/// The README sections (cut at headings outside code blocks) that mention
/// the device activation route.
fn activate_text(text: &str) -> String {
    let mut parts = vec![String::new()];
    let mut in_code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        if !in_code && line.starts_with('#') {
            parts.push(String::new());
        }
        let last = parts.last_mut().expect("at least one part");
        last.push_str(line);
        last.push('\n');
    }
    parts
        .into_iter()
        .filter(|part| part.contains("POST /anti-theft-status/{device}/activate"))
        .collect()
}

/// TC-016
#[test]
fn tc_016_the_readme_documents_the_device_activation_route() {
    let text = activate_text(&readme());

    let absent: Vec<&str> = [
        "POST /anti-theft-status/{device}/activate",
        "8080",
        "fingerprint",
        "201",
        "200",
        "active",
        "ends_at",
        "ACTIVATED",
        "device",
        "renew",
        "deactivate",
        "#140",
        "401",
        "503",
    ]
    .into_iter()
    .filter(|term| !text.contains(term))
    .collect();

    assert!(
        !text.is_empty() && absent.is_empty(),
        "the README lacks the activation route or {absent:?}"
    );
}

/// TC-001: the activation of `dev-a` leaves `dev-b` inactive.
#[tokio::test]
async fn tc_001_another_device_stays_inactive() {
    let env = env().await;
    device_activated(&env).await;

    let state = status(&env, DEV_B, Some(FP_B)).await.json();

    assert_eq!(state, inactive());
}

//! «Pedir información» from the panel (#263, server part of #204):
//! `POST /anti-theft/{device}/device-info/request` creates a request and its
//! command while the mode is active, returns the pending one otherwise, and
//! answers `409` without a vigente activation; concurrent requests and
//! activations never make a second pending request. Both routers in process
//! with a manual clock. TC-012..TC-019.

mod common;

use axum::http::StatusCode;
use common::anti_theft::{HOUR, T0, activate, activated, at, deactivate, expire, ok};
use common::device_info::*;
use common::lock::{DEV_A, DEV_REV, LockEnv};
use common::{FP_A, FP_F, Reply, reply_owned};
use serde_json::{Value, json};

const MIN: i64 = 60_000;

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `dev-a` active since `T0` with its request answered; the clock at `T0 +
/// 2 min`.
async fn active_answered() -> LockEnv {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    env
}

/// `dev-a` active since `T0` with its request in `error`; the clock at `T0 +
/// 2 min`.
async fn active_failed() -> LockEnv {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    fail_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    env
}

fn status_and_text(reply: &Reply) -> (StatusCode, String) {
    (reply.status, reply.text())
}

// ---------------------------------------------------------------------------
// TC-012 to TC-015
// ---------------------------------------------------------------------------

/// TC-012
#[tokio::test]
async fn tc_012_a_request_after_an_answer_is_created_pending_by_the_panel() {
    let env = active_answered().await;
    let first = current_id(&env, DEV_A).await;

    let reply = ask(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (
            reply.status,
            no_id(&body),
            body["id"].as_i64().unwrap_or_default() > first
        ),
        (
            StatusCode::CREATED,
            json!({"status": "pending", "requested_by": "panel",
                   "requested_at": T0 + 2 * MIN, "ended_at": null}),
            true
        )
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_the_new_request_leaves_one_new_command_with_its_id() {
    let env = active_answered().await;
    deliver_infos(&env, DEV_A, FP_A).await;

    let created = asked(&env, DEV_A).await;
    let listed = deliver_infos(&env, DEV_A, FP_A).await;

    assert_eq!(
        listed
            .iter()
            .map(|command| command["request_id"].clone())
            .collect::<Vec<_>>(),
        vec![created["id"].clone()]
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_the_body_and_headers_of_the_request_are_ignored() {
    let env = active_answered().await;

    let junk = env
        .panel(ask_request(
            DEV_A,
            &[("content-type", "application/json")],
            "{junk",
        ))
        .await;

    assert_eq!(
        (junk.status, no_id(&junk.json())),
        (
            StatusCode::CREATED,
            json!({"status": "pending", "requested_by": "panel",
                   "requested_at": T0 + 2 * MIN, "ended_at": null})
        )
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_repeated_requests_while_pending_return_it_with_200() {
    let env = active_answered().await;
    let created = asked(&env, DEV_A).await;
    at(&env, T0 + 3 * MIN);

    let again = (ask(&env, DEV_A).await, ask(&env, DEV_A).await);

    assert_eq!(
        (
            (again.0.status, again.0.json()),
            (again.1.status, again.1.json()),
            info_count(&env, DEV_A).await
        ),
        (
            (StatusCode::OK, created.clone()),
            (StatusCode::OK, created),
            1
        )
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_a_request_while_the_server_request_is_pending_returns_it() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let pending = current_request(&env, DEV_A).await;
    at(&env, T0 + MIN);

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json(), info_count(&env, DEV_A).await),
        (StatusCode::OK, pending, 1)
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_request_after_an_error_creates_a_new_pending_one() {
    let env = active_failed().await;
    let failed = current_id(&env, DEV_A).await;

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            reply.json()["status"].clone(),
            reply.json()["id"].as_i64().unwrap_or_default() > failed
        ),
        (StatusCode::CREATED, json!("pending"), true)
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_the_fingerprint_header_does_not_change_the_answer() {
    let mut seen = Vec::new();
    for headers in [
        vec![],
        vec![(common::HEADER, FP_A)],
        vec![(common::HEADER, FP_F)],
    ] {
        let env = active_answered().await;
        let reply = env.panel(ask_request(DEV_A, &headers, "")).await;
        seen.push((reply.status, no_id(&reply.json())));
    }

    let expected = (
        StatusCode::CREATED,
        json!({"status": "pending", "requested_by": "panel",
               "requested_at": T0 + 2 * MIN, "ended_at": null}),
    );
    assert_eq!(seen, vec![expected.clone(), expected.clone(), expected]);
}

/// TC-015
#[tokio::test]
async fn tc_015_a_revoked_device_with_the_mode_active_can_be_asked() {
    let env = env().await;
    env.enrol_revoked();
    activated(&env, DEV_REV).await;
    let pending = current_request(&env, DEV_REV).await;

    let reply = ask(&env, DEV_REV).await;

    assert_eq!((reply.status, reply.json()), (StatusCode::OK, pending));
}

// ---------------------------------------------------------------------------
// TC-016, TC-017: no vigente activation
// ---------------------------------------------------------------------------

/// TC-016
#[tokio::test]
async fn tc_016_a_device_never_activated_answers_409() {
    let env = env().await;

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (status_and_text(&reply), info(&env, DEV_A).await),
        (
            (StatusCode::CONFLICT, NOT_ACTIVE.to_string()),
            json!({"request": null, "reply": null})
        )
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_a_deactivated_mode_answers_409_and_changes_nothing() {
    let env = active_answered().await;
    ok(deactivate(&env, DEV_A).await).await;
    let before = (info(&env, DEV_A).await, info_count(&env, DEV_A).await);
    at(&env, T0 + 3 * MIN);

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (
            status_and_text(&reply),
            (info(&env, DEV_A).await, info_count(&env, DEV_A).await)
        ),
        ((StatusCode::CONFLICT, NOT_ACTIVE.to_string()), before)
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_a_mode_ended_by_expiry_answers_409() {
    let env = active_answered().await;
    at(&env, T0 + HOUR + MIN);
    expire(&env).await;

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        status_and_text(&reply),
        (StatusCode::CONFLICT, NOT_ACTIVE.to_string())
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_exactly_at_the_end_of_the_activation_answers_409() {
    let env = active_answered().await;
    at(&env, T0 + HOUR);

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        status_and_text(&reply),
        (StatusCode::CONFLICT, NOT_ACTIVE.to_string())
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_a_pending_request_without_an_active_mode_answers_409_not_200() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    ok(deactivate(&env, DEV_A).await).await;
    let before = (info(&env, DEV_A).await, info_count(&env, DEV_A).await);

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (
            status_and_text(&reply),
            (info(&env, DEV_A).await, info_count(&env, DEV_A).await)
        ),
        ((StatusCode::CONFLICT, NOT_ACTIVE.to_string()), before)
    );
}

// ---------------------------------------------------------------------------
// TC-018, TC-019: concurrency
// ---------------------------------------------------------------------------

/// Sends `count` panel requests at once; returns `(status, id)` of each.
async fn concurrent_asks(env: &LockEnv, count: usize) -> Vec<(StatusCode, Option<i64>)> {
    let tasks: Vec<_> = (0..count)
        .map(|_| {
            let panel = env.routers.panel.clone();
            tokio::spawn(reply_owned(panel, ask_request(DEV_A, &[], "")))
        })
        .collect();
    let mut seen = Vec::new();
    for task in tasks {
        let reply = task.await.unwrap();
        seen.push((reply.status, reply.json()["id"].as_i64()));
    }
    seen
}

/// TC-018
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_018_ten_concurrent_requests_create_exactly_one() {
    let env = active_answered().await;
    let commands = info_count(&env, DEV_A).await;

    let seen = concurrent_asks(&env, 10).await;
    let created = seen
        .iter()
        .filter(|(code, _)| *code == StatusCode::CREATED)
        .count();
    let returned = seen
        .iter()
        .filter(|(code, _)| *code == StatusCode::OK)
        .count();
    let mut ids: Vec<Option<i64>> = seen.iter().map(|(_, id)| *id).collect();
    ids.dedup();

    assert_eq!(
        (
            created,
            returned,
            ids.len(),
            info_count(&env, DEV_A).await - commands
        ),
        (1, 9, 1, 1)
    );
}

/// TC-019
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_019_an_activation_racing_panel_requests_leaves_one_request_and_one_command() {
    for _ in 0..5 {
        let env = env().await;
        let activation = {
            let panel = env.routers.panel.clone();
            tokio::spawn(reply_owned(
                panel,
                common::request(
                    axum::http::Method::POST,
                    "/anti-theft/dev-a/activate",
                    &[],
                    "",
                ),
            ))
        };
        let seen = concurrent_asks(&env, 5).await;
        let activated = activation.await.unwrap().status;

        let current = current_id(&env, DEV_A).await;
        let consistent = seen.iter().all(|(code, id)| match *code {
            StatusCode::OK | StatusCode::CREATED => *id == Some(current),
            StatusCode::CONFLICT => true,
            _ => false,
        });
        let pending = env.db.commands_with(DEV_A, INFO, "pending").await.len();

        assert_eq!(
            (
                activated,
                consistent,
                info_count(&env, DEV_A).await,
                pending
            ),
            (StatusCode::CREATED, true, 1, 1),
            "requests: {seen:?}"
        );
    }
}

/// TC-019: a request before the activation commits finds no mode.
#[tokio::test]
async fn tc_019_a_request_before_the_activation_answers_409_and_the_activation_still_asks() {
    let env = env().await;

    let before = ask(&env, DEV_A).await.status;
    let activation = activate(&env, DEV_A).await.status;
    let request: Value = current_request(&env, DEV_A).await;

    assert_eq!(
        (before, activation, request["requested_by"].clone()),
        (StatusCode::CONFLICT, StatusCode::CREATED, json!("server"))
    );
}

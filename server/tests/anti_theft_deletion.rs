//! Deleting a device removes its anti-theft activations and events; the
//! retention purge keeps them (#145). TC-040, TC-041, TC-045.

mod common;

use std::time::Duration;

use atalaya_server::retention;
use axum::http::StatusCode;
use common::anti_theft::*;
use common::lock::{DEV_A, DEV_B, LockEnv};
use common::{D, FP_A, NAME, delete};
use serde_json::json;

/// `dev-a` with a closed and a vigente activation, `dev-b` with one, and
/// `dev-a` silent for 8 days so that it can be deleted.
async fn with_activations() -> LockEnv {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;
    at(&env, T0 + 1_000);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 2_000);
    activated(&env, DEV_A).await;
    activated(&env, DEV_B).await;
    env.db.set_last_contact(DEV_A, Some(T0 - 8 * D)).await;
    env
}

/// TC-040
#[tokio::test]
async fn tc_040_deleting_a_device_removes_its_activations_and_events() {
    let env = with_activations().await;

    let deleted = delete(&env.routers.panel, DEV_A).await;
    let a = counts_of(&env.db.path, DEV_A).await;
    let all = counts(&env.db.path).await;

    assert_eq!(
        (deleted.status, a, all),
        (StatusCode::NO_CONTENT, (0, 0), (1, 1))
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_deleting_a_device_leaves_another_device_intact() {
    let env = with_activations().await;
    let before = history(&env, DEV_B).await.json();

    delete(&env.routers.panel, DEV_A).await;
    let after = history(&env, DEV_B).await;

    assert_eq!(
        (
            after.status,
            after.json() == before,
            activations(&after).len()
        ),
        (StatusCode::OK, true, 1)
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_a_re_enrolled_device_starts_without_activations() {
    let env = with_activations().await;
    let deleted = delete(&env.routers.panel, DEV_A).await;
    env.db.cli().enrol(DEV_A, NAME, FP_A);

    let listed = history(&env, DEV_A).await.json();
    let state = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (deleted.status, listed, state),
        (
            StatusCode::NO_CONTENT,
            json!({ "activations": [] }),
            inactive()
        )
    );
}

/// TC-041
#[tokio::test]
async fn tc_041_the_retention_purge_keeps_every_activation_and_event() {
    let env = with_activations().await;
    // `F1` was taken at `T0`.
    let sent = common::post(&env.routers.device, DEV_A, Some(FP_A), common::VALID).await;
    let before = history(&env, DEV_A).await;

    let ten_years_later = T0 + 3_650 * D;
    let purged = retention::purge(
        &env.db.pool,
        ten_years_later,
        Duration::from_secs(7 * 86_400),
    )
    .await
    .expect("the purge runs");
    let after = history(&env, DEV_A).await;

    assert_eq!(
        (
            sent.status,
            purged.fixes,
            activations(&before).len(),
            after.json() == before.json(),
            counts(&env.db.path).await
        ),
        (StatusCode::OK, 1, 2, true, (3, 4))
    );
}

/// TC-045
#[tokio::test]
async fn tc_045_after_deletion_and_device_add_the_history_is_empty() {
    let env = with_activations().await;
    at(&env, T0 + 3_000);
    ok(renew(&env, DEV_A).await).await;
    let deleted = delete(&env.routers.panel, DEV_A).await;

    env.db.cli().enrol(DEV_A, NAME, FP_A);
    let reply = history(&env, DEV_A).await;

    assert_eq!(
        (deleted.status, reply.status, reply.json()),
        (
            StatusCode::NO_CONTENT,
            StatusCode::OK,
            json!({ "activations": [] })
        )
    );
}

//! The life of the alert data (#242, server part of #151): deleting a device
//! removes its alert numbers and the results of its alerts, a later
//! `device add` starts empty, and the retention purge keeps both. Both
//! routers in process with a manual clock. TC-032, TC-033.

mod common;

use std::time::Duration;

use atalaya_server::retention;
use axum::http::StatusCode;
use common::alerts::*;
use common::anti_theft::{T0, activated, id_of};
use common::lock::{DEV_A, DEV_B, LockEnv};
use common::{D, FP_A, FP_C, NAME, delete, fix_at, fixes_only, post};
use serde_json::json;

/// `dev-a` with `[A, B]`, activated, one result posted; `dev-b` with `[C]`.
async fn with_alert_data() -> LockEnv {
    let env = LockEnv::new(T0).await;
    save(&env, DEV_A, &[A, B]).await;
    save(&env, DEV_B, &[C]).await;
    let id = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    let reply = send_results(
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
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    env
}

/// Deletes `dev-a` (inactive for more than a week).
async fn delete_dev_a(env: &LockEnv) {
    env.db.set_last_contact(DEV_A, Some(T0 - 8 * D)).await;
    let deleted = delete(&env.routers.panel, DEV_A).await.status;
    assert_eq!(deleted, StatusCode::NO_CONTENT, "dev-a is deleted");
}

/// TC-032
#[tokio::test]
async fn tc_032_deleting_a_device_removes_its_numbers_and_alert_results() {
    let env = with_alert_data().await;

    delete_dev_a(&env).await;
    let all = env.db.all_rows().await;
    let own = env.db.rows_of(DEV_A).await;

    assert_eq!(
        (
            own.get("anti_theft_alert_numbers")
                .cloned()
                .unwrap_or_default(),
            all.get("anti_theft_event_recipients")
                .cloned()
                .unwrap_or_default()
        ),
        (Vec::<String>::new(), Vec::<String>::new())
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_a_device_added_again_starts_without_numbers_or_alerts() {
    let env = with_alert_data().await;
    delete_dev_a(&env).await;

    env.db.cli().enrol(DEV_A, NAME, FP_C);

    assert_eq!(
        (saved(&env, DEV_A).await, alerts(&env, DEV_A).await.json()),
        (
            json!({"numbers": []}),
            json!({"activation_id": null, "events": []})
        )
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_deleting_a_device_keeps_the_numbers_of_another() {
    let env = with_alert_data().await;

    delete_dev_a(&env).await;

    assert_eq!(saved(&env, DEV_B).await, numbers(&[C]));
}

/// TC-033
#[tokio::test]
async fn tc_033_the_retention_purge_keeps_numbers_and_alert_results() {
    let env = with_alert_data().await;
    let old = fixes_only(&[fix_at("fx-old", T0 - 400 * D)]);
    post(&env.routers.device, DEV_A, Some(FP_A), &old).await;
    let before = (saved(&env, DEV_A).await, alerts(&env, DEV_A).await.json());

    let purged = retention::purge(&env.db.pool, T0, Duration::from_secs(30 * 86_400))
        .await
        .expect("the purge runs");

    assert_eq!(
        (
            purged.fixes,
            saved(&env, DEV_A).await,
            alerts(&env, DEV_A).await.json()
        ),
        (1, before.0, before.1)
    );
}

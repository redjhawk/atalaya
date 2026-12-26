//! One rule of vigente for the panel and the device API (#224): the panel
//! (`GET /anti-theft/{device}`) and the device (`GET /anti-theft-status/
//! {device}`) agree before, at and after the end, with or without the expiry
//! job, and renew/deactivate answer `409` exactly where the device sees
//! `false`. TC-001..TC-013.

mod common;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::anti_theft::*;
use common::lock::{DEV_A, DEV_B, LockEnv};
use common::{Db, FP_A, FP_B, HEADER, NAME, RunningServer, exchange_over_tcp, get_over_tcp};
use serde_json::{Value, json};

const END: i64 = T0 + HOUR;

/// `dev-a` activated at `T0` on a fresh `LockEnv`.
async fn active_env() -> LockEnv {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;
    env
}

/// The panel's activation (without `id`) and the device's state of `device`.
async fn both(env: &LockEnv, device: &str, fingerprint: &str) -> (Value, Value) {
    let panel = current(env, device).await.json();
    let device_body = status(env, device, Some(fingerprint)).await.json();
    let activation = match panel.get("activation") {
        Some(Value::Null) | None => panel,
        Some(activation) => json!({ "activation": without_id(activation) }),
    };
    (activation, device_body)
}

fn no_activation() -> Value {
    json!({ "activation": null })
}

fn vigente_t0() -> Value {
    json!({
        "activation": open(
            1_700_000_000_000,
            1_700_003_600_000,
            &[event("ACTIVATED", "panel", 1_700_000_000_000)]
        )
    })
}

fn not_vigente() -> (Value, Value) {
    (no_activation(), inactive())
}

/// TC-001
#[tokio::test]
async fn tc_001_without_activation_panel_is_null_and_device_inactive() {
    let env = LockEnv::new(T0).await;

    assert_eq!(both(&env, DEV_A, FP_A).await, not_vigente());
}

/// TC-002
#[tokio::test]
async fn tc_002_one_ms_before_the_end_both_show_it_vigente_with_the_same_end() {
    let env = active_env().await;
    at(&env, END - 1);

    assert_eq!(
        both(&env, DEV_A, FP_A).await,
        (vigente_t0(), device_state(true, Some(1_700_003_600_000)))
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_at_the_exact_end_without_the_job_neither_shows_it_vigente() {
    let env = active_env().await;
    at(&env, END);

    assert_eq!(both(&env, DEV_A, FP_A).await, not_vigente());
}

/// TC-004
#[tokio::test]
async fn tc_004_after_the_end_before_the_job_neither_shows_it_vigente() {
    let env = active_env().await;
    at(&env, END + 1);

    assert_eq!(both(&env, DEV_A, FP_A).await, not_vigente());
}

/// TC-005
#[tokio::test]
async fn tc_005_after_the_job_expired_it_neither_shows_it_vigente() {
    let env = active_env().await;
    at(&env, END);
    expire(&env).await;
    at(&env, END + 1);

    assert_eq!(both(&env, DEV_A, FP_A).await, not_vigente());
}

/// TC-006
#[tokio::test]
async fn tc_006_renew_one_ms_before_the_end_is_accepted_and_device_sees_active() {
    let env = active_env().await;
    at(&env, END - 1);

    let renewal = renew(&env, DEV_A).await.status;
    let device = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (renewal, device["active"].clone()),
        (StatusCode::OK, json!(true))
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_deactivate_one_ms_before_the_end_is_accepted() {
    let env = active_env().await;
    at(&env, END - 1);
    let before = status(&env, DEV_A, Some(FP_A)).await.json();

    let answer = deactivate(&env, DEV_A).await.status;

    assert_eq!(
        (before["active"].clone(), answer),
        (json!(true), StatusCode::OK)
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_renew_at_the_exact_end_is_409_and_changes_nothing() {
    let env = active_env().await;
    at(&env, END);
    let events_before = stored_events(&env.db.path, DEV_A).await;

    let answer = renew(&env, DEV_A).await.status;
    let events_after = stored_events(&env.db.path, DEV_A).await;
    let ends: Vec<Option<i64>> = stored_activations(&env.db.path, DEV_A)
        .await
        .iter()
        .map(|a| a.ends_at)
        .collect();
    let device = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (answer, events_after == events_before, ends, device),
        (
            StatusCode::CONFLICT,
            true,
            vec![Some(1_700_003_600_000)],
            inactive()
        )
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_deactivate_at_the_exact_end_is_409_and_changes_nothing() {
    let env = active_env().await;
    at(&env, END);
    let events_before = stored_events(&env.db.path, DEV_A).await;

    let answer = deactivate(&env, DEV_A).await.status;
    let events_after = stored_events(&env.db.path, DEV_A).await;
    let device = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (answer, events_after == events_before, device),
        (StatusCode::CONFLICT, true, inactive())
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_renew_and_deactivate_after_the_end_before_the_job_are_409() {
    let env = active_env().await;
    at(&env, END + 1);

    let renewal = renew(&env, DEV_A).await.status;
    let deactivation = deactivate(&env, DEV_A).await.status;
    let device = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (renewal, deactivation, device),
        (StatusCode::CONFLICT, StatusCode::CONFLICT, inactive())
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_after_a_renewal_both_show_the_new_end_at_the_old_end() {
    let env = active_env().await;
    at(&env, T0 + 600_000);
    ok(renew(&env, DEV_A).await).await;
    at(&env, END);

    assert_eq!(
        both(&env, DEV_A, FP_A).await,
        (
            json!({
                "activation": open(
                    1_700_000_000_000,
                    1_700_004_200_000,
                    &[
                        event("ACTIVATED", "panel", 1_700_000_000_000),
                        event("RENEWED", "panel", 1_700_000_600_000)
                    ]
                )
            }),
            device_state(true, Some(1_700_004_200_000))
        )
    );
}

/// TC-010
#[tokio::test]
async fn tc_010_a_deactivated_activation_before_its_end_is_not_vigente_for_either() {
    let env = active_env().await;
    at(&env, T0 + 600_000);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 1_200_000);

    let shown = both(&env, DEV_A, FP_A).await;
    let renewal = renew(&env, DEV_A).await.status;
    let deactivation = deactivate(&env, DEV_A).await.status;

    assert_eq!(
        (shown, renewal, deactivation),
        (not_vigente(), StatusCode::CONFLICT, StatusCode::CONFLICT)
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_the_rule_applies_per_device() {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_B).await;
    at(&env, T0 + 600_000);
    activated(&env, DEV_A).await;
    at(&env, T0 + HOUR + 1_000);
    expire(&env).await;

    let a = both(&env, DEV_A, FP_A).await;
    let b = both(&env, DEV_B, FP_B).await;

    assert_eq!(
        (a, b),
        (
            (
                json!({
                    "activation": open(
                        1_700_000_600_000,
                        1_700_004_200_000,
                        &[event("ACTIVATED", "panel", 1_700_000_600_000)]
                    )
                }),
                device_state(true, Some(1_700_004_200_000))
            ),
            not_vigente()
        )
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_feature_path_panel_and_device_agree_at_every_step() {
    let env = LockEnv::new(T0).await;
    let _ = deactivate(&env, DEV_A).await;
    let step_1 = both(&env, DEV_A, FP_A).await;
    activated(&env, DEV_A).await;
    let step_2 = both(&env, DEV_A, FP_A).await;
    at(&env, T0 + 600_000);
    ok(renew(&env, DEV_A).await).await;
    let step_3 = status(&env, DEV_A, Some(FP_A)).await.json();
    let panel_3 = current(&env, DEV_A).await.json()["activation"]["ends_at"].clone();
    at(&env, T0 + 900_000);
    ok(deactivate(&env, DEV_A).await).await;
    let step_4 = both(&env, DEV_A, FP_A).await;
    let renewal = renew(&env, DEV_A).await.status;

    assert_eq!(
        (step_1, step_2, (panel_3, step_3), step_4, renewal),
        (
            not_vigente(),
            (vigente_t0(), device_state(true, Some(1_700_003_600_000))),
            (
                json!(1_700_004_200_000_i64),
                device_state(true, Some(1_700_004_200_000))
            ),
            not_vigente(),
            StatusCode::CONFLICT
        )
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_after_a_restart_at_the_end_neither_shows_it_vigente() {
    let db = Db::migrated().await;
    db.cli().enrol(DEV_A, NAME, FP_A);
    let (first, _) = RunningServer::start_with(&db.path, &[], Clock::manual(T0)).await;
    let (created, _) =
        exchange_over_tcp(first.panel, "POST", "/anti-theft/dev-a/activate", &[], "").await;
    first.stop().await;
    assert!(created.contains(" 201 "), "activated: {created}");

    let (second, _) = RunningServer::start_with(&db.path, &[], Clock::manual(END)).await;
    let (_, panel) = get_over_tcp(second.panel, "/anti-theft/dev-a", &[]).await;
    let (_, device) =
        get_over_tcp(second.device, "/anti-theft-status/dev-a", &[(HEADER, FP_A)]).await;
    second.stop().await;

    assert_eq!((panel, device), not_vigente());
}

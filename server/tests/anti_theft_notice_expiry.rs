//! What does not create the `ANTI_THEFT_CHANGED` notice (#238, part of
//! #146): rejected panel actions, panel reads, a database fault, the expiry
//! pass, the device's own query and the expiry the server records at start.
//! Routers in process with a manual clock; the restart runs a `Server` in
//! process on the same database. TC-008..TC-010.

mod common;

use atalaya_server::Config;
use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::anti_theft::{
    EVENT_FAULT, HOUR, REMOVE_EVENT_FAULT, activate, activated, at, current, deactivate, expire,
    history, renew, status, stored_events,
};
use common::lock::{DEV_A, DEV_GONE, LockEnv};
use common::notice::*;
use common::{Db, FP_A, NAME, RunningServer, get_over_tcp};
use serde_json::json;

/// `T` of the test cases.
const T: i64 = 1_800_000_000_000;

async fn env() -> LockEnv {
    LockEnv::new(T).await
}

// ---------------------------------------------------------------------------
// TC-008
// ---------------------------------------------------------------------------

/// TC-008
#[tokio::test]
async fn tc_008_rejected_actions_and_panel_reads_create_no_command() {
    let env = env().await;

    let statuses = (
        renew(&env, DEV_A).await.status,
        deactivate(&env, DEV_A).await.status,
        activate(&env, DEV_GONE).await.status,
        current(&env, DEV_A).await.status,
        history(&env, DEV_A).await.status,
    );

    assert_eq!(
        (statuses, env.db.commands(DEV_A).await),
        (
            (
                StatusCode::CONFLICT,
                StatusCode::CONFLICT,
                StatusCode::NOT_FOUND,
                StatusCode::OK,
                StatusCode::OK
            ),
            vec![]
        )
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_a_failed_activation_creates_no_command() {
    let env = env().await;
    env.db.execute(EVENT_FAULT).await;

    let reply = activate(&env, DEV_A).await;
    env.db.execute(REMOVE_EVENT_FAULT).await;

    assert_eq!(
        (reply.status, env.db.commands(DEV_A).await),
        (StatusCode::SERVICE_UNAVAILABLE, vec![])
    );
}

/// TC-008: the reads of a vigente activation add nothing to its notice.
#[tokio::test]
async fn tc_008_panel_reads_of_a_vigente_activation_create_no_command() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let before = notice_count(&env, DEV_A).await;

    current(&env, DEV_A).await;
    history(&env, DEV_A).await;
    confirm_all(&env, DEV_A, FP_A).await;
    current(&env, DEV_A).await;
    history(&env, DEV_A).await;

    assert_eq!((before, notice_count(&env, DEV_A).await), (1, 1));
}

// ---------------------------------------------------------------------------
// TC-009
// ---------------------------------------------------------------------------

/// TC-009
#[tokio::test]
async fn tc_009_the_expiry_pass_creates_no_notice() {
    let env = env().await;
    activated(&env, DEV_A).await;
    confirm_all(&env, DEV_A, FP_A).await;
    at(&env, T + HOUR + 1_000);

    expire(&env).await;
    let expired = stored_events(&env.db.path, DEV_A)
        .await
        .iter()
        .any(|(kind, _, _)| kind == "EXPIRED");

    assert_eq!((expired, notice_count(&env, DEV_A).await), (true, 1));
}

/// TC-009
#[tokio::test]
async fn tc_009_the_device_query_after_the_end_creates_no_notice() {
    let env = env().await;
    activated(&env, DEV_A).await;
    confirm_all(&env, DEV_A, FP_A).await;
    at(&env, T + HOUR + 1_000);
    expire(&env).await;

    let state = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (
            state.status,
            state.json(),
            notice_count(&env, DEV_A).await,
            notices_in(&env, DEV_A, "pending").await.len()
        ),
        (
            StatusCode::OK,
            json!({ "active": false, "ends_at": null }),
            1,
            0
        )
    );
}

// ---------------------------------------------------------------------------
// TC-010
// ---------------------------------------------------------------------------

/// TC-010
#[tokio::test]
async fn tc_010_the_expiry_recorded_at_start_creates_no_notice() {
    let db = Db::migrated().await;
    db.cli().enrol(DEV_A, NAME, FP_A);
    let path = db.path.clone();
    let zone = Config::from_lookup(|_| None).unwrap().timezone;
    let env = LockEnv::on(db, T, zone).await;
    activated(&env, DEV_A).await;
    confirm_all(&env, DEV_A, FP_A).await;
    let before = notice_count(&env, DEV_A).await;

    let (server, _) = RunningServer::start_with(&path, &[], Clock::manual(T + 5 * HOUR)).await;
    let (served, _) = get_over_tcp(server.panel, "/healthz", &[]).await;
    let expired = stored_events(&path, DEV_A)
        .await
        .iter()
        .any(|(kind, _, _)| kind == "EXPIRED");
    let after = notice_count(&env, DEV_A).await;
    server.stop().await;

    assert_eq!(
        (served.contains(" 200 "), expired, before, after),
        (true, true, 1, 1)
    );
}

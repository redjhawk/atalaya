//! Expiry of the anti-theft mode (#145): at the end without renewal, by the
//! periodic task with no request, after a restart across the end, and when
//! the expiry write fails. The routers run in process with a manual clock,
//! a `Server` runs in process for the task and the restart, and the binary
//! runs for the stderr line. TC-009, TC-015..TC-020, TC-044.

mod common;

use std::net::SocketAddr;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::anti_theft::*;
use common::lock::{DEV_A, DEV_B, LockEnv, eventually};
use common::{
    Db, FP_A, HEADER, NAME, RunningServer, ServerProcess, exchange_over_tcp,
    exchange_over_tcp_blocking, free_port, get_over_tcp, now_ms,
};
use serde_json::{Value, json};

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

fn stored_expired_at_t0_plus_h() -> Vec<(String, String, i64)> {
    vec![
        row("ACTIVATED", "panel", 1_700_000_000_000),
        row("EXPIRED", "server", 1_700_003_600_000),
    ]
}

/// `dev-a` activated at `T0` on a fresh `LockEnv`.
async fn active_env() -> LockEnv {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;
    env
}

/// Whether the stored events of `dev-a` become `expected` within the
/// deadline of `eventually`.
async fn stored_events_become(
    path: &std::path::Path,
    expected: Vec<(String, String, i64)>,
) -> bool {
    let path = path.to_path_buf();
    eventually(|| {
        let path = path.clone();
        let expected = expected.clone();
        async move { stored_events(&path, DEV_A).await == expected }
    })
    .await
}

/// A `Server` in process on `path` whose clock is `clock`, once it serves
/// (so its startup work is done).
async fn serving(path: &std::path::Path, clock: Clock) -> RunningServer {
    let (server, _) = RunningServer::start_with(path, &[], clock).await;
    let (status, _) = get_over_tcp(server.panel, "/healthz", &[]).await;
    assert!(status.contains(" 200 "), "the server serves: {status}");
    server
}

async fn panel_get(addr: SocketAddr, path: &str) -> (String, Value) {
    get_over_tcp(addr, path, &[]).await
}

// ---------------------------------------------------------------------------
// TC-009
// ---------------------------------------------------------------------------

/// TC-009
#[tokio::test]
async fn tc_009_a_renewal_one_ms_before_the_end_keeps_it_vigente_past_the_old_end() {
    let env = active_env().await;
    at(&env, T0 + HOUR - 1);
    ok(renew(&env, DEV_A).await).await;
    at(&env, T0 + HOUR + 1);
    expire(&env).await;

    let reply = current(&env, DEV_A).await;

    assert_eq!(
        without_id(&reply.json()["activation"]),
        open(
            1_700_000_000_000,
            1_700_007_199_999,
            &[
                event("ACTIVATED", "panel", 1_700_000_000_000),
                event("RENEWED", "panel", 1_700_003_599_999)
            ]
        )
    );
}

// ---------------------------------------------------------------------------
// TC-015
// ---------------------------------------------------------------------------

/// TC-015
#[tokio::test]
async fn tc_015_one_ms_before_the_end_the_activation_is_still_vigente() {
    let env = active_env().await;
    at(&env, T0 + HOUR - 1);
    expire(&env).await;

    let reply = current(&env, DEV_A).await;

    assert_eq!(
        without_id(&reply.json()["activation"]),
        open(
            1_700_000_000_000,
            1_700_003_600_000,
            &[event("ACTIVATED", "panel", 1_700_000_000_000)]
        )
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_at_the_end_the_activation_is_expired_and_not_vigente() {
    let env = active_env().await;
    at(&env, T0 + HOUR);
    expire(&env).await;

    let shown = current(&env, DEV_A).await.json();
    let listed = activations_without_ids(&history(&env, DEV_A).await);

    assert_eq!(
        (shown, listed),
        (json!({ "activation": null }), vec![expired_at_t0_plus_h()])
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_the_expiry_records_the_end_not_the_clock_reading() {
    let env = active_env().await;
    at(&env, T0 + HOUR + 5_000);
    expire(&env).await;

    let stored = stored_events(&env.db.path, DEV_A).await;

    assert_eq!(stored, stored_expired_at_t0_plus_h());
}

// ---------------------------------------------------------------------------
// TC-016
// ---------------------------------------------------------------------------

/// TC-016
#[tokio::test]
async fn tc_016_the_running_server_expires_on_its_own_within_a_minute() {
    let env = active_env().await;
    let clock = Clock::manual(T0);
    let server = serving(&env.db.path, clock.clone()).await;

    clock.set(T0 + HOUR + 59_000);
    let recorded = stored_events_become(&env.db.path, stored_expired_at_t0_plus_h()).await;
    server.stop().await;

    assert!(
        recorded,
        "the EXPIRED event at the end is stored without a request"
    );
}

// ---------------------------------------------------------------------------
// TC-017
// ---------------------------------------------------------------------------

/// A database where `dev-a` was activated at `T0` through a server that is
/// then stopped.
async fn activated_then_stopped() -> Db {
    let db = Db::migrated().await;
    db.cli().enrol(DEV_A, NAME, FP_A);
    let server = serving(&db.path, Clock::manual(T0)).await;
    let (status, _) =
        exchange_over_tcp(server.panel, "POST", "/anti-theft/dev-a/activate", &[], "").await;
    server.stop().await;
    assert!(status.contains(" 201 "), "activated: {status}");
    db
}

/// TC-017
#[tokio::test]
async fn tc_017_after_a_restart_across_the_end_history_shows_it_expired_at_its_end() {
    let db = activated_then_stopped().await;
    let server = serving(&db.path, Clock::manual(T0 + 5 * HOUR)).await;

    let (status, body) = panel_get(server.panel, "/anti-theft/dev-a/history").await;
    server.stop().await;
    let listed: Vec<Value> = body["activations"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(without_id)
        .collect();

    assert_eq!(
        (status.contains(" 200 "), listed),
        (true, vec![expired_at_t0_plus_h()])
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_the_restart_stores_the_expiry_at_the_end_not_at_boot() {
    let db = activated_then_stopped().await;
    let server = serving(&db.path, Clock::manual(T0 + 5 * HOUR)).await;

    let events = stored_events(&db.path, DEV_A).await;
    let ended: Vec<Option<i64>> = stored_activations(&db.path, DEV_A)
        .await
        .iter()
        .map(|activation| activation.ended_at)
        .collect();
    server.stop().await;

    assert_eq!(
        (events, ended),
        (stored_expired_at_t0_plus_h(), vec![Some(1_700_003_600_000)])
    );
}

// ---------------------------------------------------------------------------
// TC-018
// ---------------------------------------------------------------------------

/// TC-018
#[tokio::test]
async fn tc_018_running_the_expiry_again_adds_no_second_event() {
    let env = active_env().await;
    at(&env, T0 + HOUR);
    expire(&env).await;
    for k in 1..=3 {
        at(&env, T0 + HOUR + 30_000 * k);
        expire(&env).await;
    }

    let stored = stored_events(&env.db.path, DEV_A).await;

    assert_eq!(stored, stored_expired_at_t0_plus_h());
}

// ---------------------------------------------------------------------------
// TC-019
// ---------------------------------------------------------------------------

/// The binary on a database whose `dev-a` activation ended an hour ago by
/// the wall clock, with every event insert failing.
async fn binary_with_failing_expiry() -> (Db, ServerProcess, SocketAddr, SocketAddr) {
    let db = Db::migrated().await;
    db.cli().enrol(DEV_A, NAME, FP_A);
    let now = now_ms();
    seed_activation(&db.path, DEV_A, now - 2 * HOUR, now - HOUR).await;
    db.execute(EVENT_FAULT).await;
    let (device_port, panel_port) = (free_port(), free_port());
    let cli = db
        .cli()
        .env("ATALAYA_DEVICE_PORT", device_port.to_string())
        .env("ATALAYA_PANEL_PORT", panel_port.to_string());
    let server = cli.start_server();
    assert!(server.start_line.is_some(), "the server starts");
    let device: SocketAddr = ([127, 0, 0, 1], device_port).into();
    let panel: SocketAddr = ([127, 0, 0, 1], panel_port).into();
    (db, server, device, panel)
}

/// TC-019
#[tokio::test]
async fn tc_019_a_failed_expiry_is_reported_on_stderr_with_its_cause() {
    let (_db, server, _, _) = binary_with_failing_expiry().await;

    let line = server.stderr_line_with(&["anti-theft expiry failed", "event fault"]);

    assert!(line.is_some(), "stderr reports the failed expiry");
}

/// TC-019
#[tokio::test]
async fn tc_019_while_the_expiry_fails_the_server_answers_and_shows_it_ended() {
    let (_db, server, device, panel) = binary_with_failing_expiry().await;
    server.stderr_line_with(&["anti-theft expiry failed"]);

    let (panel_status, panel_body) =
        exchange_over_tcp_blocking(panel, "GET", "/anti-theft/dev-a", &[], "");
    let (_, device_body) = exchange_over_tcp_blocking(
        device,
        "GET",
        "/anti-theft-status/dev-a",
        &[(HEADER, FP_A)],
        "",
    );
    let as_json = |body: &[u8]| serde_json::from_slice::<Value>(body).unwrap_or(Value::Null);

    assert_eq!(
        (
            panel_status.contains(" 200 "),
            as_json(&panel_body),
            as_json(&device_body)
        ),
        (true, json!({ "activation": null }), inactive())
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_the_next_tick_after_the_fault_records_the_expiry_at_the_end() {
    let env = active_env().await;
    env.db.execute(EVENT_FAULT).await;
    let clock = Clock::manual(T0 + HOUR + 1_000);
    let server = serving(&env.db.path, clock.clone()).await;
    let while_failing = stored_events(&env.db.path, DEV_A).await;

    env.db.execute(REMOVE_EVENT_FAULT).await;
    clock.set(T0 + HOUR + 1_000 + 30_000);
    let recorded = stored_events_become(&env.db.path, stored_expired_at_t0_plus_h()).await;
    server.stop().await;

    assert_eq!(
        (while_failing, recorded),
        (vec![row("ACTIVATED", "panel", 1_700_000_000_000)], true)
    );
}

// ---------------------------------------------------------------------------
// TC-020
// ---------------------------------------------------------------------------

/// TC-020
#[tokio::test]
async fn tc_020_the_expiry_of_one_device_leaves_another_vigente() {
    let env = active_env().await;
    at(&env, T0 + 600_000);
    activated(&env, DEV_B).await;
    at(&env, T0 + HOUR + 1_000);
    expire(&env).await;

    let a = current(&env, DEV_A).await.json();
    let b = without_id(&current(&env, DEV_B).await.json()["activation"]);
    let b_events = stored_events(&env.db.path, DEV_B).await;

    assert_eq!(
        (a, b, b_events),
        (
            json!({ "activation": null }),
            open(
                1_700_000_600_000,
                1_700_004_200_000,
                &[event("ACTIVATED", "panel", 1_700_000_600_000)]
            ),
            vec![row("ACTIVATED", "panel", 1_700_000_600_000)]
        )
    );
}

// ---------------------------------------------------------------------------
// TC-044
// ---------------------------------------------------------------------------

/// TC-044
#[tokio::test]
async fn tc_044_at_the_end_the_device_sees_it_inactive_and_renewal_is_409() {
    let env = active_env().await;
    let before = status(&env, DEV_A, Some(FP_A)).await.json();
    at(&env, T0 + HOUR);

    let after = status(&env, DEV_A, Some(FP_A)).await.json();
    let renewal = renew(&env, DEV_A).await;

    assert_eq!(
        (
            before,
            after,
            renewal.status,
            renewal.text().contains(NO_ACTIVE)
        ),
        (
            device_state(true, Some(1_700_003_600_000)),
            inactive(),
            StatusCode::CONFLICT,
            true
        )
    );
}

/// TC-044
#[tokio::test]
async fn tc_044_after_a_restart_across_the_end_the_device_sees_it_inactive() {
    let db = activated_then_stopped().await;
    let server = serving(&db.path, Clock::manual(T0 + 5 * HOUR)).await;

    let (status, body) =
        get_over_tcp(server.device, "/anti-theft-status/dev-a", &[(HEADER, FP_A)]).await;
    let (_, history) = panel_get(server.panel, "/anti-theft/dev-a/history").await;
    server.stop().await;
    let listed: Vec<Value> = history["activations"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(without_id)
        .collect();

    assert_eq!(
        (status.contains(" 200 "), body, listed),
        (true, inactive(), vec![expired_at_t0_plus_h()])
    );
}

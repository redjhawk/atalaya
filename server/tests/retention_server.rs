//! Retention in a running `Server`, in process, with the purge clock under
//! the test's control: the startup purge and the periodic one. Requests go
//! over TCP to both listeners.

mod common;

use std::time::Duration;

use atalaya_server::retention::Clock;
use common::*;
use serde_json::Value;

/// `T − 48h`.
const T_MINUS_48H: i64 = 1_767_873_600_000;
/// `T + 1h`.
const T_PLUS_1H: i64 = 1_768_050_000_000;
/// `T − 30h`.
const T_MINUS_30H: i64 = 1_767_938_400_000;
/// `T − 1h`.
const T_MINUS_1H: i64 = 1_768_042_800_000;

/// The retention pinned to the old 24-hour default: these cases use ages
/// that only exceed it.
const PINNED_24H: &[(&str, &str)] = &[("ATALAYA_RETENTION_HOURS", "24")];

const NINETY_MINUTES: Duration = Duration::from_secs(5_400);
const ONE_HOUR: Duration = Duration::from_secs(3_600);

/// The range query of `dev-1` over `[T − 48h, T + 1h)` on the panel listener.
async fn range(server: &RunningServer) -> Vec<i64> {
    let (status, body) = get_over_tcp(
        server.panel,
        &range_path("dev-1", T_MINUS_48H, T_PLUS_1H),
        &[],
    )
    .await;
    assert!(
        status.contains(" 200 "),
        "the range query answers: {status} {body}"
    );
    fix_ts(&body)
}

async fn send_fix(server: &RunningServer, id: &str, ts: i64) {
    let (status, body) =
        post_batch_over_tcp(server.device, "dev-1", FP_A, &fixes_only(&[fix_at(id, ts)])).await;
    assert!(
        status.contains(" 200 "),
        "the fix is stored: {status} {}",
        String::from_utf8_lossy(&body)
    );
}

async fn healthy(server: &RunningServer) -> (String, String) {
    let device = status_line_over_tcp(server.device, "GET", "/healthz", &[], "").await;
    let panel = status_line_over_tcp(server.panel, "GET", "/healthz", &[], "").await;
    (device, panel)
}

// ---------------------------------------------------------------------------
// TC-006 and TC-007
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tc_006_the_periodic_purge_runs_without_any_request() {
    let db = Db::migrated().await;
    db.cli().enrol("dev-1", NAME, FP_A);
    let clock = Clock::manual(T);
    let (server, mut purges) = RunningServer::start_with(&db.path, PINNED_24H, clock.clone()).await;
    until_purges(&mut purges, 1).await;
    // T − 23h30m.
    send_fix(&server, "f-1", 1_767_961_800_000).await;
    assert_eq!(
        range(&server).await,
        vec![1_767_961_800_000],
        "f-1 is visible"
    );

    clock.advance(NINETY_MINUTES);
    until_purges(&mut purges, 2).await;

    assert_eq!(range(&server).await, Vec::<i64>::new());
    server.stop().await;
}

#[tokio::test]
async fn tc_007_the_periodic_purge_keeps_repeating() {
    let db = Db::migrated().await;
    db.cli().enrol("dev-1", NAME, FP_A);
    let clock = Clock::manual(T);
    let (server, mut purges) = RunningServer::start_with(&db.path, PINNED_24H, clock.clone()).await;
    until_purges(&mut purges, 1).await;
    clock.advance(NINETY_MINUTES);
    until_purges(&mut purges, 2).await;
    // T + 1h30m − 23h30m.
    send_fix(&server, "f-2", 1_767_967_200_000).await;
    assert_eq!(
        range(&server).await,
        vec![1_767_967_200_000],
        "f-2 is visible"
    );

    clock.advance(NINETY_MINUTES);
    until_purges(&mut purges, 3).await;

    assert_eq!(range(&server).await, Vec::<i64>::new());
    server.stop().await;
}

// ---------------------------------------------------------------------------
// TC-008
// ---------------------------------------------------------------------------

/// A database left by an earlier run: `dev-1` received a fix and a sample
/// at `T − 1h` first, then a fix and a sample at `T − 30h`, and has one
/// pending command. Returns the database, the last contact and the id of
/// the pending command.
async fn left_by_an_earlier_run() -> (Db, Value, i64) {
    let db = Db::migrated().await;
    db.cli().enrol("dev-1", NAME, FP_A);
    let (device, panel) = (db.device_router(), db.panel_router());
    for (fix, sample, ts) in [
        ("f-new", "s-new", T_MINUS_1H),
        ("f-old", "s-old", T_MINUS_30H),
    ] {
        let reply = post(
            &device,
            "dev-1",
            Some(FP_A),
            &batch(&[fix_at(fix, ts)], &[sample_at(sample, ts, 70)]),
        )
        .await;
        assert_eq!(reply.status.as_u16(), 200, "stored: {}", reply.text());
    }
    let last_contact =
        reply(&panel, get("/status/dev-1", &[])).await.json()["last_contact"].clone();
    let pending = command_id(&refresh(&panel, "dev-1").await);
    (db, last_contact, pending)
}

/// The server started again on `db` with the clock at `T`. The test does not
/// wait for any purge: its first request must already see the result.
async fn restarted(db: &Db) -> RunningServer {
    RunningServer::start_with(&db.path, PINNED_24H, Clock::manual(T))
        .await
        .0
}

#[tokio::test]
async fn tc_008_the_first_range_query_after_start_sees_the_startup_purge() {
    let (db, _, _) = left_by_an_earlier_run().await;
    let server = restarted(&db).await;

    assert_eq!(range(&server).await, vec![T_MINUS_1H]);
    server.stop().await;
}

#[tokio::test]
async fn tc_008_the_first_latest_fix_after_start_is_the_one_still_kept() {
    let (db, _, _) = left_by_an_earlier_run().await;
    let server = restarted(&db).await;

    let (_, body) = get_over_tcp(server.panel, "/locations/dev-1/latest", &[]).await;

    assert_eq!(body["fix"]["ts"], Value::from(T_MINUS_1H));
    server.stop().await;
}

#[tokio::test]
async fn tc_008_the_first_status_after_start_keeps_the_last_contact() {
    let (db, last_contact, _) = left_by_an_earlier_run().await;
    let server = restarted(&db).await;

    let (_, body) = get_over_tcp(server.panel, "/status/dev-1", &[]).await;

    assert_eq!(
        (body["last_contact"].clone(), body["sample"]["ts"].clone()),
        (last_contact, Value::from(T_MINUS_1H))
    );
    server.stop().await;
}

#[tokio::test]
async fn tc_008_the_startup_purge_keeps_the_pending_command() {
    let (db, _, pending) = left_by_an_earlier_run().await;
    let server = restarted(&db).await;
    // The startup purge is part of the start; this case proves it kept the
    // command, so it reads the range first.
    assert_eq!(range(&server).await, vec![T_MINUS_1H], "the purge ran");

    let (_, body) = get_over_tcp(server.device, "/commands/dev-1", &[(HEADER, FP_A)]).await;
    let delivered: Vec<i64> = body["commands"]
        .as_array()
        .map(|commands| commands.iter().filter_map(|c| c["id"].as_i64()).collect())
        .unwrap_or_default();

    assert_eq!(delivered, vec![pending]);
    server.stop().await;
}

// ---------------------------------------------------------------------------
// TC-017
// ---------------------------------------------------------------------------

/// A running server on a database holding a `T − 30h` fix for `dev-1`, with
/// every delete of fixes failing. The startup purge has finished (failed).
async fn failing_server() -> (Db, RunningServer, Clock, tokio::sync::watch::Receiver<u64>) {
    let db = Db::migrated().await;
    db.cli().enrol("dev-1", NAME, FP_A);
    let reply = post(
        &db.device_router(),
        "dev-1",
        Some(FP_A),
        &fixes_only(&[fix_at("f-old", T_MINUS_30H)]),
    )
    .await;
    assert_eq!(reply.status.as_u16(), 200, "stored: {}", reply.text());
    db.execute(DELETE_FAULT).await;
    let clock = Clock::manual(T);
    let (server, mut purges) = RunningServer::start_with(&db.path, PINNED_24H, clock.clone()).await;
    until_purges(&mut purges, 1).await;
    (db, server, clock, purges)
}

#[tokio::test]
async fn tc_017_after_a_failed_periodic_purge_both_listeners_stay_healthy() {
    let (_db, server, clock, mut purges) = failing_server().await;

    clock.advance(ONE_HOUR);
    until_purges(&mut purges, 2).await;

    let (device, panel) = healthy(&server).await;
    assert_eq!(
        (device.contains(" 200 "), panel.contains(" 200 ")),
        (true, true),
        "{device} / {panel}"
    );
    server.stop().await;
}

#[tokio::test]
async fn tc_017_a_failed_periodic_purge_keeps_the_data() {
    let (_db, server, clock, mut purges) = failing_server().await;

    clock.advance(ONE_HOUR);
    until_purges(&mut purges, 2).await;

    assert_eq!(range(&server).await, vec![T_MINUS_30H]);
    server.stop().await;
}

#[tokio::test]
async fn tc_017_the_next_purge_after_a_failure_deletes_the_old_fix() {
    let (db, server, clock, mut purges) = failing_server().await;
    clock.advance(ONE_HOUR);
    until_purges(&mut purges, 2).await;
    db.execute(REMOVE_DELETE_FAULT).await;

    clock.advance(ONE_HOUR);
    until_purges(&mut purges, 3).await;

    assert_eq!(range(&server).await, Vec::<i64>::new());
    server.stop().await;
}

//! Retention in the `atalaya-server` binary, with the real clock: the purge at
//! startup, the `ATALAYA_RETENTION_HOURS` variable, the enrolment commands
//! and a failed purge. Times are relative to the wall clock; data written
//! by the binary is read back through the routers in process (which never
//! purge) or over TCP.

mod common;

use std::net::SocketAddr;

use common::*;
use serde_json::Value;

/// A migrated database with `dev-1` enrolled with `FP_A`.
async fn database() -> Db {
    let db = Db::migrated().await;
    db.cli().enrol("dev-1", NAME, FP_A);
    db
}

/// `db.cli()` on two free ports, and their addresses.
fn on_free_ports(db: &Db) -> (Cli, SocketAddr, SocketAddr) {
    let (device_port, panel_port) = (free_port(), free_port());
    let cli = db
        .cli()
        .env("ATALAYA_DEVICE_PORT", device_port.to_string())
        .env("ATALAYA_PANEL_PORT", panel_port.to_string());
    let device: SocketAddr = ([127, 0, 0, 1], device_port).into();
    let panel: SocketAddr = ([127, 0, 0, 1], panel_port).into();
    (cli, device, panel)
}

fn start(cli: &Cli) -> ServerProcess {
    let server = cli.start_server();
    assert!(server.start_line.is_some(), "the server starts");
    server
}

/// The `ts` of the fixes of `dev-1` over the last 48 hours, through the
/// panel listener of the binary.
fn range_over_tcp(panel: SocketAddr, now: i64) -> Vec<i64> {
    let (status, body) = exchange_over_tcp_blocking(
        panel,
        "GET",
        &range_path("dev-1", now - 48 * H, now + H),
        &[],
        "",
    );
    assert!(
        status.contains(" 200 "),
        "the range query answers: {status}"
    );
    fix_ts(&serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn status_over_tcp(panel: SocketAddr) -> Value {
    let (_, body) = exchange_over_tcp_blocking(panel, "GET", "/status/dev-1", &[], "");
    serde_json::from_slice(&body).unwrap_or(Value::Null)
}

fn send_over_tcp(device: SocketAddr, body: &str) -> (String, Value) {
    let (status, body) = exchange_over_tcp_blocking(
        device,
        "POST",
        "/telemetry/dev-1",
        &[(HEADER, FP_A), ("content-type", "application/json")],
        body,
    );
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn healthz_over_tcp(addr: SocketAddr) -> String {
    exchange_over_tcp_blocking(addr, "GET", "/healthz", &[], "").0
}

/// `db` with a fix of `dev-1` taken 30 hours before `now`, stored in
/// process.
async fn with_old_fix(db: &Db, now: i64) {
    let reply = post(
        &db.device_router(),
        "dev-1",
        Some(FP_A),
        &fixes_only(&[fix_at("f-old", now - 30 * H)]),
    )
    .await;
    assert_eq!(reply.status.as_u16(), 200, "stored: {}", reply.text());
}

// ---------------------------------------------------------------------------
// TC-009
// ---------------------------------------------------------------------------

/// Starts the binary with `cli`, sends one fix and one sample for each age
/// in `ages_h` (hours before now), checks the ack, then restarts it.
fn send_then_restart(cli: &Cli, device: SocketAddr, now: i64, ages_h: &[i64]) -> ServerProcess {
    let server = start(cli);
    let fixes: Vec<Value> = ages_h
        .iter()
        .map(|age| fix_at(&format!("f-{age}h"), now - age * H))
        .collect();
    let samples: Vec<Value> = ages_h
        .iter()
        .map(|age| sample_at(&format!("s-{age}h"), now - age * H, 50))
        .collect();
    let (status, ack) = send_over_tcp(device, &batch(&fixes, &samples));
    let expected: Value = serde_json::json!({
        "fixes": ages_h.iter().map(|age| format!("f-{age}h")).collect::<Vec<_>>(),
        "samples": ages_h.iter().map(|age| format!("s-{age}h")).collect::<Vec<_>>(),
    });
    assert_eq!(
        (status.contains(" 200 "), ack),
        (true, expected),
        "{status}"
    );
    assert_eq!(server.terminate(), Some(0), "the server stops");
    start(cli)
}

/// The range body of `dev-1` over `[from, to)`, through the panel listener.
fn range_body_over_tcp(panel: SocketAddr, from: i64, to: i64) -> Value {
    let (status, body) =
        exchange_over_tcp_blocking(panel, "GET", &range_path("dev-1", from, to), &[], "");
    assert!(
        status.contains(" 200 "),
        "the range query answers: {status}"
    );
    serde_json::from_slice(&body).unwrap_or(Value::Null)
}

#[tokio::test]
async fn tc_009_a_restart_with_the_default_retention_keeps_only_the_fix_taken_3_days_ago() {
    let db = database().await;
    let (cli, device, panel) = on_free_ports(&db);
    let now = now_ms();
    let _server = send_then_restart(&cli, device, now, &[169, 72]);

    let body = range_body_over_tcp(panel, now - 240 * H, now + H);

    assert_eq!(fix_ts(&body), vec![now - 72 * H]);
}

#[tokio::test]
async fn tc_009_the_fix_taken_3_days_ago_is_in_the_range_of_its_day_as_sent() {
    let db = database().await;
    let (cli, device, panel) = on_free_ports(&db);
    let now = now_ms();
    let _server = send_then_restart(&cli, device, now, &[169, 72]);
    let ts = now - 72 * H;
    let day_start = ts - ts.rem_euclid(24 * H);

    let body = range_body_over_tcp(panel, day_start, day_start + 24 * H);
    let fixes: Vec<(Value, Value, Value)> = body["fixes"]
        .as_array()
        .map(|fixes| {
            fixes
                .iter()
                .map(|fix| (fix["lat"].clone(), fix["lon"].clone(), fix["ts"].clone()))
                .collect()
        })
        .unwrap_or_default();

    assert_eq!(
        fixes,
        vec![(Value::from(40.0), Value::from(-3.0), Value::from(ts))]
    );
}

#[tokio::test]
async fn tc_009_a_restart_with_the_default_retention_keeps_the_sample_taken_3_days_ago() {
    let db = database().await;
    let (cli, device, panel) = on_free_ports(&db);
    let now = now_ms();
    let _server = send_then_restart(&cli, device, now, &[169, 72]);

    assert_eq!(
        status_over_tcp(panel)["sample"]["ts"],
        Value::from(now - 72 * H)
    );
}

#[tokio::test]
async fn tc_009_a_restart_with_a_retention_of_2_hours_purges_the_fix_taken_3_hours_ago() {
    let db = database().await;
    let (cli, device, panel) = on_free_ports(&db);
    let cli = cli.env("ATALAYA_RETENTION_HOURS", "2");
    let now = now_ms();
    let _server = send_then_restart(&cli, device, now, &[3, 1]);

    assert_eq!(range_over_tcp(panel, now), vec![now - H]);
}

// ---------------------------------------------------------------------------
// TC-014
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tc_014_the_binary_exits_with_an_error_naming_an_invalid_retention() {
    let db = database().await;
    with_old_fix(&db, now_ms()).await;
    let (cli, _, _) = on_free_ports(&db);

    let outcome = cli.env("ATALAYA_RETENTION_HOURS", "0").run(&[]);

    assert!(
        outcome.failed()
            && outcome.stderr.contains("ATALAYA_RETENTION_HOURS")
            && outcome.stderr.contains(r#""0""#),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn tc_014_an_invalid_retention_opens_no_listener() {
    let db = database().await;
    with_old_fix(&db, now_ms()).await;
    let (cli, device, panel) = on_free_ports(&db);

    let outcome = cli.env("ATALAYA_RETENTION_HOURS", "0").run(&[]);

    assert_eq!(
        (
            outcome.timed_out,
            std::net::TcpStream::connect(device).is_err(),
            std::net::TcpStream::connect(panel).is_err(),
        ),
        (false, true, true)
    );
}

#[tokio::test]
async fn tc_014_an_invalid_retention_purges_nothing() {
    let db = database().await;
    let now = now_ms();
    with_old_fix(&db, now).await;
    let (cli, _, _) = on_free_ports(&db);

    cli.env("ATALAYA_RETENTION_HOURS", "0").run(&[]);

    assert_eq!(
        range_ts(&db.panel_router(), "dev-1", now - 48 * H, now + H).await,
        Some(vec![now - 30 * H])
    );
}

#[tokio::test]
async fn tc_014_the_largest_retention_is_accepted_and_the_server_serves() {
    let db = database().await;
    let (cli, device, panel) = on_free_ports(&db);
    let _server = start(&cli.env("ATALAYA_RETENTION_HOURS", "87600"));

    let (device, panel) = (healthz_over_tcp(device), healthz_over_tcp(panel));

    assert_eq!(
        (device.contains(" 200 "), panel.contains(" 200 ")),
        (true, true),
        "{device} / {panel}"
    );
}

// ---------------------------------------------------------------------------
// TC-015
// ---------------------------------------------------------------------------

/// Runs `device add`, `set-fingerprint` and `revoke` for `dev-2` with the
/// retention set to `value`; returns the commands that did not confirm, and
/// the range of `dev-1` afterwards.
async fn enrolment_with_retention(value: &str) -> (Vec<String>, Option<Vec<i64>>, i64) {
    let db = database().await;
    let now = now_ms();
    with_old_fix(&db, now).await;
    let cli = db.cli().env("ATALAYA_RETENTION_HOURS", value);
    let commands: [&[&str]; 3] = [
        &["device", "add", "dev-2", NAME, FP_B],
        &["device", "set-fingerprint", "dev-2", FP_C],
        &["device", "revoke", "dev-2"],
    ];
    let failed = commands
        .iter()
        .filter_map(|args| {
            let outcome = cli.run(args);
            (!outcome.succeeded() || outcome.single_line().is_none())
                .then(|| format!("{args:?}: {outcome:?}"))
        })
        .collect();
    let range = range_ts(&db.panel_router(), "dev-1", now - 48 * H, now + H).await;
    (failed, range, now)
}

#[tokio::test]
async fn tc_015_enrolment_commands_ignore_an_invalid_retention() {
    let (failed, range, now) = enrolment_with_retention("abc").await;

    assert_eq!((failed, range), (vec![], Some(vec![now - 30 * H])));
}

#[tokio::test]
async fn tc_015_enrolment_commands_never_purge() {
    let (failed, range, now) = enrolment_with_retention("1").await;

    assert_eq!((failed, range), (vec![], Some(vec![now - 30 * H])));
}

// ---------------------------------------------------------------------------
// TC-016
// ---------------------------------------------------------------------------

/// The binary started on a database holding a fix taken 30 hours ago, with
/// every delete of fixes failing.
async fn started_with_failing_purge() -> (Db, ServerProcess, SocketAddr, SocketAddr, i64) {
    let db = database().await;
    let now = now_ms();
    with_old_fix(&db, now).await;
    db.execute(DELETE_FAULT).await;
    let (cli, device, panel) = on_free_ports(&db);
    // Pinned to 24 hours, so the fix would be purged if the purge worked.
    let server = start(&cli.env("ATALAYA_RETENTION_HOURS", "24"));
    (db, server, device, panel, now)
}

#[tokio::test]
async fn tc_016_a_failed_startup_purge_is_reported_with_its_reason() {
    let (_db, server, _, _, _) = started_with_failing_purge().await;

    let line = server.stderr_line_with(&["purge failed", "purge fault"]);

    assert!(line.is_some(), "stderr reports the failed purge");
}

#[tokio::test]
async fn tc_016_after_a_failed_startup_purge_both_listeners_serve() {
    let (_db, server, device, panel, _) = started_with_failing_purge().await;
    // The listeners serve once the startup purge has ended.
    server.stderr_line_with(&["purge failed"]);

    let (device, panel) = (healthz_over_tcp(device), healthz_over_tcp(panel));

    assert_eq!(
        (device.contains(" 200 "), panel.contains(" 200 ")),
        (true, true),
        "{device} / {panel}"
    );
}

#[tokio::test]
async fn tc_016_a_failed_startup_purge_keeps_the_data() {
    let (_db, server, _, panel, now) = started_with_failing_purge().await;
    server.stderr_line_with(&["purge failed"]);

    assert_eq!(range_over_tcp(panel, now), vec![now - 30 * H]);
}

//! Stopping the server with a command connection open: it stops quickly,
//! the device sees its connection end, and pending commands are kept.

mod common;

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use common::ws::WsClient;
use common::*;
use tempfile::TempDir;

/// The ids of a `{"commands":[…]}` body.
fn ids_in(body: &[u8]) -> Vec<i64> {
    let value: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    value["commands"]
        .as_array()
        .map(|list| list.iter().filter_map(|c| c["id"].as_i64()).collect())
        .unwrap_or_default()
}

/// TC-027
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_027_shutdown_closes_the_connection_quickly_and_keeps_pending_commands() {
    let db = Db::migrated().await;
    db.cli().enrol(EJEMPLO, NAME, FP_A);
    db.cli().enrol(OTRO, NAME, FP_B);
    let server = RunningServer::start(&db.path).await;
    let (_, body) = exchange_over_tcp(
        server.panel,
        "POST",
        "/locations/device-otro/refresh",
        &[],
        "",
    )
    .await;
    let y = serde_json::from_slice::<serde_json::Value>(&body).unwrap_or_default()["id"]
        .as_i64()
        .unwrap_or_default();
    let mut client = WsClient::connect(server.device, EJEMPLO, Some(FP_A))
        .await
        .unwrap_or_else(|refused| panic!("opens: {refused:?}"));
    client.expect_nothing(SECOND).await;

    let returned = tokio::time::timeout(Duration::from_secs(5), server.stop())
        .await
        .is_ok();
    let closed = client.wait_closed(SECOND).await;
    let again = RunningServer::start(&db.path).await;
    let (_, body) = exchange_over_tcp(
        again.device,
        "GET",
        "/commands/device-otro",
        &[(HEADER, FP_B)],
        "",
    )
    .await;
    again.stop().await;

    assert_eq!((returned, closed, ids_in(&body)), (true, true, vec![y]));
}

/// The binary on free ports with `device-ejemplo` enrolled and connected.
async fn binary_with_connection() -> (TempDir, ServerProcess, WsClient) {
    let dir = TempDir::new().unwrap();
    let (device_port, panel_port) = (free_port(), free_port());
    let cli = Cli::database(&dir.path().join("atalaya.db"))
        .env("ATALAYA_DEVICE_PORT", device_port.to_string())
        .env("ATALAYA_PANEL_PORT", panel_port.to_string());
    cli.enrol(EJEMPLO, NAME, FP_A);
    let server = cli.start_server();
    assert!(server.start_line.is_some(), "the server starts");
    let device: SocketAddr = ([127, 0, 0, 1], device_port).into();
    let mut client = WsClient::connect(device, EJEMPLO, Some(FP_A))
        .await
        .unwrap_or_else(|refused| panic!("opens: {refused:?}"));
    client.expect_nothing(SECOND).await;
    (dir, server, client)
}

/// Stops the process with `stop` off the runtime; returns the exit code,
/// whether it came within 5 s, and whether the client saw its connection end.
async fn stop_binary(
    server: ServerProcess,
    client: &mut WsClient,
    stop: fn(ServerProcess) -> Option<i32>,
) -> (Option<i32>, bool, bool) {
    let (code, elapsed) = tokio::task::spawn_blocking(move || {
        let start = Instant::now();
        let code = stop(server);
        (code, start.elapsed())
    })
    .await
    .unwrap();
    let closed = client.wait_closed(SECOND).await;
    (code, elapsed < Duration::from_secs(5), closed)
}

/// TC-028
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_028_sigterm_stops_the_binary_with_a_connection_open() {
    let (_dir, server, mut client) = binary_with_connection().await;

    let stopped = stop_binary(server, &mut client, ServerProcess::terminate).await;

    assert_eq!(stopped, (Some(0), true, true));
}

/// TC-028
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_028_ctrl_c_stops_the_binary_with_a_connection_open() {
    let (_dir, server, mut client) = binary_with_connection().await;

    let stopped = stop_binary(server, &mut client, ServerProcess::interrupt).await;

    assert_eq!(stopped, (Some(0), true, true));
}

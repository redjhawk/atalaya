//! The operator's interfaces as deployed: the CLI binary and a running server
//! on the same database file, with requests over real TCP.

mod common;

use common::*;
use tempfile::TempDir;

/// TC-024
#[tokio::test]
async fn tc_024_no_arguments_starts_the_server_on_a_missing_database() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("atalaya.db");
    let (device_port, panel_port) = (free_port(), free_port());
    let server = Cli::database(&path)
        .env("ATALAYA_DEVICE_PORT", device_port.to_string())
        .env("ATALAYA_PANEL_PORT", panel_port.to_string())
        .start_server();
    assert!(server.start_line.is_some(), "the server logs its start");

    let health = [
        status_line_over_tcp(
            ([127, 0, 0, 1], device_port).into(),
            "GET",
            "/healthz",
            &[],
            "",
        )
        .await,
        status_line_over_tcp(
            ([127, 0, 0, 1], panel_port).into(),
            "GET",
            "/healthz",
            &[],
            "",
        )
        .await,
    ];

    assert_eq!(health, ["HTTP/1.1 200 OK", "HTTP/1.1 200 OK"]);
    assert!(path.exists());
    assert_eq!(server.terminate(), Some(0));
}

/// TC-038
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_038_a_device_enrolled_while_the_server_runs_is_accepted_at_once() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("atalaya.db");
    let server = RunningServer::start(&path).await;
    assert_eq!(
        post_fix_over_tcp(server.device, "phone-1", FP_A).await,
        "HTTP/1.1 401 Unauthorized",
        "an unknown device is rejected"
    );

    let outcome = Cli::database(&path).run(&["device", "add", "phone-1", NAME, FP_A]);
    let t0 = now_ms();
    let status = post_fix_over_tcp(server.device, "phone-1", FP_A).await;
    let t1 = now_ms();

    assert!(outcome.succeeded(), "{outcome:?}");
    assert!(outcome.confirms("phone-1"), "{outcome:?}");
    assert_eq!(status, "HTTP/1.1 200 OK");
    let stored: Vec<_> = read_fixes(&path, "phone-1")
        .await
        .into_iter()
        .map(|f| (f.lat, f.lon, f.acc, f.ts, f.prov))
        .collect();
    assert_eq!(
        stored,
        vec![(40.0, -3.0, 12.5, 1_700_000_000_000, "fused".to_string())]
    );
    let last_contact = read_device(&path, "phone-1")
        .await
        .and_then(|d| d.last_contact)
        .unwrap_or_default();
    assert!(
        (t0..=t1).contains(&last_contact),
        "last contact {last_contact} not in [{t0}, {t1}]"
    );
    server.stop().await;
}

/// A running server with `phone-1` enrolled with `FP_A` and `VALID` accepted
/// over TCP.
async fn running_with_one_fix(path: &std::path::Path) -> RunningServer {
    let server = RunningServer::start(path).await;
    Cli::database(path).enrol("phone-1", NAME, FP_A);
    assert_eq!(
        post_fix_over_tcp(server.device, "phone-1", FP_A).await,
        "HTTP/1.1 200 OK",
        "the first fix is accepted"
    );
    server
}

/// The client ids of the fixes of `device`, sorted.
async fn fix_ids(path: &std::path::Path, device: &str) -> Vec<String> {
    read_fixes(path, device)
        .await
        .into_iter()
        .map(|f| f.client_id.unwrap_or_default())
        .collect()
}

/// `VALID_2` over TCP; returns the status line.
async fn post_valid_2(server: &RunningServer, fingerprint: &str) -> String {
    post_batch_over_tcp(server.device, "phone-1", fingerprint, VALID_2)
        .await
        .0
}

/// TC-039
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_039_a_replaced_fingerprint_applies_without_restarting() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("atalaya.db");
    let server = running_with_one_fix(&path).await;

    let outcome = Cli::database(&path).run(&["device", "set-fingerprint", "phone-1", FP_B]);
    let statuses = [
        post_valid_2(&server, FP_B).await,
        post_valid_2(&server, FP_A).await,
    ];

    assert!(outcome.succeeded(), "{outcome:?}");
    assert!(outcome.confirms("phone-1"), "{outcome:?}");
    assert_eq!(statuses, ["HTTP/1.1 200 OK", "HTTP/1.1 401 Unauthorized"]);
    assert_eq!(fix_ids(&path, "phone-1").await, ["fix-0001", "fix-0002"]);
    server.stop().await;
}

/// TC-040
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_040_a_revocation_applies_without_restarting_and_keeps_the_fixes() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("atalaya.db");
    let server = running_with_one_fix(&path).await;
    let l1 = read_device(&path, "phone-1").await.unwrap().last_contact;
    let cli = Cli::database(&path);

    let revoke = cli.run(&["device", "revoke", "phone-1"]);
    let revoked = post_valid_2(&server, FP_A).await;

    assert!(revoke.succeeded(), "{revoke:?}");
    assert!(revoke.confirms("phone-1"), "{revoke:?}");
    assert_eq!(revoked, "HTTP/1.1 401 Unauthorized");
    assert_eq!(fix_ids(&path, "phone-1").await, ["fix-0001"]);
    assert_eq!(
        read_device(&path, "phone-1").await.unwrap().last_contact,
        l1
    );

    let reassign = cli.run(&["device", "set-fingerprint", "phone-1", FP_B]);
    let reassigned = post_valid_2(&server, FP_B).await;

    assert!(reassign.succeeded(), "{reassign:?}");
    assert_eq!(reassigned, "HTTP/1.1 200 OK");
    assert_eq!(fix_ids(&path, "phone-1").await, ["fix-0001", "fix-0002"]);
    server.stop().await;
}

/// TC-041
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_041_the_panel_listener_has_no_telemetry_route() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("atalaya.db");
    let server = RunningServer::start(&path).await;
    Cli::database(&path).enrol("phone-1", NAME, FP_A);

    let (status, _) = post_batch_over_tcp(server.panel, "phone-1", FP_A, BATCH_3_2).await;

    assert_eq!(status, "HTTP/1.1 404 Not Found");
    assert!(read_fixes(&path, "phone-1").await.is_empty());
    assert!(read_samples(&path, "phone-1").await.is_empty());
    assert_eq!(
        read_device(&path, "phone-1").await.unwrap().last_contact,
        None
    );
    server.stop().await;
}

/// TC-001 (command queue, #16)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_001_refresh_query_and_ack_over_both_real_listeners() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("atalaya.db");
    let server = RunningServer::start(&path).await;
    Cli::database(&path).enrol("dev-a", NAME, FP_A);
    let refresh = || exchange_over_tcp(server.panel, "POST", "/locations/dev-a/refresh", &[], "");
    let fingerprint = [(HEADER, FP_A)];
    let query = || exchange_over_tcp(server.device, "GET", "/commands/dev-a", &fingerprint, "");

    let (s1, b1) = refresh().await;
    let (s2, b2) = refresh().await;
    let (s3, b3) = query().await;
    let (s4, b4) = query().await;
    let c = as_json(&b1);
    let ack = serde_json::json!({ "id": c["id"], "status": "ok" }).to_string();
    let (s5, b5) = exchange_over_tcp(
        server.device,
        "POST",
        "/commands/dev-a/ack",
        &[(HEADER, FP_A), ("content-type", "application/json")],
        &ack,
    )
    .await;
    let (s6, b6) = refresh().await;

    assert_eq!(s1, "HTTP/1.1 201 Created", "(1)");
    assert_eq!(
        (c["type"].as_str(), c["status"].as_str()),
        (Some("REQUEST_LOCATION"), Some("pending")),
        "(1) {c}"
    );
    assert_eq!(
        (s2.as_str(), as_json(&b2)),
        ("HTTP/1.1 200 OK", c.clone()),
        "(2)"
    );
    let sent = serde_json::json!({ "commands": [{
        "id": c["id"], "type": "REQUEST_LOCATION", "status": "sent", "created_at": c["created_at"]
    }] });
    assert_eq!(
        (s3.as_str(), as_json(&b3)),
        ("HTTP/1.1 200 OK", sent),
        "(3)"
    );
    assert_eq!(
        (s4.as_str(), String::from_utf8_lossy(&b4).into_owned()),
        ("HTTP/1.1 200 OK", r#"{"commands":[]}"#.to_string()),
        "(4)"
    );
    let done = serde_json::json!({
        "id": c["id"], "type": "REQUEST_LOCATION", "status": "ok", "created_at": c["created_at"]
    });
    assert_eq!(
        (s5.as_str(), as_json(&b5)),
        ("HTTP/1.1 200 OK", done),
        "(5)"
    );
    let c6 = as_json(&b6);
    assert_eq!(
        (s6.as_str(), c6["status"].as_str()),
        ("HTTP/1.1 201 Created", Some("pending")),
        "(6)"
    );
    assert!(c6["id"].is_i64() && c6["id"] != c["id"], "(6) {c6}");
    server.stop().await;
}

/// The server binary started on `path` with fresh loopback ports; returns
/// the process and the address of its device listener.
fn start_binary(path: &std::path::Path) -> (ServerProcess, std::net::SocketAddr) {
    let (device_port, panel_port) = (free_port(), free_port());
    let server = Cli::database(path)
        .env("ATALAYA_DEVICE_PORT", device_port.to_string())
        .env("ATALAYA_PANEL_PORT", panel_port.to_string())
        .start_server();
    assert!(server.start_line.is_some(), "the server logs its start");
    (server, ([127, 0, 0, 1], device_port).into())
}

/// The binary on an empty file, with `phone-1` enrolled with `FP_A` by the
/// CLI.
fn binary_with_phone_1(dir: &TempDir) -> (std::path::PathBuf, ServerProcess, std::net::SocketAddr) {
    let path = dir.path().join("atalaya.db");
    Cli::database(&path).enrol("phone-1", NAME, FP_A);
    let (server, device) = start_binary(&path);
    (path, server, device)
}

fn as_json(body: &[u8]) -> serde_json::Value {
    serde_json::from_slice(body)
        .unwrap_or_else(|_| serde_json::Value::String(String::from_utf8_lossy(body).into_owned()))
}

/// TC-066
#[tokio::test]
async fn tc_066_a_batch_its_resend_and_a_partial_batch_over_tcp() {
    let dir = TempDir::new().unwrap();
    let (path, server, device) = binary_with_phone_1(&dir);
    let partial = r#"{"fixes":[
        {"id":"fix-a","lat":-33.5,"lon":151.0,"acc":0,"ts":1700000002000,"prov":"network"},
        {"id":"fix-b","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000003000,"prov":"fused"},
        {"id":"fix-new","lat":1.5,"lon":2.5,"acc":4.0,"ts":1700000006000,"prov":"gps"}
    ]}"#;

    let first = post_batch_over_tcp(device, "phone-1", FP_A, BATCH_3_2).await;
    let resent = post_batch_over_tcp(device, "phone-1", FP_A, BATCH_3_2).await;
    let t0 = now_ms();
    let third = post_batch_over_tcp(device, "phone-1", FP_A, partial).await;
    let t1 = now_ms();

    assert_eq!(
        (first.0.as_str(), as_json(&first.1)),
        ("HTTP/1.1 200 OK", serde_json::from_str(R_3_2).unwrap())
    );
    assert_eq!(
        resent, first,
        "the resend gets the same status line and body"
    );
    assert_eq!(
        (third.0.as_str(), as_json(&third.1)),
        (
            "HTTP/1.1 200 OK",
            serde_json::json!({"fixes":["fix-a","fix-b","fix-new"],"samples":[]})
        )
    );
    assert_eq!(
        fix_ids(&path, "phone-1").await,
        ["fix-a", "fix-b", "fix-c", "fix-new"]
    );
    assert_eq!(read_samples(&path, "phone-1").await.len(), 2);
    let last_contact = read_device(&path, "phone-1")
        .await
        .and_then(|d| d.last_contact)
        .unwrap_or_default();
    assert!(
        (t0..=t1).contains(&last_contact),
        "last contact {last_contact} not in [{t0}, {t1}]"
    );
    assert_eq!(server.terminate(), Some(0));
}

/// TC-067
#[tokio::test]
async fn tc_067_an_invalid_batch_over_tcp_is_rejected_and_stores_nothing() {
    let dir = TempDir::new().unwrap();
    let (path, server, device) = binary_with_phone_1(&dir);
    let body = r#"{"fixes":[
        {"id":"fix-0001","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"},
        {"id":"fix-0002","lat":91,"lon":20.25,"acc":3.0,"ts":1700000001000,"prov":"gps"}
    ]}"#;

    let (status, reply) = post_batch_over_tcp(device, "phone-1", FP_A, body).await;

    assert_eq!(status, "HTTP/1.1 400 Bad Request");
    let message = String::from_utf8_lossy(&reply);
    assert!(message.contains("fixes[1].lat"), "{message}");
    assert!(read_fixes(&path, "phone-1").await.is_empty());
    assert_eq!(server.terminate(), Some(0));
}

/// TC-068
#[tokio::test]
async fn tc_068_known_ids_are_still_recognised_after_the_server_restarts() {
    let dir = TempDir::new().unwrap();
    let (path, server, device) = binary_with_phone_1(&dir);
    let (status, b1) = post_batch_over_tcp(device, "phone-1", FP_A, BATCH_3_2).await;
    assert_eq!(status, "HTTP/1.1 200 OK", "BATCH_3_2 is accepted");
    assert_eq!(server.terminate(), Some(0), "the server stops on SIGTERM");

    let (restarted, device) = start_binary(&path);
    let (status, body) = post_batch_over_tcp(device, "phone-1", FP_A, BATCH_3_2).await;

    assert_eq!(status, "HTTP/1.1 200 OK");
    assert_eq!(body, b1, "the bodies are byte-identical");
    assert_eq!(fix_ids(&path, "phone-1").await, ["fix-a", "fix-b", "fix-c"]);
    assert_eq!(read_samples(&path, "phone-1").await.len(), 2);
    assert_eq!(restarted.terminate(), Some(0));
}

//! Opening the command connection, `GET /ws/{device}` on the device API:
//! identity first, then the upgrade; rejected openings change nothing; the
//! panel has no such route; a database failure answers `503`.

mod common;

use atalaya_server::{KeepAlive, routers};
use common::ws::{WsClient, raw_request, serve, upgrade_headers};
use common::*;

const REVOKED: &str = "device-revocado";
const UNKNOWN_DEVICE: &str = "device-inexistente";

/// `device-ejemplo` (`FP_A`), `device-otro` (`FP_B`) and `device-revocado`,
/// enrolled with `FP_C` and then revoked.
async fn with_revoked() -> Setup {
    let setup = Setup::with_devices().await;
    setup.db.cli().enrol(REVOKED, NAME, FP_C);
    setup.db.cli().revoke(REVOKED);
    setup
}

/// The rejected identities of TC-002: the path device and the header.
fn invalid_identities() -> Vec<(&'static str, Option<String>)> {
    vec![
        (EJEMPLO, None),
        (EJEMPLO, Some(String::new())),
        (EJEMPLO, Some(hex64('d'))),
        (EJEMPLO, Some(FP_B.to_string())),
        (UNKNOWN_DEVICE, Some(FP_A.to_string())),
        (REVOKED, Some(FP_A.to_string())),
        (REVOKED, None),
        (REVOKED, Some(FP_C.to_string())),
        (EJEMPLO, Some(FP_A_UPPER.to_string())),
    ]
}

/// Status code, content type and body.
type Seen = (u16, Option<String>, Vec<u8>);

/// `extra` headers plus the fingerprint, when given.
fn with_fingerprint<'a>(
    extra: &[(&'a str, &'a str)],
    fingerprint: Option<&'a str>,
) -> Vec<(&'a str, &'a str)> {
    let mut headers = extra.to_vec();
    headers.extend(fingerprint.map(|fp| (HEADER, fp)));
    headers
}

/// A valid WebSocket opening of `/ws/{device}` with `fingerprint`.
async fn open_raw(setup: &Setup, device: &str, fingerprint: Option<&str>) -> Seen {
    match WsClient::connect(setup.device_addr, device, fingerprint).await {
        Ok(_) => (101, None, Vec::new()),
        Err(refused) => (refused.code(), refused.content_type, refused.body),
    }
}

/// TC-002
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_002_every_invalid_identity_gets_the_same_response_as_telemetry() {
    let setup = with_revoked().await;

    let mut opened = Vec::new();
    let mut telemetry = Vec::new();
    for (device, fingerprint) in invalid_identities() {
        let fingerprint = fingerprint.as_deref();
        opened.push((
            device,
            fingerprint.map(str::to_string),
            open_raw(&setup, device, fingerprint).await,
        ));
        let reference = reply(
            &setup.routers.device,
            fix_request(device, fingerprint, VALID),
        )
        .await;
        telemetry.push((
            device,
            fingerprint.map(str::to_string),
            (
                reference.status.as_u16(),
                reference.content_type,
                reference.body,
            ),
        ));
    }

    assert_eq!(opened, telemetry);
}

/// TC-002
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_002_every_invalid_identity_is_unauthorized_and_opens_nothing() {
    let setup = with_revoked().await;

    let mut codes = Vec::new();
    for (device, fingerprint) in invalid_identities() {
        let code = open_raw(&setup, device, fingerprint.as_deref()).await.0;
        codes.push((device, fingerprint, code));
    }

    let expected: Vec<_> = invalid_identities()
        .into_iter()
        .map(|(device, fingerprint)| (device, fingerprint, 401))
        .collect();
    assert_eq!(codes, expected);
}

/// TC-003
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_003_identity_is_checked_before_the_upgrade() {
    let setup = with_revoked().await;

    let mut codes = Vec::new();
    for (device, fingerprint) in invalid_identities() {
        for extra in [&[][..], &[("Upgrade", "websocket")][..]] {
            let headers = with_fingerprint(extra, fingerprint.as_deref());
            let path = format!("/ws/{device}");
            let reply = raw_request(setup.device_addr, "GET", &path, &headers).await;
            codes.push((device, fingerprint.clone(), extra.len(), reply.code()));
        }
    }

    let expected: Vec<_> = invalid_identities()
        .into_iter()
        .flat_map(|(device, fingerprint)| {
            [
                (device, fingerprint.clone(), 0, 401),
                (device, fingerprint, 1, 401),
            ]
        })
        .collect();
    assert_eq!(codes, expected);
}

/// The three invalid upgrades of TC-004, each with `FP_A`.
fn invalid_upgrades() -> Vec<Vec<(&'static str, &'static str)>> {
    vec![
        vec![(HEADER, FP_A)],
        vec![
            (HEADER, FP_A),
            ("Upgrade", "websocket"),
            ("Connection", "Upgrade"),
        ],
        vec![
            (HEADER, FP_A),
            ("Connection", "Upgrade"),
            ("Upgrade", "websocket"),
            ("Sec-WebSocket-Version", "8"),
            ("Sec-WebSocket-Key", common::ws::KEY),
        ],
    ]
}

/// TC-004
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_004_a_valid_identity_without_a_websocket_upgrade_gets_400() {
    let setup = Setup::with_devices().await;

    let mut codes = Vec::new();
    for headers in invalid_upgrades() {
        let reply = raw_request(setup.device_addr, "GET", "/ws/device-ejemplo", &headers).await;
        codes.push(reply.code());
    }

    assert_eq!(codes, [400, 400, 400]);
}

/// TC-004
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_004_an_invalid_upgrade_leaves_the_pending_command_pending() {
    let setup = Setup::with_devices().await;
    let x = command_id(&setup.refresh(EJEMPLO).await);

    for headers in invalid_upgrades() {
        raw_request(setup.device_addr, "GET", "/ws/device-ejemplo", &headers).await;
    }

    assert_eq!(ids(&setup.query(EJEMPLO, FP_A).await), [x]);
}

/// TC-005
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_005_rejected_openings_change_no_command() {
    let setup = with_revoked().await;
    let x = command_id(&setup.refresh(EJEMPLO).await);
    let y = command_id(&setup.refresh(OTRO).await);

    for _ in 0..2 {
        for (device, fingerprint) in invalid_identities() {
            open_raw(&setup, device, fingerprint.as_deref()).await;
        }
    }

    let statuses = |reply: &Reply| -> Vec<String> {
        reply.json()["commands"]
            .as_array()
            .map(|list| {
                list.iter()
                    .map(|command| command["status"].as_str().unwrap_or_default().to_string())
                    .collect()
            })
            .unwrap_or_default()
    };
    let ejemplo = setup.query(EJEMPLO, FP_A).await;
    let otro = setup.query(OTRO, FP_B).await;
    assert_eq!(
        (
            ids(&ejemplo),
            statuses(&ejemplo),
            ids(&otro),
            statuses(&otro)
        ),
        (
            vec![x],
            vec!["sent".to_string()],
            vec![y],
            vec!["sent".to_string()]
        )
    );
}

/// TC-001
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_001_the_registered_fingerprint_opens_the_connection() {
    let setup = Setup::with_devices().await;

    let opened = WsClient::connect(setup.device_addr, EJEMPLO, Some(FP_A)).await;

    assert!(opened.is_ok(), "{opened:?}", opened = opened.as_ref().err());
}

/// TC-001
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_001_an_opened_connection_with_no_commands_receives_nothing_and_stays_open() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;

    let received = client.received_within(SECOND).await;
    let open = setup.still_open(&mut client, EJEMPLO).await;

    assert_eq!((received, open), (vec![], true));
}

/// TC-026
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_026_a_rejected_opening_does_not_replace_the_open_connection() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;

    let foreign = open_raw(&setup, EJEMPLO, Some(FP_B)).await.0;
    let not_upgrade = raw_request(
        setup.device_addr,
        "GET",
        "/ws/device-ejemplo",
        &[(HEADER, FP_A)],
    )
    .await
    .code();
    let open = setup.still_open(&mut client, EJEMPLO).await;

    assert_eq!((foreign, not_upgrade, open), (401, 400, true));
}

/// TC-029
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_029_the_panel_has_no_command_connection() {
    let setup = Setup::with_devices().await;
    let x = command_id(&setup.refresh(EJEMPLO).await);
    let panel = serve(setup.routers.panel.clone()).await;

    let upgrade = upgrade_headers();
    let mut both = upgrade.clone();
    both.push((HEADER, FP_A));
    let mut codes = Vec::new();
    for headers in [vec![], vec![(HEADER, FP_A)], upgrade, both] {
        codes.push(
            raw_request(panel, "GET", "/ws/device-ejemplo", &headers)
                .await
                .code(),
        );
    }
    let pending = ids(&setup.query(EJEMPLO, FP_A).await);

    assert_eq!((codes, pending), (vec![404, 404, 404, 404], vec![x]));
}

/// TC-030
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_030_a_database_failure_when_opening_gives_503() {
    let db = Db::migrated().await;
    db.cli().enrol(EJEMPLO, NAME, FP_A);
    db.pool.close().await;
    let routers = routers(db.pool.clone(), default_header(), KeepAlive::default());
    let device_addr = serve(routers.device.clone()).await;

    let opened = WsClient::connect(device_addr, EJEMPLO, Some(FP_A)).await;

    assert_eq!(opened.err().map(|refused| refused.code()), Some(503));
}

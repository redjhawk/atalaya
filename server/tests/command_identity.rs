//! Device identity on the command routes (#16): `GET /commands/{device}` and
//! `POST /commands/{device}/ack` reject every request without the
//! fingerprint enrolled for `{device}` with the very response that
//! `POST /telemetry/{device}` gives, before reading anything else.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;

/// `dev-a` (`FP_A`), `dev-b` (`FP_B`) and `dev-r` (`FP_C`, revoked)
/// enrolled; returns the database, both routers and the reference response
/// `R`: `POST /telemetry/dev-a` without the fingerprint header.
async fn enrolled() -> (Db, Router, Router, Reply) {
    let db = Db::migrated().await;
    let cli = db.cli();
    cli.enrol("dev-a", NAME, FP_A);
    cli.enrol("dev-b", NAME, FP_B);
    cli.enrol("dev-r", NAME, FP_C);
    cli.revoke("dev-r");
    let (device, panel) = (db.device_router(), db.panel_router());
    let reference = reply(&device, fix_request("dev-a", None, VALID)).await;
    assert_eq!(
        reference.status,
        StatusCode::UNAUTHORIZED,
        "the reference is a 401"
    );
    (db, device, panel, reference)
}

/// The cases (a)–(h) of TC-024: a label, the route device and the header
/// value, if any.
fn identity_failures() -> Vec<(&'static str, &'static str, Option<String>)> {
    vec![
        ("(a) no header", "dev-a", None),
        (
            "(b) unknown fingerprint",
            "dev-a",
            Some(FP_UNKNOWN.to_string()),
        ),
        (
            "(c) another device's fingerprint",
            "dev-a",
            Some(FP_B.to_string()),
        ),
        (
            "(d) device not enrolled",
            "dev-ghost",
            Some(FP_A.to_string()),
        ),
        ("(e) revoked device", "dev-r", Some(FP_C.to_string())),
        (
            "(f) other letter case",
            "dev-a",
            Some(FP_A_UPPER.to_string()),
        ),
        ("(g) trailing space", "dev-a", Some(format!("{FP_A} "))),
        ("(h) empty value", "dev-a", Some(String::new())),
    ]
}

/// TC-024
#[tokio::test]
async fn tc_024_query_without_a_valid_identity_is_the_identical_401() {
    let (_db, device, _panel, reference) = enrolled().await;

    let mut different = Vec::new();
    for (label, id, fingerprint) in identity_failures() {
        let answer = reply(&device, commands_request(id, fingerprint.as_deref())).await;
        if answer != reference {
            different.push((label, answer));
        }
    }

    assert!(different.is_empty(), "{different:#?}");
}

/// TC-025
#[tokio::test]
async fn tc_025_ack_without_a_valid_identity_is_the_identical_401() {
    let (_db, device, panel, reference) = enrolled().await;
    let created = refresh(&panel, "dev-a").await;
    let c = command_id(&created);
    assert_eq!(ids(&query(&device, "dev-a", FP_A).await), [c], "C is sent");
    let body = ack_body(c, "ok");

    let mut different = Vec::new();
    for (label, id, fingerprint) in identity_failures() {
        let answer = reply(&device, ack_request(id, fingerprint.as_deref(), &body)).await;
        if answer != reference {
            different.push((label, answer));
        }
    }

    assert!(different.is_empty(), "{different:#?}");
}

/// TC-026
#[tokio::test]
async fn tc_026_identity_is_checked_before_the_body_and_the_command_id() {
    let (_db, device, panel, reference) = enrolled().await;
    let created = refresh(&panel, "dev-a").await;
    assert_eq!(created.status, StatusCode::CREATED, "C is pending");
    let c = command_id(&created);

    let answers = [
        (
            "(a) no header, body not JSON",
            reply(&device, ack_request("dev-a", None, "not json")).await,
        ),
        (
            "(b) another device's fingerprint, unknown id",
            reply(
                &device,
                ack_request("dev-a", Some(FP_B), &ack_body(999_999, "ok")),
            )
            .await,
        ),
        (
            "(c) unknown fingerprint, pending command",
            reply(
                &device,
                ack_request("dev-a", Some(FP_UNKNOWN), &ack_body(c, "ok")),
            )
            .await,
        ),
        (
            "(d) query of a device not enrolled",
            reply(&device, commands_request("dev-ghost", Some(FP_UNKNOWN))).await,
        ),
    ];

    let different: Vec<_> = answers
        .iter()
        .filter(|(_, answer)| *answer != reference)
        .collect();
    assert!(different.is_empty(), "{different:#?}");
}

/// TC-027
#[tokio::test]
async fn tc_027_a_401_request_changes_no_command() {
    let (_db, device, panel, _reference) = enrolled().await;
    let c1 = command_id(&refresh(&panel, "dev-a").await);
    assert_eq!(
        ids(&query(&device, "dev-a", FP_A).await),
        [c1],
        "C1 is sent"
    );
    let created = refresh(&panel, "dev-a").await;
    assert_eq!(created.status, StatusCode::CREATED, "C2 is pending");
    let c2 = command_id(&created);

    let rejected = [
        reply(&device, commands_request("dev-a", Some(FP_B)))
            .await
            .status,
        ack(&device, "dev-a", FP_B, c1, "error").await.status,
    ];
    let queried = query(&device, "dev-a", FP_A).await;
    let acked = ack(&device, "dev-a", FP_A, c1, "ok").await;

    assert_eq!(rejected, [StatusCode::UNAUTHORIZED; 2]);
    assert_eq!(ids(&queried), [c2], "C2 was still pending");
    assert_eq!(
        (acked.status, acked.json()["status"].clone()),
        (StatusCode::OK, serde_json::Value::from("ok")),
        "C1 was still sent"
    );
}

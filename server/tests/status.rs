//! `GET /status/{device}` on the panel: the last contact of one device and
//! its latest sample. Telemetry reaches the server only through
//! `POST /telemetry/{device}` on the device API; devices are enrolled and
//! revoked through the CLI.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const DEV_1: &str = "dev-ejemplo-1";
const DEV_2: &str = "dev-ejemplo-2";
const NOBODY: &str = "dev-no-existe";
/// 64 × `a`, enrolled for `dev-ejemplo-1`.
const FP_1: &str = FP_A;
/// 64 × `b`, enrolled for `dev-ejemplo-2`.
const FP_2: &str = FP_B;

/// Sample `S_OLD` of the test cases.
fn s_old() -> Value {
    json!({
        "id": "sample-0001", "ts": 1700000000000_i64,
        "battery": {"level": 90, "charging": true},
        "network": {"type": "wifi", "signal": -50},
    })
}

/// Sample `S_NEW` of the test cases.
fn s_new() -> Value {
    json!({
        "id": "sample-0002", "ts": 1700000060000_i64,
        "battery": {"level": 72, "charging": false},
        "network": {"type": "mobile", "signal": -90},
    })
}

/// Fix `F1` of the test cases.
fn f1() -> Value {
    json!({"id": "fix-0001", "lat": 0.001, "lon": 0.001, "acc": 15, "ts": 1700000030000_i64, "prov": "gps"})
}

/// The `sample` of the status body that `S_NEW` gives.
fn s_new_out() -> Value {
    json!({
        "ts": 1700000060000_i64,
        "battery": {"level": 72, "charging": false},
        "network": {"type": "mobile", "signal": -90},
    })
}

/// The `sample` of the status body that `S_OLD` gives.
fn s_old_out() -> Value {
    json!({
        "ts": 1700000000000_i64,
        "battery": {"level": 90, "charging": true},
        "network": {"type": "wifi", "signal": -50},
    })
}

/// The status body of a device that never reported.
fn never() -> Value {
    json!({"last_contact": null, "sample": null})
}

/// The wall clock right before a request was sent and right after its
/// response came back.
#[derive(Debug, Clone, Copy)]
struct Bracket {
    before: i64,
    after: i64,
}

impl Bracket {
    /// `last_contact` is the reception of this request.
    fn holds(&self, last_contact: Option<i64>) -> bool {
        last_contact.is_some_and(|t| self.before <= t && t <= self.after)
    }
}

/// Both routers on one migrated database.
struct Given {
    db: Db,
    device: Router,
    panel: Router,
}

impl Given {
    async fn new() -> Self {
        let db = Db::migrated().await;
        let device = db.device_router();
        let panel = db.panel_router();
        Self { db, device, panel }
    }

    fn enrol(&self, id: &str, fingerprint: &str) {
        self.db.cli().enrol(id, NAME, fingerprint);
    }

    fn revoke(&self, id: &str) {
        self.db.cli().revoke(id);
    }

    /// Sends `body` for `device` with `fingerprint`, bracketed; the request
    /// must be accepted.
    async fn accept(&self, device: &str, fingerprint: &str, body: &str) -> Bracket {
        let before = now_ms();
        let reply = post(&self.device, device, Some(fingerprint), body).await;
        let after = now_ms();
        assert_eq!(
            reply.status,
            StatusCode::OK,
            "the batch must be accepted: {}",
            reply.text()
        );
        Bracket { before, after }
    }

    /// `GET /status/{device}` on the panel, with no header.
    async fn status(&self, device: &str) -> Reply {
        reply(&self.panel, get(&format!("/status/{device}"), &[])).await
    }

    /// `GET /status/{device}` on the panel with the given headers.
    async fn status_with(&self, device: &str, headers: &[(&str, &str)]) -> Reply {
        reply(&self.panel, get(&format!("/status/{device}"), headers)).await
    }
}

/// The sorted key set of a JSON object; empty when it is not an object.
fn keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort_unstable();
    keys
}

fn last_contact(reply: &Reply) -> Option<i64> {
    reply.json()["last_contact"].as_i64()
}

fn sample_of(reply: &Reply) -> Value {
    reply.json()["sample"].clone()
}

/// The status body has `last_contact` the reception of `bracket` and
/// `sample` equal to `expected`.
fn shows(reply: &Reply, bracket: Bracket, expected: &Value) -> bool {
    reply.status == StatusCode::OK
        && bracket.holds(last_contact(reply))
        && &sample_of(reply) == expected
}

// ---------------------------------------------------------------------------
// TC-002
// ---------------------------------------------------------------------------

/// `dev-ejemplo-1` after `{fixes: [F1], samples: [S_NEW, S_OLD]}`.
async fn given_tc_002() -> (Given, Bracket) {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let bracket = given
        .accept(DEV_1, FP_1, &batch(&[f1()], &[s_new(), s_old()]))
        .await;
    (given, bracket)
}

/// TC-002
#[tokio::test]
async fn tc_002_the_status_is_200_json() {
    let (given, _) = given_tc_002().await;

    let reply = given.status(DEV_1).await;

    assert_eq!(
        (reply.status, reply.content_type.as_deref()),
        (StatusCode::OK, Some("application/json")),
        "{}",
        reply.text()
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_the_status_body_has_exactly_last_contact_and_sample() {
    let (given, _) = given_tc_002().await;

    let reply = given.status(DEV_1).await;

    assert_eq!(
        keys(&reply.json()),
        ["last_contact", "sample"],
        "{}",
        reply.text()
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_last_contact_is_the_reception_of_the_batch() {
    let (given, bracket) = given_tc_002().await;

    let reply = given.status(DEV_1).await;

    assert!(
        bracket.holds(last_contact(&reply)),
        "{bracket:?}: {}",
        reply.text()
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_the_sample_is_the_one_with_the_highest_ts_whatever_the_list_order() {
    let (given, _) = given_tc_002().await;

    let reply = given.status(DEV_1).await;

    assert_eq!(sample_of(&reply), s_new_out(), "{}", reply.text());
}

/// TC-002
#[tokio::test]
async fn tc_002_the_sample_has_exactly_ts_battery_and_network_and_no_id() {
    let (given, _) = given_tc_002().await;

    let reply = given.status(DEV_1).await;

    let sample = sample_of(&reply);
    assert_eq!(
        (
            keys(&sample),
            keys(&sample["battery"]),
            keys(&sample["network"])
        ),
        (
            vec!["battery".to_string(), "network".into(), "ts".into()],
            vec!["charging".to_string(), "level".into()],
            vec!["signal".to_string(), "type".into()],
        ),
        "{}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-003
// ---------------------------------------------------------------------------

/// TC-003
#[tokio::test]
async fn tc_003_an_older_sample_received_later_keeps_the_sample_and_advances_the_last_contact() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let r1 = given.accept(DEV_1, FP_1, &samples_only(&[s_new()])).await;
    until_past(r1.after, 1).await;

    let r2 = given.accept(DEV_1, FP_1, &samples_only(&[s_old()])).await;
    let reply = given.status(DEV_1).await;

    assert!(
        shows(&reply, r2, &s_new_out()) && last_contact(&reply) > Some(r1.after),
        "R1 {r1:?}, R2 {r2:?}: {}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-004
// ---------------------------------------------------------------------------

/// TC-004
#[tokio::test]
async fn tc_004_on_equal_ts_the_last_stored_sample_wins_and_a_resent_id_is_not_new() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let a = json!({
        "id": "sample-a", "ts": 1700000100000_i64,
        "battery": {"level": 40, "charging": false}, "network": {"type": "wifi", "signal": -60},
    });
    let b = json!({
        "id": "sample-b", "ts": 1700000100000_i64,
        "battery": {"level": 41, "charging": true}, "network": {"type": "mobile", "signal": -70},
    });
    let a_again = json!({
        "id": "sample-a", "ts": 1700000100000_i64,
        "battery": {"level": 99, "charging": false}, "network": {"type": "wifi", "signal": -40},
    });
    for sample in [a, b, a_again] {
        given.accept(DEV_1, FP_1, &samples_only(&[sample])).await;
    }

    let reply = given.status(DEV_1).await;

    assert_eq!(
        sample_of(&reply),
        json!({
            "ts": 1700000100000_i64,
            "battery": {"level": 41, "charging": true},
            "network": {"type": "mobile", "signal": -70},
        }),
        "{}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-005
// ---------------------------------------------------------------------------

/// The status of `dev-ejemplo-1` after one sample with `battery` and
/// `network`, on a fresh database.
async fn status_after_one_sample(battery: Value, network: Value) -> Reply {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let sample = json!({
        "id": "sample-0001", "ts": 1700000000000_i64, "battery": battery, "network": network,
    });
    given.accept(DEV_1, FP_1, &samples_only(&[sample])).await;
    given.status(DEV_1).await
}

/// `battery` and `network` of the status sample.
fn battery_and_network(reply: &Reply) -> (Value, Value) {
    let sample = sample_of(reply);
    (sample["battery"].clone(), sample["network"].clone())
}

/// TC-005, row a
#[tokio::test]
async fn tc_005_a_mobile_sample_without_signal_has_no_signal_key() {
    let reply = status_after_one_sample(
        json!({"level": 0, "charging": false}),
        json!({"type": "mobile"}),
    )
    .await;

    let (battery, network) = battery_and_network(&reply);
    assert_eq!(
        (battery, keys(&network), network["type"].clone()),
        (
            json!({"level": 0, "charging": false}),
            vec!["type".to_string()],
            json!("mobile")
        ),
        "{}",
        reply.text()
    );
}

/// TC-005, row b
#[tokio::test]
async fn tc_005_a_none_network_has_no_signal_key() {
    let reply = status_after_one_sample(
        json!({"level": 100, "charging": true}),
        json!({"type": "none"}),
    )
    .await;

    let (battery, network) = battery_and_network(&reply);
    assert_eq!(
        (battery, keys(&network), network["type"].clone()),
        (
            json!({"level": 100, "charging": true}),
            vec!["type".to_string()],
            json!("none")
        ),
        "{}",
        reply.text()
    );
}

/// TC-005, row c
#[tokio::test]
async fn tc_005_a_signal_of_zero_is_kept() {
    let reply = status_after_one_sample(
        json!({"level": 55, "charging": false}),
        json!({"type": "wifi", "signal": 0}),
    )
    .await;

    assert_eq!(
        battery_and_network(&reply),
        (
            json!({"level": 55, "charging": false}),
            json!({"type": "wifi", "signal": 0})
        ),
        "{}",
        reply.text()
    );
}

/// TC-005, row d
#[tokio::test]
async fn tc_005_a_signal_of_minus_150_is_kept() {
    let reply = status_after_one_sample(
        json!({"level": 55, "charging": false}),
        json!({"type": "wifi", "signal": -150}),
    )
    .await;

    assert_eq!(
        battery_and_network(&reply),
        (
            json!({"level": 55, "charging": false}),
            json!({"type": "wifi", "signal": -150})
        ),
        "{}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-006
// ---------------------------------------------------------------------------

/// TC-006
#[tokio::test]
async fn tc_006_a_never_reported_device_has_null_last_contact_and_null_sample() {
    let given = Given::new().await;
    given.enrol(DEV_2, FP_2);

    let reply = given.status(DEV_2).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, never()),
        "{}",
        reply.text()
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_a_never_reported_device_beside_a_reporting_one_has_no_status() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.enrol(DEV_2, FP_2);
    given.accept(DEV_1, FP_1, &fixes_only(&[f1()])).await;

    let reply = given.status(DEV_2).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, never()),
        "{}",
        reply.text()
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_a_device_with_only_fixes_has_a_last_contact_and_a_null_sample() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.enrol(DEV_2, FP_2);
    let bracket = given.accept(DEV_1, FP_1, &fixes_only(&[f1()])).await;

    let reply = given.status(DEV_1).await;

    assert!(
        shows(&reply, bracket, &Value::Null) && keys(&reply.json()) == ["last_contact", "sample"],
        "{bracket:?}: {}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-007
// ---------------------------------------------------------------------------

/// TC-007
#[tokio::test]
async fn tc_007_a_revoked_device_returns_its_status() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let bracket = given.accept(DEV_1, FP_1, &samples_only(&[s_new()])).await;
    given.revoke(DEV_1);

    let reply = given.status(DEV_1).await;

    assert!(
        shows(&reply, bracket, &s_new_out()),
        "{bracket:?}: {}",
        reply.text()
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_a_revoked_never_reported_device_returns_a_null_status() {
    let given = Given::new().await;
    given.enrol(DEV_2, FP_2);
    given.revoke(DEV_2);

    let reply = given.status(DEV_2).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, never()),
        "{}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-008
// ---------------------------------------------------------------------------

/// Two devices: `dev-ejemplo-1` with `S_OLD` (R1), then `dev-ejemplo-2`
/// with a later contact and a sample of higher `ts` and the same id (R2).
async fn given_tc_008() -> (Given, Bracket, Bracket) {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.enrol(DEV_2, FP_2);
    let r1 = given.accept(DEV_1, FP_1, &samples_only(&[s_old()])).await;
    until_past(r1.after, 1).await;
    let other = json!({
        "id": "sample-0001", "ts": 1700000999000_i64,
        "battery": {"level": 11, "charging": false}, "network": {"type": "none"},
    });
    let r2 = given.accept(DEV_2, FP_2, &samples_only(&[other])).await;
    (given, r1, r2)
}

/// TC-008
#[tokio::test]
async fn tc_008_the_status_has_only_the_route_devices_contact_and_sample() {
    let (given, r1, _) = given_tc_008().await;

    let reply = given.status(DEV_1).await;

    assert!(
        shows(&reply, r1, &s_old_out()),
        "R1 {r1:?}: {}",
        reply.text()
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_the_other_device_has_its_own_contact_and_sample() {
    let (given, _, r2) = given_tc_008().await;

    let reply = given.status(DEV_2).await;

    let expected = json!({
        "ts": 1700000999000_i64,
        "battery": {"level": 11, "charging": false},
        "network": {"type": "none"},
    });
    assert!(shows(&reply, r2, &expected), "R2 {r2:?}: {}", reply.text());
}

// ---------------------------------------------------------------------------
// TC-009
// ---------------------------------------------------------------------------

/// A `404` whose body has no part of a status.
fn is_unknown(reply: &Reply) -> bool {
    let text = reply.text();
    reply.status == StatusCode::NOT_FOUND
        && !text.contains("last_contact")
        && !text.contains("sample")
}

/// TC-009
#[tokio::test]
async fn tc_009_an_unknown_device_in_an_empty_database_is_404() {
    let given = Given::new().await;

    let reply = given.status(NOBODY).await;

    assert!(is_unknown(&reply), "{reply:?}");
}

/// TC-009
#[tokio::test]
async fn tc_009_an_unknown_device_beside_a_reported_one_is_404() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.accept(DEV_1, FP_1, &samples_only(&[s_new()])).await;

    let reply = given.status(NOBODY).await;

    assert!(is_unknown(&reply), "{reply:?}");
}

// ---------------------------------------------------------------------------
// TC-010
// ---------------------------------------------------------------------------

/// TC-010
#[tokio::test]
async fn tc_010_a_database_failure_is_503() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.accept(DEV_1, FP_1, &samples_only(&[s_new()])).await;
    given.db.pool.close().await;

    let reply = given.status(DEV_1).await;

    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE, "{reply:?}");
}

// ---------------------------------------------------------------------------
// TC-011
// ---------------------------------------------------------------------------

/// TC-011
#[tokio::test]
async fn tc_011_the_fingerprint_header_is_ignored_on_the_panel() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.enrol(DEV_2, FP_2);
    given.accept(DEV_1, FP_1, &samples_only(&[s_new()])).await;

    let mut found = Vec::new();
    for device in [DEV_1, DEV_2, NOBODY] {
        let mut replies = vec![given.status(device).await];
        for fingerprint in [FP_1, FP_2, FP_UNKNOWN] {
            replies.push(given.status_with(device, &[(HEADER, fingerprint)]).await);
        }
        found.push((
            device,
            replies
                .iter()
                .map(|reply| (reply.status, reply.text()))
                .collect::<Vec<_>>(),
        ));
    }

    let mut problems = Vec::new();
    for ((device, replies), expected) in
        found
            .iter()
            .zip([StatusCode::OK, StatusCode::OK, StatusCode::NOT_FOUND])
    {
        let first = &replies[0];
        if first.0 != expected || replies.iter().any(|reply| reply != first) {
            problems.push(format!(
                "{device}: expected {expected} four times: {replies:?}"
            ));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

// ---------------------------------------------------------------------------
// TC-012
// ---------------------------------------------------------------------------

/// `dev-ejemplo-1` after `{fixes: [F1], samples: [S_OLD, S_NEW]}`, and
/// the status queried three times plus an unknown device once.
async fn given_tc_012() -> (Given, Vec<Reply>) {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given
        .accept(DEV_1, FP_1, &batch(&[f1()], &[s_old(), s_new()]))
        .await;
    let mut replies = Vec::new();
    for _ in 0..3 {
        replies.push(given.status(DEV_1).await);
    }
    given.status(NOBODY).await;
    (given, replies)
}

/// TC-012
#[tokio::test]
async fn tc_012_repeated_status_queries_give_identical_bodies() {
    let (_given, replies) = given_tc_012().await;

    let ok = replies.iter().all(|reply| reply.status == StatusCode::OK)
        && replies.iter().all(|reply| reply.body == replies[0].body);
    assert!(ok, "{replies:?}");
}

/// TC-012
#[tokio::test]
async fn tc_012_querying_the_status_leaves_the_fixes_unchanged() {
    let (given, _) = given_tc_012().await;

    let reply = reply(
        &given.panel,
        get(&format!("/locations/{DEV_1}?from=0&to=1800000000000"), &[]),
    )
    .await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            json!({"fixes": [
                {"lat": 0.001, "lon": 0.001, "acc": 15.0, "ts": 1700000030000_i64, "prov": "gps"}
            ]})
        ),
        "{}",
        reply.text()
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_querying_the_status_creates_no_device() {
    let (given, _) = given_tc_012().await;

    let reply = given.status(NOBODY).await;

    assert!(is_unknown(&reply), "{reply:?}");
}

/// TC-012
#[tokio::test]
async fn tc_012_querying_the_status_leaves_the_device_and_its_fingerprint_unchanged() {
    let (given, _) = given_tc_012().await;
    let new = json!({
        "id": "sample-0003", "ts": 1700000120000_i64,
        "battery": {"level": 70, "charging": false}, "network": {"type": "mobile", "signal": -91},
    });

    let reply = post(&given.device, DEV_1, Some(FP_1), &samples_only(&[new])).await;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
}

// ---------------------------------------------------------------------------
// TC-013
// ---------------------------------------------------------------------------

/// `dev-ejemplo-1` with `S_NEW` accepted and `dev-ejemplo-2` enrolled,
/// never reported; returns the status body `B1` of `dev-ejemplo-1`.
async fn given_tc_013() -> (Given, Vec<u8>) {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.enrol(DEV_2, FP_2);
    given.accept(DEV_1, FP_1, &samples_only(&[s_new()])).await;
    let b1 = given.status(DEV_1).await;
    assert_eq!(b1.status, StatusCode::OK, "B1: {}", b1.text());
    (given, b1.body)
}

/// A valid sample with a `ts` later than every other one of the cases.
fn sample_x() -> Value {
    json!({
        "id": "sample-x", "ts": 1800000000000_i64,
        "battery": {"level": 5, "charging": false}, "network": {"type": "none"},
    })
}

/// The rejected requests of TC-013 (except the revoked device), each sent
/// after the previous response; returns `(what, expected, got)`.
async fn send_rejected(given: &Given) -> Vec<(&'static str, StatusCode, StatusCode)> {
    let valid = samples_only(&[sample_x()]);
    let valid = valid.as_str();
    let bad_fix = batch(&[set(f1(), "lat", json!(91))], &[sample_x()]);
    let bad_fix = bad_fix.as_str();
    let device = &given.device;
    let mut results = Vec::new();
    for (what, expected, router, path_device, fingerprint, body) in [
        (
            "no header",
            StatusCode::UNAUTHORIZED,
            device,
            DEV_1,
            None,
            valid,
        ),
        (
            "FP_UNKNOWN",
            StatusCode::UNAUTHORIZED,
            device,
            DEV_1,
            Some(FP_UNKNOWN),
            valid,
        ),
        (
            "FP_2",
            StatusCode::UNAUTHORIZED,
            device,
            DEV_1,
            Some(FP_2),
            valid,
        ),
        (
            "not JSON",
            StatusCode::BAD_REQUEST,
            device,
            DEV_1,
            Some(FP_1),
            "not json",
        ),
        (
            "{}",
            StatusCode::BAD_REQUEST,
            device,
            DEV_1,
            Some(FP_1),
            "{}",
        ),
        (
            "lat 91",
            StatusCode::BAD_REQUEST,
            device,
            DEV_1,
            Some(FP_1),
            bad_fix,
        ),
        (
            "dev-ejemplo-2 with FP_1",
            StatusCode::UNAUTHORIZED,
            device,
            DEV_2,
            Some(FP_1),
            valid,
        ),
        (
            "dev-no-existe with FP_1",
            StatusCode::UNAUTHORIZED,
            device,
            NOBODY,
            Some(FP_1),
            valid,
        ),
        (
            "panel",
            StatusCode::NOT_FOUND,
            &given.panel,
            DEV_1,
            Some(FP_1),
            valid,
        ),
    ] {
        let got = post(router, path_device, fingerprint, body).await.status;
        results.push((what, expected, got));
    }
    results
}

/// TC-013
#[tokio::test]
async fn tc_013_every_rejected_request_gets_its_rejection() {
    let (given, _) = given_tc_013().await;

    let results = send_rejected(&given).await;

    let wrong: Vec<_> = results
        .iter()
        .filter(|(_, expected, got)| expected != got)
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-013
#[tokio::test]
async fn tc_013_rejected_requests_leave_the_status_of_the_reporting_device_unchanged() {
    let (given, b1) = given_tc_013().await;
    send_rejected(&given).await;

    let reply = given.status(DEV_1).await;

    assert_eq!(
        reply.text(),
        String::from_utf8_lossy(&b1),
        "the status body changed"
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_rejected_requests_give_no_contact_to_the_never_reported_device() {
    let (given, _) = given_tc_013().await;
    send_rejected(&given).await;

    let reply = given.status(DEV_2).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, never()),
        "{}",
        reply.text()
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_a_revoked_device_is_rejected_and_gets_no_contact() {
    let (given, b1) = given_tc_013().await;
    given.revoke(DEV_2);

    let rejected = post(
        &given.device,
        DEV_2,
        Some(FP_2),
        &samples_only(&[sample_x()]),
    )
    .await;
    let second = given.status(DEV_2).await;
    let first = given.status(DEV_1).await;

    assert_eq!(
        (rejected.status, second.json(), first.body == b1),
        (StatusCode::UNAUTHORIZED, never(), true),
        "dev-ejemplo-2 {}; dev-ejemplo-1 {}",
        second.text(),
        first.text()
    );
}

// ---------------------------------------------------------------------------
// TC-014
// ---------------------------------------------------------------------------

/// TC-014
#[tokio::test]
async fn tc_014_a_resent_batch_advances_the_last_contact() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let body = batch(&[f1()], &[s_old(), s_new()]);
    let r1 = given.accept(DEV_1, FP_1, &body).await;
    until_past(r1.after, 1).await;

    let r2 = given.accept(DEV_1, FP_1, &body).await;
    let reply = given.status(DEV_1).await;

    assert!(
        shows(&reply, r2, &s_new_out()) && last_contact(&reply) > Some(r1.after),
        "R1 {r1:?}, R2 {r2:?}: {}",
        reply.text()
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_batch_resent_three_times_has_the_third_reception() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let body = batch(&[f1()], &[s_old(), s_new()]);
    let mut last = given.accept(DEV_1, FP_1, &body).await;
    let mut previous = last;
    for _ in 0..2 {
        until_past(last.after, 1).await;
        previous = last;
        last = given.accept(DEV_1, FP_1, &body).await;
    }

    let reply = given.status(DEV_1).await;

    assert!(
        shows(&reply, last, &s_new_out()) && last_contact(&reply) > Some(previous.after),
        "second {previous:?}, third {last:?}: {}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-015
// ---------------------------------------------------------------------------

/// TC-015
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_015_concurrent_accepted_requests_keep_the_latest_sample_and_a_reception_between_them() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let (old_body, new_body) = (samples_only(&[s_old()]), samples_only(&[s_new()]));

    let before = now_ms();
    let (old, new) = tokio::join!(
        post(&given.device, DEV_1, Some(FP_1), &old_body),
        post(&given.device, DEV_1, Some(FP_1), &new_body),
    );
    let after = now_ms();
    let reply = given.status(DEV_1).await;

    assert!(
        old.status == StatusCode::OK
            && new.status == StatusCode::OK
            && shows(&reply, Bracket { before, after }, &s_new_out()),
        "{old:?} {new:?} [{before}, {after}]: {}",
        reply.text()
    );
}

// ---------------------------------------------------------------------------
// TC-016
// ---------------------------------------------------------------------------

/// Deletes every fix of `device` through the pool: no route deletes fixes,
/// so this setup step is the one side channel of the cases.
async fn delete_fixes(given: &Given, device: &str) {
    sqlx::query("DELETE FROM fixes WHERE device_id = ?")
        .bind(device)
        .execute(&given.db.pool)
        .await
        .expect("the fixes are deleted");
}

fn f2() -> Value {
    json!({"id": "fix-0002", "lat": 0.002, "lon": 0.002, "acc": 15, "ts": 1700000040000_i64, "prov": "gps"})
}

/// TC-016
#[tokio::test]
async fn tc_016_deleting_every_fix_empties_the_fixes_of_the_device() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.accept(DEV_1, FP_1, &fixes_only(&[f1(), f2()])).await;
    delete_fixes(&given, DEV_1).await;

    let reply = reply(
        &given.panel,
        get(&format!("/locations/{DEV_1}?from=0&to=1800000000000"), &[]),
    )
    .await;

    assert_eq!(reply.json(), json!({"fixes": []}), "{}", reply.text());
}

/// TC-016
#[tokio::test]
async fn tc_016_the_last_contact_survives_deleting_every_fix() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let bracket = given.accept(DEV_1, FP_1, &fixes_only(&[f1(), f2()])).await;
    let b1 = given.status(DEV_1).await;
    assert!(
        shows(&b1, bracket, &Value::Null),
        "B1 {bracket:?}: {}",
        b1.text()
    );
    delete_fixes(&given, DEV_1).await;

    let reply = given.status(DEV_1).await;

    assert_eq!(reply.text(), b1.text(), "the status body changed");
}

/// TC-016
#[tokio::test]
async fn tc_016_the_last_contact_and_sample_survive_deleting_every_fix() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    let bracket = given
        .accept(DEV_1, FP_1, &batch(&[f1(), f2()], &[s_new()]))
        .await;
    let b1 = given.status(DEV_1).await;
    assert!(
        shows(&b1, bracket, &s_new_out()),
        "B1 {bracket:?}: {}",
        b1.text()
    );
    delete_fixes(&given, DEV_1).await;

    let reply = given.status(DEV_1).await;

    assert_eq!(reply.text(), b1.text(), "the status body changed");
}

// ---------------------------------------------------------------------------
// TC-017
// ---------------------------------------------------------------------------

/// TC-017
#[tokio::test]
async fn tc_017_the_status_route_does_not_exist_on_the_device_api() {
    let given = Given::new().await;
    given.enrol(DEV_1, FP_1);
    given.accept(DEV_1, FP_1, &samples_only(&[s_new()])).await;

    let mut replies = Vec::new();
    for (device, headers) in [
        (DEV_1, vec![]),
        (DEV_1, vec![(HEADER, FP_1)]),
        (NOBODY, vec![(HEADER, FP_1)]),
    ] {
        replies.push(reply(&given.device, get(&format!("/status/{device}"), &headers)).await);
    }

    let served: Vec<&Reply> = replies
        .iter()
        .filter(|reply| {
            let text = reply.text();
            reply.status != StatusCode::NOT_FOUND
                || text.contains("last_contact")
                || text.contains("72")
        })
        .collect();
    assert!(served.is_empty(), "{served:#?}");
}

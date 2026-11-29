//! `GET /locations/{device}?from=&to=` on the panel: the fixes of one device
//! in a range of device time, ordered by time. Fixes are stored only through
//! `POST /telemetry/{device}` on the device API.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

/// A fix as the response gives it: `lat`, `lon`, `acc`, `ts`, `prov`.
type FixOut = (f64, f64, f64, i64, String);

/// The panel and device routers on one migrated database, and a counter
/// that gives every sent fix its own client id.
struct Given {
    db: Db,
    device: Router,
    panel: Router,
    sent: usize,
}

impl Given {
    async fn new() -> Self {
        let db = Db::migrated().await;
        let device = db.device_router();
        let panel = db.panel_router();
        Self {
            db,
            device,
            panel,
            sent: 0,
        }
    }

    fn enrol(&self, id: &str, fingerprint: &str) {
        self.db.cli().enrol(id, NAME, fingerprint);
    }

    /// Sends one fix (without `id`) for `device`; the fix must be stored.
    async fn send(&mut self, device: &str, fingerprint: &str, fix: Value) {
        self.sent += 1;
        let fix = set(fix, "id", Value::from(format!("fix-{:04}", self.sent)));
        let status = post_fix(&self.device, device, Some(fingerprint), &fixes_only(&[fix])).await;
        assert_eq!(status, StatusCode::OK, "the fix must be stored");
    }

    /// Sends a fix at `ts` with `lat` and otherwise fixed values.
    async fn send_at(&mut self, device: &str, fingerprint: &str, ts: i64, lat: f64) {
        self.send(
            device,
            fingerprint,
            json!({"lat": lat, "lon": 0.001, "acc": 10.0, "ts": ts, "prov": "gps"}),
        )
        .await;
    }

    async fn get(&self, path: &str) -> Reply {
        reply(&self.panel, get(path, &[])).await
    }

    /// The status and the `ts` values of the response, in response order.
    async fn ts_list(&self, path: &str) -> (StatusCode, Option<Vec<i64>>) {
        let reply = self.get(path).await;
        let ts = fixes_of(&reply).map(|fixes| {
            fixes
                .iter()
                .map(|fix| fix["ts"].as_i64().unwrap_or(-1))
                .collect()
        });
        (reply.status, ts)
    }

    /// The status and the `lat` values of the response, in response order.
    async fn lat_list(&self, path: &str) -> (StatusCode, Option<Vec<f64>>) {
        let reply = self.get(path).await;
        let lats = fixes_of(&reply).map(|fixes| {
            fixes
                .iter()
                .map(|fix| fix["lat"].as_f64().unwrap_or(f64::NAN))
                .collect()
        });
        (reply.status, lats)
    }
}

/// The `fixes` list when the body is a JSON object whose only key is
/// `fixes` and whose value is a list.
fn fixes_of(reply: &Reply) -> Option<Vec<Value>> {
    let body = reply.json();
    let object = body.as_object()?;
    if object.len() != 1 {
        return None;
    }
    object.get("fixes")?.as_array().cloned()
}

/// The five values of a fix object, `None` when its key set is not exactly
/// `{lat, lon, acc, ts, prov}` or a value has the wrong type.
fn fix_out(fix: &Value) -> Option<FixOut> {
    let object = fix.as_object()?;
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["acc", "lat", "lon", "prov", "ts"] {
        return None;
    }
    Some((
        object["lat"].as_f64()?,
        object["lon"].as_f64()?,
        object["acc"].as_f64()?,
        object["ts"].as_i64()?,
        object["prov"].as_str()?.to_string(),
    ))
}

fn out(lat: f64, lon: f64, acc: f64, ts: i64, prov: &str) -> Option<FixOut> {
    Some((lat, lon, acc, ts, prov.to_string()))
}

/// `dev-a` with the three day-1 fixes of TC-002 and two fixes on day 2.
async fn given_tc_002() -> Given {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    for fix in [
        json!({"lat": 0.001, "lon": -0.002, "acc": 12.5, "ts": 1700000001000_i64, "prov": "gps"}),
        json!({"lat": -0.003, "lon": 0.004, "acc": 0, "ts": 1700000002000_i64, "prov": "fused"}),
        json!({"lat": 0.005, "lon": 0.006, "acc": 300.25, "ts": 1700000003000_i64, "prov": "network"}),
        json!({"lat": 0.007, "lon": 0.007, "acc": 5.0, "ts": 1700086401000_i64, "prov": "gps"}),
        json!({"lat": 0.008, "lon": 0.008, "acc": 6.0, "ts": 1700086402000_i64, "prov": "gps"}),
    ] {
        given.send("dev-a", FP_A, fix).await;
    }
    given
}

/// TC-002
#[tokio::test]
async fn tc_002_a_range_returns_exactly_its_fixes_with_their_five_fields() {
    let given = given_tc_002().await;

    let reply = given
        .get("/locations/dev-a?from=1700000000000&to=1700086400000")
        .await;
    let fixes = fixes_of(&reply).map(|fixes| fixes.iter().map(fix_out).collect::<Vec<_>>());

    assert_eq!(
        (reply.status, reply.content_type.as_deref(), fixes),
        (
            StatusCode::OK,
            Some("application/json"),
            Some(vec![
                out(0.001, -0.002, 12.5, 1700000001000, "gps"),
                out(-0.003, 0.004, 0.0, 1700000002000, "fused"),
                out(0.005, 0.006, 300.25, 1700000003000, "network"),
            ])
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_the_next_range_returns_only_the_next_days_fixes() {
    let given = given_tc_002().await;

    let listed = given
        .ts_list("/locations/dev-a?from=1700086400000&to=1700172800000")
        .await;

    assert_eq!(
        listed,
        (StatusCode::OK, Some(vec![1700086401000, 1700086402000]))
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_extra_query_parameters_change_nothing() {
    let given = given_tc_002().await;

    let plain = given
        .get("/locations/dev-a?from=1700000000000&to=1700086400000")
        .await;
    let extra = given
        .get("/locations/dev-a?from=1700000000000&to=1700086400000&device=dev-b&limit=1")
        .await;

    assert_eq!(
        (
            plain.status,
            fixes_of(&plain).map(|fixes| fixes.len()),
            &extra
        ),
        (StatusCode::OK, Some(3), &plain)
    );
}

/// `dev-a` with fixes at the four `ts` values of TC-003.
async fn given_tc_003() -> Given {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    for ts in [1699999999999, 1700000000000, 1700000002999, 1700000003000] {
        given.send_at("dev-a", FP_A, ts, 0.001).await;
    }
    given
}

/// TC-003
#[tokio::test]
async fn tc_003_from_is_included_and_to_is_excluded() {
    let given = given_tc_003().await;

    let listed = given
        .ts_list("/locations/dev-a?from=1700000000000&to=1700000003000")
        .await;

    assert_eq!(
        listed,
        (StatusCode::OK, Some(vec![1700000000000, 1700000002999]))
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_range_boundaries_at_one_millisecond() {
    let given = given_tc_003().await;

    let listed = [
        given
            .ts_list("/locations/dev-a?from=0&to=1700000000000")
            .await,
        given
            .ts_list("/locations/dev-a?from=1700000000000&to=1700000000001")
            .await,
    ];

    assert_eq!(
        listed,
        [
            (StatusCode::OK, Some(vec![1699999999999])),
            (StatusCode::OK, Some(vec![1700000000000])),
        ]
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_fixes_are_ordered_by_ts_and_ties_by_reception_order() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    for (ts, lat) in [(3000, 0.003), (1000, 0.001), (2000, 0.0021), (2000, 0.0022)] {
        given.send_at("dev-a", FP_A, ts, lat).await;
    }

    let listed = given.lat_list("/locations/dev-a?from=0&to=10000").await;

    assert_eq!(
        listed,
        (StatusCode::OK, Some(vec![0.001, 0.0021, 0.0022, 0.003]))
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_a_revoked_device_still_returns_its_fixes() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;
    given.db.cli().revoke("dev-a");

    let listed = given
        .ts_list("/locations/dev-a?from=1700000000000&to=1700000002000")
        .await;

    assert_eq!(listed, (StatusCode::OK, Some(vec![1700000001000])));
}

/// TC-006
#[tokio::test]
async fn tc_006_only_the_route_devices_fixes_are_returned() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.enrol("dev-b", FP_B);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;
    given.send_at("dev-b", FP_B, 1700000001000, 0.009).await;
    given.send_at("dev-b", FP_B, 1700000002000, 0.008).await;

    let listed = [
        given
            .lat_list("/locations/dev-a?from=1700000000000&to=1700000003000")
            .await,
        given
            .lat_list("/locations/dev-b?from=1700000000000&to=1700000003000")
            .await,
    ];

    assert_eq!(
        listed,
        [
            (StatusCode::OK, Some(vec![0.001])),
            (StatusCode::OK, Some(vec![0.009, 0.008])),
        ]
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_an_empty_range_and_a_device_without_fixes_return_an_empty_list() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.enrol("dev-b", FP_B);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;

    let replies = [
        given
            .get("/locations/dev-a?from=1800000000000&to=1800086400000")
            .await,
        given.get("/locations/dev-b?from=0&to=1800000000000").await,
    ];

    assert_eq!(
        replies.map(|reply| (reply.status, reply.json())),
        [
            (StatusCode::OK, json(r#"{"fixes":[]}"#)),
            (StatusCode::OK, json(r#"{"fixes":[]}"#)),
        ]
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_a_missing_or_invalid_range_is_400_even_for_an_unknown_device() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;
    let mut paths: Vec<String> = [
        "",
        "?from=0",
        "?to=10",
        "?from=-1&to=10",
        "?from=0&to=-1",
        "?from=1.5&to=10",
        "?from=0&to=1.5",
        "?from=abc&to=10",
        "?from=0&to=abc",
        "?from=&to=10",
        "?from=0&to=",
        "?from=10&to=10",
        "?from=11&to=10",
    ]
    .iter()
    .map(|query| format!("/locations/dev-a{query}"))
    .collect();
    paths.push("/locations/nobody?from=10&to=10".into());
    paths.push("/locations/nobody?to=10".into());

    let mut accepted = Vec::new();
    for path in &paths {
        let reply = given.get(path).await;
        if reply.status != StatusCode::BAD_REQUEST || reply.text().contains("\"ts\"") {
            accepted.push((path.clone(), reply.status, reply.text()));
        }
    }

    assert!(accepted.is_empty(), "not rejected with 400: {accepted:#?}");
}

/// TC-009
#[tokio::test]
async fn tc_009_an_unknown_device_in_an_empty_database_is_404() {
    let given = Given::new().await;

    let reply = given.get("/locations/nobody?from=0&to=1800000000000").await;

    assert_eq!(
        (reply.status, reply.text()),
        (StatusCode::NOT_FOUND, "unknown device\n".to_string())
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_an_unknown_device_beside_an_enrolled_one_is_404() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;

    let reply = given.get("/locations/nobody?from=0&to=1800000000000").await;

    assert_eq!(
        (reply.status, reply.text()),
        (StatusCode::NOT_FOUND, "unknown device\n".to_string())
    );
}

/// TC-010
#[tokio::test]
async fn tc_010_a_database_failure_is_503() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;
    given.db.pool.close().await;

    let reply = given.get("/locations/dev-a?from=0&to=1800000000000").await;

    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}

/// TC-011
#[tokio::test]
async fn tc_011_the_fingerprint_header_is_ignored_on_the_panel() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.enrol("dev-b", FP_B);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;
    given.send_at("dev-a", FP_A, 1700000002000, 0.002).await;
    let paths = [
        "/locations/dev-a?from=0&to=1800000000000",
        "/locations/nobody?from=0&to=1",
        "/locations/dev-a?from=5&to=1",
        "/map/dev-a",
    ];

    let mut statuses = Vec::new();
    let mut differing = Vec::new();
    for path in paths {
        let plain = reply(&given.panel, get(path, &[])).await;
        for fingerprint in [FP_A, FP_B, FP_F] {
            let with_header = reply(&given.panel, get(path, &[(HEADER, fingerprint)])).await;
            if with_header != plain {
                differing.push((path, fingerprint));
            }
        }
        statuses.push(plain.status);
    }

    assert_eq!(
        (statuses, differing),
        (
            vec![
                StatusCode::OK,
                StatusCode::NOT_FOUND,
                StatusCode::BAD_REQUEST,
                StatusCode::OK
            ],
            vec![]
        )
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_querying_fixes_changes_no_data() {
    let mut given = Given::new().await;
    given.enrol("dev-a", FP_A);
    given.send_at("dev-a", FP_A, 1700000001000, 0.001).await;
    given.send_at("dev-a", FP_A, 1700000002000, 0.002).await;
    let last_contact = given.db.last_contact("dev-a").await;

    let mut bodies = Vec::new();
    for _ in 0..3 {
        bodies.push(given.get("/locations/dev-a?from=0&to=1800000000000").await);
    }
    given.get("/locations/dev-a?from=5&to=1").await;
    given.get("/locations/nobody?from=0&to=1").await;
    given.get("/map/dev-a").await;
    let after = given.db.last_contact("dev-a").await;
    let later_fix = fixes_only(&[json!({
        "id": "fix-later", "lat": 0.003, "lon": 0.003, "acc": 10.0,
        "ts": 1700000003000_i64, "prov": "gps"
    })]);
    let later = post_fix(&given.device, "dev-a", Some(FP_A), &later_fix).await;

    let counts: Vec<Option<usize>> = bodies
        .iter()
        .map(|reply| fixes_of(reply).map(|fixes| fixes.len()))
        .collect();
    assert_eq!(
        (
            counts,
            bodies[0] == bodies[1] && bodies[1] == bodies[2],
            after,
            later
        ),
        (
            vec![Some(2), Some(2), Some(2)],
            true,
            last_contact,
            StatusCode::OK
        )
    );
}

//! `GET /locations/{device}/stops?from=&to=` on the panel: the stops of one
//! device in a range of device time. Fixes reach the database only through
//! `POST /telemetry/{device}` on the device API, in the order each case lists
//! them. Earlier catalogues hold the cases up to TC-250; this file covers
//! TC-251 onwards.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

// Local times of 2026-11-18 (Europe/Madrid, UTC+1), in Unix ms.
const D0: i64 = 1794956400000;
const T1000: i64 = 1794992400000;
const T1005: i64 = 1794992700000;
const T1006: i64 = 1794992760000;
const T1008: i64 = 1794992880000;
const T1010: i64 = 1794993000000;
const T101001: i64 = 1794993001000;
const T1012: i64 = 1794993120000;
const T1020: i64 = 1794993600000;
const T1100: i64 = 1794996000000;
const T1130: i64 = 1794997800000;

/// Places of the test data, `(lat, lon)`.
const A: (f64, f64) = (0.01, 0.01);
const A55: (f64, f64) = (0.0105, 0.01);
const A60: (f64, f64) = (0.01054, 0.01);
const A90: (f64, f64) = (0.01081, 0.01);
const A99: (f64, f64) = (0.01089, 0.01);
const A101: (f64, f64) = (0.01091, 0.01);
const A120: (f64, f64) = (0.01108, 0.01);
const A150: (f64, f64) = (0.01135, 0.01);
const B: (f64, f64) = (0.05, 0.05);

/// The stops of the day 2026-11-18 for `dev-a`.
const DAY_A: &str = "/locations/dev-a/stops?from=1794956400000&to=1795042800000";

/// A stop as the response gives it: `from`, `to`, `lat`, `lon`.
type StopOut = (i64, i64, f64, f64);

/// The panel and device routers on one migrated database.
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

    /// A database with `dev-a` enrolled with `FP_A`.
    async fn with_dev_a() -> Self {
        let given = Self::new().await;
        given.enrol("dev-a", FP_A);
        given
    }

    fn enrol(&self, id: &str, fingerprint: &str) {
        self.db.cli().enrol(id, NAME, fingerprint);
    }

    /// Sends one fix at `place` and `ts` (acc 20) for `device`; it must be
    /// stored.
    async fn send(&mut self, device: &str, fingerprint: &str, place: (f64, f64), ts: i64) {
        self.sent += 1;
        let fix = json!({
            "id": format!("fix-{:04}", self.sent),
            "lat": place.0, "lon": place.1, "acc": 20.0, "ts": ts, "prov": "gps",
        });
        let status = post_fix(&self.device, device, Some(fingerprint), &fixes_only(&[fix])).await;
        assert_eq!(status, StatusCode::OK, "the fix must be stored");
    }

    /// Sends `fixes` for `dev-a`, in order.
    async fn send_a(&mut self, fixes: &[((f64, f64), i64)]) {
        for (place, ts) in fixes {
            self.send("dev-a", FP_A, *place, *ts).await;
        }
    }

    async fn get(&self, path: &str) -> Reply {
        reply(&self.panel, get(path, &[])).await
    }

    /// The status and the stops of the response.
    async fn stops(&self, path: &str) -> (StatusCode, Option<Vec<StopOut>>) {
        let reply = self.get(path).await;
        (reply.status, stops_of(&reply))
    }
}

/// The stops when the body is an object whose only key is `stops`, a list
/// of objects with exactly the keys `from`, `to`, `lat`, `lon`.
fn stops_of(reply: &Reply) -> Option<Vec<StopOut>> {
    let body = reply.json();
    let object = body.as_object()?;
    if object.len() != 1 {
        return None;
    }
    object
        .get("stops")?
        .as_array()?
        .iter()
        .map(stop_out)
        .collect()
}

fn stop_out(stop: &Value) -> Option<StopOut> {
    let object = stop.as_object()?;
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["from", "lat", "lon", "to"] {
        return None;
    }
    Some((
        object["from"].as_i64()?,
        object["to"].as_i64()?,
        object["lat"].as_f64()?,
        object["lon"].as_f64()?,
    ))
}

fn stop(from: i64, to: i64, place: (f64, f64)) -> StopOut {
    (from, to, place.0, place.1)
}

fn ok(stops: Vec<StopOut>) -> (StatusCode, Option<Vec<StopOut>>) {
    (StatusCode::OK, Some(stops))
}

/// TC-251
#[tokio::test]
async fn tc_251_a_twenty_minute_stay_is_one_stop_with_the_exact_body() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A, T1005), (A, T1012), (A, T1020)])
        .await;

    let reply = given.get(DAY_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            json(r#"{"stops":[{"from":1794992400000,"to":1794993600000,"lat":0.01,"lon":0.01}]}"#)
        )
    );
}

/// TC-251
#[tokio::test]
async fn tc_251_a_stop_has_exactly_the_keys_from_to_lat_lon() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A, T1005), (A, T1012), (A, T1020)])
        .await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1000, T1020, A)]));
}

/// TC-252
#[tokio::test]
async fn tc_252_an_eight_minute_stay_is_not_a_stop() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A, T1008)]).await;

    let reply = given.get(DAY_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json(r#"{"stops":[]}"#))
    );
}

/// TC-253
#[tokio::test]
async fn tc_253_exactly_ten_minutes_is_not_a_stop() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A, T1010)]).await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![]));
}

/// TC-254
#[tokio::test]
async fn tc_254_ten_minutes_and_one_millisecond_is_a_stop() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A, T101001)]).await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1000, T101001, A)]));
}

/// TC-255
#[tokio::test]
async fn tc_255_a_far_fix_cuts_the_sequence_and_the_return_does_not_join_it() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A, T1006), (A150, T1008), (A, T1020)])
        .await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![]));
}

/// TC-256
#[tokio::test]
async fn tc_256_a_fix_at_ninety_metres_keeps_the_sequence() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A, T1006), (A90, T1008), (A, T1020)])
        .await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1000, T1020, A)]));
}

/// TC-257 (a)
#[tokio::test]
async fn tc_257_a_fix_at_ninety_nine_metres_is_inside_the_radius() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A99, T1012)]).await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1000, T1012, A)]));
}

/// TC-257 (b)
#[tokio::test]
async fn tc_257_a_fix_at_one_hundred_and_one_metres_is_outside_the_radius() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A101, T1012)]).await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![]));
}

/// TC-258
#[tokio::test]
async fn tc_258_distance_is_to_the_starting_fix_and_the_search_restarts_at_the_next_fix() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A60, T1005), (A120, T1012), (A120, T1020)])
        .await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1005, T1020, A60)]));
}

/// TC-259
#[tokio::test]
async fn tc_259_a_lone_first_fix_is_not_a_stop_and_the_next_fix_starts_a_new_search() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (B, T1005), (B, T1012), (B, T1020)])
        .await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1005, T1020, B)]));
}

/// TC-260
#[tokio::test]
async fn tc_260_stops_follow_ts_order_not_reception_order() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(B, T1100), (B, T1130), (A, T1000), (A, T1012), (A, T1020)])
        .await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(
        listed,
        ok(vec![stop(T1000, T1020, A), stop(T1100, T1130, B)])
    );
}

/// TC-261
#[tokio::test]
async fn tc_261_a_long_stay_is_one_stop() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A, T1012), (A, T1020), (A, T1100), (A, T1130)])
        .await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1000, T1130, A)]));
}

/// TC-262
#[tokio::test]
async fn tc_262_with_equal_ts_the_first_received_fix_is_the_starting_fix() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A55, T1000), (A, T1000), (A, T1020)]).await;

    let listed = given.stops(DAY_A).await;

    assert_eq!(listed, ok(vec![stop(T1000, T1020, A55)]));
}

/// TC-263
#[tokio::test]
async fn tc_263_the_fix_at_to_is_excluded_and_does_not_lengthen_the_stop() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A, T1005), (A, T1012), (A, T1020)])
        .await;

    let listed = given
        .stops(&format!("/locations/dev-a/stops?from={D0}&to={T1020}"))
        .await;

    assert_eq!(listed, ok(vec![stop(T1000, T1012, A)]));
}

/// TC-264
#[tokio::test]
async fn tc_264_from_is_included_and_a_fix_before_it_plays_no_part() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A55, T1000), (A, T1005), (A, T1012), (A, T1020)])
        .await;

    let listed = given
        .stops(&format!(
            "/locations/dev-a/stops?from={T1005}&to=1795042800000"
        ))
        .await;

    assert_eq!(listed, ok(vec![stop(T1005, T1020, A)]));
}

/// TC-265
#[tokio::test]
async fn tc_265_fixes_of_the_same_place_outside_the_range_do_not_count() {
    let mut given = Given::with_dev_a().await;
    given
        .send_a(&[(A, T1000), (A, T1005), (A, T1012), (A, T1020)])
        .await;

    let listed = given
        .stops(&format!("/locations/dev-a/stops?from={T1000}&to={T1010}"))
        .await;

    assert_eq!(listed, ok(vec![]));
}

/// TC-266
#[tokio::test]
async fn tc_266_fixes_of_two_devices_never_form_a_stop_together() {
    let mut given = Given::with_dev_a().await;
    given.enrol("dev-b", FP_B);
    given.send_a(&[(A, T1000), (A, T1005)]).await;
    for (place, ts) in [(A, T1012), (A, T1020), (B, T1100), (B, T1130)] {
        given.send("dev-b", FP_B, place, ts).await;
    }

    let listed = [
        given.stops(DAY_A).await,
        given
            .stops("/locations/dev-b/stops?from=1794956400000&to=1795042800000")
            .await,
    ];

    assert_eq!(listed, [ok(vec![]), ok(vec![stop(T1100, T1130, B)])]);
}

/// TC-267
#[tokio::test]
async fn tc_267_a_device_without_fixes_has_no_stops() {
    let given = Given::with_dev_a().await;

    let reply = given.get(DAY_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json(r#"{"stops":[]}"#))
    );
}

/// TC-267
#[tokio::test]
async fn tc_267_a_revoked_device_still_has_its_stops() {
    let mut given = Given::new().await;
    given.enrol("dev-r", FP_F);
    given.send("dev-r", FP_F, A, T1000).await;
    given.send("dev-r", FP_F, A, T1020).await;
    given.db.cli().revoke("dev-r");

    let listed = given
        .stops("/locations/dev-r/stops?from=1794956400000&to=1795042800000")
        .await;

    assert_eq!(listed, ok(vec![stop(T1000, T1020, A)]));
}

/// TC-268
#[tokio::test]
async fn tc_268_a_missing_or_invalid_range_is_400_even_for_an_unknown_device() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A, T1020)]).await;
    let paths = [
        "/locations/dev-a/stops?to=1795042800000",
        "/locations/dev-a/stops?from=1794956400000",
        "/locations/dev-a/stops?from=-1&to=1795042800000",
        "/locations/dev-a/stops?from=1.5&to=1795042800000",
        "/locations/dev-a/stops?from=abc&to=1795042800000",
        "/locations/dev-a/stops?from=&to=1795042800000",
        "/locations/dev-a/stops?from=1794956400000&to=abc",
        "/locations/dev-a/stops?from=1794993000000&to=1794993000000",
        "/locations/dev-a/stops?from=1794993000000&to=1794992400000",
        "/locations/nobody/stops?from=abc&to=1",
    ];

    let mut accepted = Vec::new();
    for path in paths {
        let reply = given.get(path).await;
        if reply.status != StatusCode::BAD_REQUEST {
            accepted.push((path, reply.status, reply.text()));
        }
    }

    assert!(accepted.is_empty(), "not rejected with 400: {accepted:#?}");
}

/// TC-269
#[tokio::test]
async fn tc_269_an_unknown_device_with_a_valid_range_is_404() {
    let given = Given::with_dev_a().await;

    let reply = given
        .get("/locations/nobody/stops?from=1794956400000&to=1795042800000")
        .await;

    assert_eq!(
        (reply.status, reply.text()),
        (StatusCode::NOT_FOUND, "unknown device\n".to_string())
    );
}

/// TC-270: the database becomes unavailable, as in `latest.rs` TC-050.
#[tokio::test]
async fn tc_270_a_database_failure_is_503() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A, T1020)]).await;
    given.db.pool.close().await;

    let reply = given.get(DAY_A).await;

    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}

/// TC-271
#[tokio::test]
async fn tc_271_the_fingerprint_header_is_ignored_and_reads_change_nothing() {
    let mut given = Given::with_dev_a().await;
    given.enrol("dev-b", FP_B);
    given.send_a(&[(A, T1000), (A, T1012), (A, T1020)]).await;
    let last_contact = given.db.last_contact("dev-a").await;
    let fixes_path = "/locations/dev-a?from=1794956400000&to=1795042800000";
    let fixes_before = given.get(fixes_path).await;

    let replies = [
        reply(&given.panel, get(DAY_A, &[])).await,
        reply(&given.panel, get(DAY_A, &[(HEADER, FP_B)])).await,
        reply(&given.panel, get(DAY_A, &[])).await,
        reply(&given.panel, get(DAY_A, &[])).await,
    ];
    let fixes_after = given.get(fixes_path).await;
    let last_contact_after = given.db.last_contact("dev-a").await;

    let listed: Vec<_> = replies
        .iter()
        .map(|reply| (reply.status, stops_of(reply)))
        .collect();
    assert_eq!(
        (
            listed,
            replies
                .iter()
                .all(|reply| reply.text() == replies[0].text()),
            fixes_after == fixes_before,
            fixes_after.json()["fixes"].as_array().map(Vec::len),
            last_contact_after == last_contact,
        ),
        (
            vec![ok(vec![stop(T1000, T1020, A)]); 4],
            true,
            true,
            Some(3),
            true,
        )
    );
}

/// TC-272
#[tokio::test]
async fn tc_272_the_device_api_has_no_stops_route() {
    let mut given = Given::with_dev_a().await;
    given.send_a(&[(A, T1000), (A, T1020)]).await;

    let statuses = [
        reply(&given.device, get(DAY_A, &[])).await.status,
        reply(&given.device, get(DAY_A, &[(HEADER, FP_A)]))
            .await
            .status,
        given.get(DAY_A).await.status,
    ];

    assert_eq!(
        statuses,
        [StatusCode::NOT_FOUND, StatusCode::NOT_FOUND, StatusCode::OK]
    );
}

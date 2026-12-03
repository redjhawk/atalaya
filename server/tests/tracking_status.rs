//! The tracking state of a sample (issue #86): sent in a batch on the device
//! API and read back through `GET /status/{device}` on the panel.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const DEV_1: &str = "dev-ejemplo-1";
const DEV_2: &str = "dev-ejemplo-2";
const DEV_3: &str = "dev-ejemplo-3";

/// Start and end of a range that holds every timestamp of these cases.
const DAY_FROM: i64 = 1_699_920_000_000;
const DAY_TO: i64 = 1_700_006_400_000;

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
        let given = Self { db, device, panel };
        given.db.cli().enrol(DEV_1, NAME, FP_A);
        given.db.cli().enrol(DEV_2, NAME, FP_B);
        given
    }

    async fn post(&self, device: &str, body: &str) -> Reply {
        let fingerprint = if device == DEV_2 { FP_B } else { FP_A };
        post(&self.device, device, Some(fingerprint), body).await
    }

    /// Posts `body`; it must be accepted.
    async fn accept(&self, device: &str, body: &str) {
        let reply = self.post(device, body).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    }

    async fn status(&self, device: &str) -> Reply {
        reply(&self.panel, get(&format!("/status/{device}"), &[])).await
    }

    async fn sample(&self, device: &str) -> Value {
        self.status(device).await.json()["sample"].clone()
    }
}

/// `S(id, ts)` of the test cases.
fn s(id: &str, ts: i64) -> Value {
    json!({
        "id": id, "ts": ts,
        "battery": {"level": 12, "charging": false},
        "network": {"type": "mobile"},
    })
}

/// `S(id, ts) + T`.
fn st(id: &str, ts: i64, tracking: Value) -> Value {
    set(s(id, ts), "tracking", tracking)
}

fn mov() -> Value {
    json!({"state": "moving"})
}

fn still() -> Value {
    json!({"state": "still", "since": 1700000300000_i64})
}

fn red() -> Value {
    json!({"state": "reduced"})
}

fn nop() -> Value {
    json!({"state": "no_permission"})
}

fn one(sample: Value) -> String {
    batch(&[], &[sample])
}

/// TC-251
#[tokio::test]
async fn tc_251_a_sample_without_tracking_gets_the_unchanged_ack() {
    let given = Given::new().await;

    let reply = given
        .post(DEV_1, &one(s("sample-0001", 1700000000000)))
        .await;

    assert!(
        reply.is_ack(r#"{"fixes":[],"samples":["sample-0001"]}"#),
        "{}",
        reply.text()
    );
}

/// TC-251
#[tokio::test]
async fn tc_251_a_sample_without_tracking_has_no_tracking_in_the_status() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(s("sample-0001", 1700000000000)))
        .await;

    assert_eq!(
        given.sample(DEV_1).await,
        json!({"ts":1700000000000_i64,"battery":{"level":12,"charging":false},"network":{"type":"mobile"}})
    );
}

/// TC-252
#[tokio::test]
async fn tc_252_a_reduced_sample_is_acknowledged() {
    let given = Given::new().await;

    let reply = given
        .post(DEV_1, &one(st("sample-0003", 1700000900000, red())))
        .await;

    assert!(
        reply.is_ack(r#"{"fixes":[],"samples":["sample-0003"]}"#),
        "{}",
        reply.text()
    );
}

/// TC-252
#[tokio::test]
async fn tc_252_the_status_sample_carries_the_reduced_state() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0003", 1700000900000, red())))
        .await;

    assert_eq!(
        given.sample(DEV_1).await,
        json!({
            "ts":1700000900000_i64,
            "battery":{"level":12,"charging":false},
            "network":{"type":"mobile"},
            "tracking":{"state":"reduced"},
        })
    );
}

/// TC-252
#[tokio::test]
async fn tc_252_the_status_still_has_the_last_contact() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0003", 1700000900000, red())))
        .await;

    let body = given.status(DEV_1).await.json();

    assert!(body["last_contact"].is_i64(), "{body}");
}

/// TC-253
#[tokio::test]
async fn tc_253_a_still_state_round_trips_with_its_since() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0002", 1700000600000, still())))
        .await;

    assert_eq!(
        given.sample(DEV_1).await["tracking"],
        json!({"state":"still","since":1700000300000_i64})
    );
}

/// TC-254
#[tokio::test]
async fn tc_254_each_device_keeps_its_own_state() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0001", 1700000000000, mov())))
        .await;
    given
        .accept(DEV_2, &one(st("sample-0001", 1700000000000, nop())))
        .await;

    let states = (
        given.sample(DEV_1).await["tracking"].clone(),
        given.sample(DEV_2).await["tracking"].clone(),
    );

    assert_eq!(
        states,
        (json!({"state":"moving"}), json!({"state":"no_permission"}))
    );
}

/// TC-255
#[tokio::test]
async fn tc_255_unknown_fields_inside_tracking_are_ignored() {
    let given = Given::new().await;
    given
        .accept(
            DEV_1,
            &one(st(
                "sample-0001",
                1700000000000,
                json!({"state":"moving","extra":1}),
            )),
        )
        .await;

    assert_eq!(
        given.sample(DEV_1).await["tracking"],
        json!({"state":"moving"})
    );
}

/// The invalid `tracking` values of TC-256, with the path the rejection names.
fn tc_256_rows() -> Vec<(Value, &'static str)> {
    let t = "samples[1].tracking";
    let state = "samples[1].tracking.state";
    let since = "samples[1].tracking.since";
    vec![
        (json!("moving"), t),
        (json!([]), t),
        (json!({}), state),
        (json!({"state":"paused"}), state),
        (json!({"state":"MOVING"}), state),
        (json!({"state":null}), state),
        (json!({"state":"still"}), since),
        (json!({"state":"still","since":0}), since),
        (json!({"state":"still","since":-5}), since),
        (json!({"state":"still","since":1.5}), since),
        (json!({"state":"still","since":"1700000300000"}), since),
        (json!({"state":"moving","since":1700000300000_i64}), since),
        (json!({"state":"reduced","since":1700000300000_i64}), since),
        (
            json!({"state":"no_permission","since":1700000300000_i64}),
            since,
        ),
    ]
}

fn tc_256_body(tracking: Value) -> String {
    batch(
        &[fix_at("fix-0009", 1700000150000)],
        &[
            s("sample-0008", 1700000100000),
            st("sample-0009", 1700000200000, tracking),
        ],
    )
}

/// `DEV_1` with `S("sample-0001", 1700000000000) + MOV` stored.
async fn given_tc_256() -> Given {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0001", 1700000000000, mov())))
        .await;
    given
}

/// TC-256
#[tokio::test]
async fn tc_256_every_invalid_tracking_is_rejected_naming_its_path() {
    let given = given_tc_256().await;
    let mut wrong = Vec::new();

    for (tracking, path) in tc_256_rows() {
        let reply = given.post(DEV_1, &tc_256_body(tracking.clone())).await;
        if !reply.is_rejection_naming(path) {
            wrong.push(format!("{tracking}: {} {}", reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-256
#[tokio::test]
async fn tc_256_a_repeated_invalid_batch_gets_the_same_rejection() {
    let given = given_tc_256().await;
    let mut wrong = Vec::new();

    for (tracking, _) in tc_256_rows() {
        let body = tc_256_body(tracking.clone());
        let first = given.post(DEV_1, &body).await;
        let second = given.post(DEV_1, &body).await;
        if first.status != StatusCode::BAD_REQUEST || first != second {
            wrong.push(format!("{tracking}: {} / {}", first.text(), second.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-256
#[tokio::test]
async fn tc_256_rejected_batches_leave_the_status_unchanged() {
    let given = given_tc_256().await;
    let before = given.status(DEV_1).await.json();

    for (tracking, _) in tc_256_rows() {
        given.post(DEV_1, &tc_256_body(tracking)).await;
    }

    assert_eq!(given.status(DEV_1).await.json(), before);
}

/// TC-256
#[tokio::test]
async fn tc_256_rejected_batches_keep_the_stored_moving_sample() {
    let given = given_tc_256().await;

    for (tracking, _) in tc_256_rows() {
        given.post(DEV_1, &tc_256_body(tracking)).await;
    }

    let sample = given.sample(DEV_1).await;
    assert_eq!(
        (sample["ts"].clone(), sample["tracking"].clone()),
        (json!(1700000000000_i64), json!({"state":"moving"}))
    );
}

/// TC-256
#[tokio::test]
async fn tc_256_rejected_batches_store_no_fix() {
    let given = given_tc_256().await;

    for (tracking, _) in tc_256_rows() {
        given.post(DEV_1, &tc_256_body(tracking)).await;
    }

    assert_eq!(
        range_ts(&given.panel, DEV_1, DAY_FROM, DAY_TO).await,
        Some(vec![])
    );
}

/// TC-257
#[tokio::test]
async fn tc_257_resends_of_a_sample_are_acknowledged() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0003", 1700000900000, red())))
        .await;

    let with_other = given
        .post(DEV_1, &one(st("sample-0003", 1700000900000, mov())))
        .await;
    let with_none = given
        .post(DEV_1, &one(s("sample-0003", 1700000900000)))
        .await;

    let ack = r#"{"fixes":[],"samples":["sample-0003"]}"#;
    assert!(
        with_other.is_ack(ack) && with_none.is_ack(ack),
        "{} / {}",
        with_other.text(),
        with_none.text()
    );
}

/// TC-257
#[tokio::test]
async fn tc_257_a_resent_sample_keeps_its_first_state() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0003", 1700000900000, red())))
        .await;
    given
        .accept(DEV_1, &one(st("sample-0003", 1700000900000, mov())))
        .await;
    given
        .accept(DEV_1, &one(s("sample-0003", 1700000900000)))
        .await;

    assert_eq!(given.sample(DEV_1).await["tracking"], red());
}

/// TC-258
#[tokio::test]
async fn tc_258_a_newer_sample_without_tracking_hides_the_older_state() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0001", 1700000000000, red())))
        .await;
    given
        .accept(DEV_1, &one(s("sample-0002", 1700000060000)))
        .await;

    let sample = given.sample(DEV_1).await;

    assert_eq!(
        (sample["ts"].clone(), sample.get("tracking").cloned()),
        (json!(1700000060000_i64), None)
    );
}

/// TC-258
#[tokio::test]
async fn tc_258_the_order_inside_a_batch_does_not_carry_the_older_state() {
    let given = Given::new().await;
    given
        .accept(
            DEV_2,
            &batch(
                &[],
                &[
                    s("sample-0002", 1700000060000),
                    st("sample-0001", 1700000000000, red()),
                ],
            ),
        )
        .await;

    let sample = given.sample(DEV_2).await;

    assert_eq!(
        (sample["ts"].clone(), sample.get("tracking").cloned()),
        (json!(1700000060000_i64), None)
    );
}

/// TC-259
#[tokio::test]
async fn tc_259_devices_without_samples_have_a_null_sample() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &fixes_only(&[fix_at("fix-0001", 1700000000000)]))
        .await;

    let samples = (given.sample(DEV_1).await, given.sample(DEV_2).await);

    assert_eq!(samples, (Value::Null, Value::Null));
}

/// TC-259
#[tokio::test]
async fn tc_259_an_unknown_device_has_no_status() {
    let given = Given::new().await;

    assert_eq!(given.status(DEV_3).await.status, StatusCode::NOT_FOUND);
}

/// TC-259
#[tokio::test]
async fn tc_259_the_status_does_not_exist_on_the_device_listener() {
    let given = Given::new().await;
    given
        .accept(DEV_1, &one(st("sample-0001", 1700000000000, mov())))
        .await;

    let reply = reply(&given.device, get(&format!("/status/{DEV_1}"), &[])).await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

/// TC-275: sample bodies in the shape the locator test server captures.
#[tokio::test]
async fn tc_275_locator_shaped_samples_are_accepted() {
    let given = Given::new().await;
    let body = r#"{"samples":[
        {"id":"sample-0101","ts":1000000360000,"battery":{"level":72,"charging":false},"network":{"type":"wifi"},"tracking":{"state":"still","since":1000000300000}},
        {"id":"sample-0102","ts":1000000420000,"battery":{"level":10,"charging":false},"network":{"type":"wifi"},"tracking":{"state":"no_permission"}}
    ]}"#;

    let reply = given.post(DEV_1, body).await;

    assert!(
        reply.is_ack(r#"{"fixes":[],"samples":["sample-0101","sample-0102"]}"#),
        "{}",
        reply.text()
    );
}

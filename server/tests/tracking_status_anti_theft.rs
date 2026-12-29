//! The `anti_theft` tracking state of a sample and the fixes of the
//! high-frequency tracking (#238, part of #146), including the provider side
//! of sections 4 and 5 of
//! `docs/specifications/locator-anti-theft-tracking/contract.md`. The batch
//! goes to the device router, the reads to the panel router, both in process
//! on one temporary database. TC-016..TC-019, TC-023, TC-085..TC-088.

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};

const DEV: &str = "dev-ejemplo-1";

/// 2027-01-15 08:00:00 UTC and the three fixes after it, 30 s apart.
const P0: i64 = 1_800_000_000_000;
/// A range that holds the four fixes.
const FROM: i64 = 1_799_990_000_000;
const TO: i64 = 1_800_010_000_000;

/// The batch example of contract section 4.
const CONTRACT_BATCH: &str = r#"{
  "fixes": [{"id": "fx-0001", "lat": 10.0, "lon": 20.0, "acc": 5.0, "ts": 1800000030000, "prov": "fused"}],
  "samples": [{
    "id": "sm-0001", "ts": 1800000000000,
    "battery": {"level": 80, "charging": false},
    "network": {"type": "wifi", "signal": -60},
    "tracking": {"state": "anti_theft"}
  }]
}"#;

struct Given {
    db: Db,
    device: Router,
    panel: Router,
}

impl Given {
    async fn new() -> Self {
        let db = Db::migrated().await;
        db.cli().enrol(DEV, NAME, FP_A);
        let device = db.device_router();
        let panel = db.panel_router();
        Self { db, device, panel }
    }

    async fn post(&self, body: &str) -> Reply {
        post(&self.device, DEV, Some(FP_A), body).await
    }

    async fn accept(&self, body: &str) {
        let reply = self.post(body).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    }

    async fn status(&self) -> Reply {
        reply(&self.panel, get(&format!("/status/{DEV}"), &[])).await
    }

    async fn tracking(&self) -> Option<Value> {
        self.status().await.json()["sample"]
            .get("tracking")
            .cloned()
    }

    async fn range(&self, from: i64, to: i64) -> Reply {
        reply(&self.panel, get(&range_path(DEV, from, to), &[])).await
    }
}

/// A sample with `tracking`.
fn tracked(id: &str, ts: i64, tracking: Value) -> Value {
    json!({
        "id": id, "ts": ts,
        "battery": {"level": 55, "charging": false},
        "network": {"type": "mobile"},
        "tracking": tracking,
    })
}

fn anti_theft() -> Value {
    json!({"state": "anti_theft"})
}

/// Four fixes at the same place, `ts` 30 s apart.
fn same_place(order: [usize; 4]) -> Vec<Value> {
    order
        .into_iter()
        .map(|n| {
            json!({
                "id": format!("fx-hf-{n}"), "lat": 10.0, "lon": 20.0,
                "acc": 4.0 + n as f64, "ts": P0 + 30_000 * n as i64, "prov": "gps",
            })
        })
        .collect()
}

/// `(ts, acc, lat, lon)` of every fix of a range body, in body order.
fn fixes_of(body: &Value) -> Vec<(i64, f64, f64, f64)> {
    body["fixes"]
        .as_array()
        .map(|fixes| {
            fixes
                .iter()
                .map(|fix| {
                    (
                        fix["ts"].as_i64().unwrap_or_default(),
                        fix["acc"].as_f64().unwrap_or_default(),
                        fix["lat"].as_f64().unwrap_or_default(),
                        fix["lon"].as_f64().unwrap_or_default(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

const FOUR_IN_ORDER: [(i64, f64, f64, f64); 4] = [
    (1_800_000_000_000, 4.0, 10.0, 20.0),
    (1_800_000_030_000, 5.0, 10.0, 20.0),
    (1_800_000_060_000, 6.0, 10.0, 20.0),
    (1_800_000_090_000, 7.0, 10.0, 20.0),
];

// ---------------------------------------------------------------------------
// The state in a batch
// ---------------------------------------------------------------------------

/// TC-016
#[tokio::test]
async fn tc_016_a_sample_with_anti_theft_is_acked_and_stored() {
    let given = Given::new().await;

    let reply = given
        .post(&batch(&[], &[tracked("sm-at-1", P0, anti_theft())]))
        .await;

    assert_eq!(
        (reply.json(), given.db.sample_ids(DEV).await),
        (
            json!({"fixes": [], "samples": ["sm-at-1"]}),
            vec!["sm-at-1".to_string()]
        )
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_invalid_anti_theft_states_reject_the_whole_batch() {
    let given = Given::new().await;
    let bad = [
        json!({"state": "anti_theft", "since": 1_799_999_000_000_i64}),
        json!({"state": "stealth"}),
        json!({"state": "ANTI_THEFT"}),
    ];

    let mut statuses = Vec::new();
    for (n, tracking) in bad.into_iter().enumerate() {
        let body = batch(
            &[fix(&format!("fx-bad-{n}"))],
            &[tracked(&format!("sm-bad-{n}"), P0, tracking)],
        );
        statuses.push(given.post(&body).await.status);
    }

    assert_eq!(
        (
            statuses,
            count_all_fixes(&given.db.path).await,
            count_all_samples(&given.db.path).await
        ),
        (vec![StatusCode::BAD_REQUEST; 3], 0, 0)
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_a_resent_anti_theft_sample_is_stored_once() {
    let given = Given::new().await;
    let body = batch(&[], &[tracked("sm-at-1", P0, anti_theft())]);

    let first = given.post(&body).await.status;
    let second = given.post(&body).await.status;

    assert_eq!(
        (first, second, given.db.sample_ids(DEV).await),
        (StatusCode::OK, StatusCode::OK, vec!["sm-at-1".to_string()])
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_the_latest_anti_theft_sample_is_the_tracking_of_the_status() {
    let given = Given::new().await;
    given
        .accept(&samples_only(&[tracked(
            "sm-1",
            P0,
            json!({"state": "moving"}),
        )]))
        .await;
    given
        .accept(&samples_only(&[tracked("sm-2", P0 + 60_000, anti_theft())]))
        .await;

    assert_eq!(given.tracking().await, Some(json!({"state": "anti_theft"})));
}

/// TC-019
#[tokio::test]
async fn tc_019_a_later_sample_without_tracking_removes_it_from_the_status() {
    let given = Given::new().await;
    given
        .accept(&samples_only(&[tracked("sm-1", P0, anti_theft())]))
        .await;
    given
        .accept(&samples_only(&[json!({
            "id": "sm-2", "ts": P0 + 60_000,
            "battery": {"level": 54, "charging": false},
            "network": {"type": "mobile"},
        })]))
        .await;

    let status = given.status().await;

    assert_eq!(
        (status.status, given.tracking().await),
        (StatusCode::OK, None)
    );
}

// ---------------------------------------------------------------------------
// The fixes of the high-frequency tracking
// ---------------------------------------------------------------------------

/// TC-023
#[tokio::test]
async fn tc_023_four_fixes_at_one_place_come_back_in_order_unchanged() {
    let given = Given::new().await;
    given.accept(&fixes_only(&same_place([0, 1, 2, 3]))).await;

    let reply = given.range(FROM, TO).await;

    assert_eq!(
        (reply.status, fixes_of(&reply.json())),
        (StatusCode::OK, FOUR_IN_ORDER.to_vec())
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_another_day_has_no_fixes() {
    let given = Given::new().await;
    given.accept(&fixes_only(&same_place([0, 1, 2, 3]))).await;

    let reply = given.range(1_799_800_000_000, 1_799_886_400_000).await;

    assert_eq!(
        (reply.status, fixes_of(&reply.json())),
        (StatusCode::OK, vec![])
    );
}

/// TC-088
#[tokio::test]
async fn tc_088_unordered_fixes_without_a_sample_come_back_sorted_and_not_merged() {
    let given = Given::new().await;
    given.accept(&fixes_only(&same_place([2, 0, 3, 1]))).await;

    let reply = given.range(FROM, TO).await;

    assert_eq!(fixes_of(&reply.json()), FOUR_IN_ORDER.to_vec());
}

// ---------------------------------------------------------------------------
// Contract section 4
// ---------------------------------------------------------------------------

/// TC-085
#[tokio::test]
async fn tc_085_the_contract_batch_is_acked_with_its_ids() {
    let given = Given::new().await;

    let reply = given.post(CONTRACT_BATCH).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            json!({"fixes": ["fx-0001"], "samples": ["sm-0001"]})
        )
    );
}

/// TC-085
#[tokio::test]
async fn tc_085_the_contract_batch_stores_its_fix_and_its_sample() {
    let given = Given::new().await;
    given.accept(CONTRACT_BATCH).await;

    assert_eq!(
        (given.db.fix_ids(DEV).await, given.db.sample_ids(DEV).await),
        (vec!["fx-0001".to_string()], vec!["sm-0001".to_string()])
    );
}

/// TC-086
#[tokio::test]
async fn tc_086_anti_theft_with_since_rejects_the_contract_batch_and_stores_nothing() {
    let given = Given::new().await;
    let body = CONTRACT_BATCH.replace(
        r#""tracking": {"state": "anti_theft"}"#,
        r#""tracking": {"state": "anti_theft", "since": 1800000000000}"#,
    );
    assert_ne!(body, CONTRACT_BATCH, "the literal was replaced");

    let reply = given.post(&body).await;

    assert_eq!(
        (
            reply.status,
            given.db.fix_ids(DEV).await,
            given.db.sample_ids(DEV).await
        ),
        (StatusCode::BAD_REQUEST, vec![], vec![])
    );
}

/// TC-087
#[tokio::test]
async fn tc_087_the_panel_status_shows_the_contact_and_anti_theft_without_since() {
    let given = Given::new().await;
    given.accept(CONTRACT_BATCH).await;
    given
        .db
        .set_last_contact(DEV, Some(1_800_000_031_000))
        .await;

    let body = given.status().await.json();

    assert_eq!(
        (
            body["last_contact"].clone(),
            body["sample"]["tracking"].clone()
        ),
        (json!(1800000031000_i64), json!({"state": "anti_theft"}))
    );
}

/// TC-087
#[tokio::test]
async fn tc_087_status_and_telemetry_exist_only_on_their_listener() {
    let given = Given::new().await;

    let status_on_device = reply(
        &given.device,
        get(&format!("/status/{DEV}"), &[(HEADER, FP_A)]),
    )
    .await
    .status;
    let telemetry_on_panel = reply(
        &given.panel,
        request(
            Method::POST,
            &format!("/telemetry/{DEV}"),
            &[("content-type", "application/json"), (HEADER, FP_A)],
            CONTRACT_BATCH,
        ),
    )
    .await
    .status;
    let state_on_panel = reply(
        &given.panel,
        get(&format!("/anti-theft-status/{DEV}"), &[(HEADER, FP_A)]),
    )
    .await
    .status;

    assert_eq!(
        (status_on_device, telemetry_on_panel, state_on_panel),
        (
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND
        )
    );
}

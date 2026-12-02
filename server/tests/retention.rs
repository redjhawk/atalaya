//! Retention of fixes and samples, in process: the real routers, the real
//! purge with the clock value the test chooses, and a temporary database.
//! Data is read back only through the panel and the device API.

mod common;

use atalaya_server::Config;
use atalaya_server::retention;
use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::Value;

/// `T − 48h`.
const T_MINUS_48H: i64 = 1_767_873_600_000;
/// `T + 1h`.
const T_PLUS_1H: i64 = 1_768_050_000_000;
/// `T − 30h`.
const T_MINUS_30H: i64 = 1_767_938_400_000;
/// `T − 1h`.
const T_MINUS_1H: i64 = 1_768_042_800_000;

/// The configuration read from `vars` only.
fn config(vars: &[(&str, &str)]) -> Config {
    Config::from_lookup(|name| {
        vars.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    })
    .unwrap()
}

/// A migrated database with `dev-1` enrolled with `FP_A`.
async fn one_device() -> (Db, Router, Router) {
    let db = Db::migrated().await;
    db.cli().enrol("dev-1", NAME, FP_A);
    let (device, panel) = (db.device_router(), db.panel_router());
    (db, device, panel)
}

async fn send_batch(
    device: &Router,
    id: &str,
    fingerprint: &str,
    fixes: &[Value],
    samples: &[Value],
) {
    let reply = post(device, id, Some(fingerprint), &batch(fixes, samples)).await;
    assert_eq!(
        reply.status,
        StatusCode::OK,
        "the batch is stored: {}",
        reply.text()
    );
}

/// A purge at `now` with the retention of `config`.
async fn purge(db: &Db, now: i64, config: &Config) -> Result<retention::Purged, sqlx::Error> {
    retention::purge(&db.pool, now, config.retention).await
}

async fn status(panel: &Router, id: &str) -> Value {
    reply(panel, get(&format!("/status/{id}"), &[]))
        .await
        .json()
}

async fn latest(panel: &Router, id: &str) -> Value {
    reply(panel, get(&format!("/locations/{id}/latest"), &[]))
        .await
        .json()
}

/// The configuration with the retention pinned to the old 24-hour default.
fn pinned_24h() -> Config {
    config(&[("ATALAYA_RETENTION_HOURS", "24")])
}

/// `T − 240h` (10 days).
const T_MINUS_240H: i64 = 1_767_182_400_000;

// ---------------------------------------------------------------------------
// TC-001
// ---------------------------------------------------------------------------

/// `dev-1` with `f-old`, `f-new` (`T − 169h`, `T − 167h`) and `s-old`,
/// `s-new`, purged at `T` with the default retention.
async fn tc_001_purged() -> (Db, Router) {
    let (db, device, panel) = one_device().await;
    send_batch(
        &device,
        "dev-1",
        FP_A,
        &[
            fix_at("f-old", 1_767_438_000_000),
            fix_at("f-new", 1_767_445_200_000),
        ],
        &[
            sample_at("s-old", 1_767_438_000_000, 40),
            sample_at("s-new", 1_767_445_200_000, 80),
        ],
    )
    .await;
    purge(&db, T, &config(&[])).await.unwrap();
    (db, panel)
}

#[tokio::test]
async fn tc_001_default_retention_keeps_only_the_fix_younger_than_168_hours() {
    let (_db, panel) = tc_001_purged().await;

    assert_eq!(
        range_ts(&panel, "dev-1", T_MINUS_240H, T_PLUS_1H).await,
        Some(vec![1_767_445_200_000])
    );
}

#[tokio::test]
async fn tc_001_default_retention_keeps_the_sample_younger_than_168_hours() {
    let (_db, panel) = tc_001_purged().await;

    let sample = &status(&panel, "dev-1").await["sample"];

    assert_eq!(
        (sample["ts"].clone(), sample["battery"]["level"].clone()),
        (Value::from(1_767_445_200_000_i64), Value::from(80))
    );
}

// ---------------------------------------------------------------------------
// TC-002
// ---------------------------------------------------------------------------

/// `T − 240h` and `T + 48h`.
const WIDE: (i64, i64) = (1_767_182_400_000, 1_768_219_200_000);

async fn tc_002_purged_at_t() -> (Db, Router) {
    let (db, device, panel) = one_device().await;
    send_batch(
        &device,
        "dev-1",
        FP_A,
        &[
            fix_at("f-edge", 1_767_441_600_000),
            fix_at("f-future", 1_768_053_600_000),
        ],
        &[sample_at("s-edge", 1_767_441_600_000, 50)],
    )
    .await;
    purge(&db, T, &config(&[])).await.unwrap();
    (db, panel)
}

#[tokio::test]
async fn tc_002_a_fix_aged_exactly_168_hours_and_a_future_fix_are_kept_by_default() {
    let (_db, panel) = tc_002_purged_at_t().await;

    assert_eq!(
        range_ts(&panel, "dev-1", WIDE.0, WIDE.1).await,
        Some(vec![1_767_441_600_000, 1_768_053_600_000])
    );
}

#[tokio::test]
async fn tc_002_a_sample_aged_exactly_168_hours_is_kept_by_default() {
    let (_db, panel) = tc_002_purged_at_t().await;

    assert_eq!(
        status(&panel, "dev-1").await["sample"]["ts"],
        Value::from(1_767_441_600_000_i64)
    );
}

#[tokio::test]
async fn tc_002_a_later_purge_deletes_the_future_fix_once_it_has_aged() {
    let (db, panel) = tc_002_purged_at_t().await;

    // T + 170h1m: f-future is then 168h1m old.
    purge(&db, 1_768_658_460_000, &config(&[])).await.unwrap();

    assert_eq!(
        range_ts(&panel, "dev-1", WIDE.0, WIDE.1).await,
        Some(vec![])
    );
}

// ---------------------------------------------------------------------------
// TC-021
// ---------------------------------------------------------------------------

/// `T − 144h` (6 days) and `T − 192h` (8 days).
const T_MINUS_144H: i64 = 1_767_528_000_000;
const T_MINUS_192H: i64 = 1_767_355_200_000;

/// `dev-1` with a 6-day and an 8-day fix and a 6-day sample, `dev-2` with an
/// 8-day sample only, purged at `T` with the default retention.
async fn tc_021_purged() -> (Db, Router) {
    let (db, device, panel) = one_device().await;
    db.cli().enrol("dev-2", NAME, FP_B);
    send_batch(
        &device,
        "dev-1",
        FP_A,
        &[fix_at("f-6d", T_MINUS_144H), fix_at("f-8d", T_MINUS_192H)],
        &[sample_at("s-6d", T_MINUS_144H, 60)],
    )
    .await;
    send_batch(
        &device,
        "dev-2",
        FP_B,
        &[],
        &[sample_at("s-8d", T_MINUS_192H, 30)],
    )
    .await;
    purge(&db, T, &config(&[])).await.unwrap();
    (db, panel)
}

#[tokio::test]
async fn tc_021_by_default_a_6_day_old_fix_stays_and_an_8_day_old_fix_goes() {
    let (_db, panel) = tc_021_purged().await;

    assert_eq!(
        range_ts(&panel, "dev-1", T_MINUS_240H, T_PLUS_1H).await,
        Some(vec![1_767_528_000_000])
    );
}

#[tokio::test]
async fn tc_021_by_default_a_6_day_old_sample_stays() {
    let (_db, panel) = tc_021_purged().await;

    let sample = &status(&panel, "dev-1").await["sample"];

    assert_eq!(
        (sample["ts"].clone(), sample["battery"]["level"].clone()),
        (Value::from(1_767_528_000_000_i64), Value::from(60))
    );
}

#[tokio::test]
async fn tc_021_by_default_an_8_day_old_sample_goes() {
    let (_db, panel) = tc_021_purged().await;

    assert_eq!(status(&panel, "dev-2").await["sample"], Value::Null);
}

// ---------------------------------------------------------------------------
// TC-022
// ---------------------------------------------------------------------------

async fn tc_022_purged() -> (Db, Router) {
    let (db, device, panel) = one_device().await;
    send_batch(
        &device,
        "dev-1",
        FP_A,
        &[
            fix_at("f-old", 1_767_959_940_000),
            fix_at("f-new", 1_767_960_060_000),
        ],
        &[
            sample_at("s-old", 1_767_959_940_000, 40),
            sample_at("s-new", 1_767_960_060_000, 80),
        ],
    )
    .await;
    purge(&db, T, &pinned_24h()).await.unwrap();
    (db, panel)
}

#[tokio::test]
async fn tc_022_a_retention_of_24_hours_keeps_only_the_fix_younger_than_24_hours() {
    let (_db, panel) = tc_022_purged().await;

    assert_eq!(
        range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
        Some(vec![1_767_960_060_000])
    );
}

#[tokio::test]
async fn tc_022_a_retention_of_24_hours_keeps_the_sample_younger_than_24_hours() {
    let (_db, panel) = tc_022_purged().await;

    let sample = &status(&panel, "dev-1").await["sample"];

    assert_eq!(
        (sample["ts"].clone(), sample["battery"]["level"].clone()),
        (Value::from(1_767_960_060_000_i64), Value::from(80))
    );
}

// ---------------------------------------------------------------------------
// TC-003
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tc_003_the_purge_covers_every_device_revoked_ones_included() {
    let (db, device, panel) = one_device().await;
    db.cli().enrol("dev-2", NAME, FP_B);
    for (id, fingerprint) in [("dev-1", FP_A), ("dev-2", FP_B)] {
        send_batch(
            &device,
            id,
            fingerprint,
            &[fix_at("f-old", T_MINUS_30H), fix_at("f-new", T_MINUS_1H)],
            &[],
        )
        .await;
    }
    db.cli().revoke("dev-2");

    purge(&db, T, &pinned_24h()).await.unwrap();

    assert_eq!(
        (
            range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
            range_ts(&panel, "dev-2", T_MINUS_48H, T_PLUS_1H).await,
        ),
        (Some(vec![T_MINUS_1H]), Some(vec![T_MINUS_1H]))
    );
}

// ---------------------------------------------------------------------------
// TC-004
// ---------------------------------------------------------------------------

/// What the panel and the device API answered before the purge.
struct Before {
    last_contact: Value,
    refresh_id: i64,
    ack_ok: Reply,
    ack_error: Reply,
}

/// `dev-1` whose only fix and sample are `T − 30h` old, with one command in
/// each state (ids 1 pending, 2 sent, 3 ok, 4 error), purged at `T`.
async fn tc_004_purged() -> (Db, Router, Router, Before) {
    let (db, device, panel) = one_device().await;
    send_batch(
        &device,
        "dev-1",
        FP_A,
        &[fix_at("f-old", T_MINUS_30H)],
        &[sample_at("s-old", T_MINUS_30H, 40)],
    )
    .await;
    for (id, state) in [(1, "pending"), (2, "sent"), (3, "ok"), (4, "error")] {
        seed_command(&db.path, id, "dev-1", state, 1_768_000_000_000 + id).await;
    }
    let before = Before {
        last_contact: status(&panel, "dev-1").await["last_contact"].clone(),
        refresh_id: command_id(&refresh(&panel, "dev-1").await),
        ack_ok: ack(&device, "dev-1", FP_A, 3, "ok").await,
        ack_error: ack(&device, "dev-1", FP_A, 4, "error").await,
    };
    purge(&db, T, &pinned_24h()).await.unwrap();
    (db, device, panel, before)
}

#[tokio::test]
async fn tc_004_the_status_keeps_the_last_contact_and_has_no_sample() {
    let (_db, _device, panel, before) = tc_004_purged().await;

    let after = status(&panel, "dev-1").await;

    assert_eq!(
        after,
        serde_json::json!({ "last_contact": before.last_contact, "sample": null })
    );
}

#[tokio::test]
async fn tc_004_the_device_is_left_without_fixes() {
    let (_db, _device, panel, _before) = tc_004_purged().await;

    assert_eq!(
        (
            latest(&panel, "dev-1").await,
            range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
        ),
        (json(r#"{"fix":null}"#), Some(vec![]))
    );
}

#[tokio::test]
async fn tc_004_every_command_is_kept_in_its_state() {
    let (_db, device, panel, before) = tc_004_purged().await;

    let after = (
        command_id(&refresh(&panel, "dev-1").await),
        ack(&device, "dev-1", FP_A, 3, "ok").await,
        ack(&device, "dev-1", FP_A, 4, "error").await,
        ids(&query(&device, "dev-1", FP_A).await),
    );

    assert_eq!(
        after,
        (before.refresh_id, before.ack_ok, before.ack_error, vec![1])
    );
}

#[tokio::test]
async fn tc_004_the_enrolment_is_kept() {
    let (_db, device, _panel, _before) = tc_004_purged().await;

    let reply = post(
        &device,
        "dev-1",
        Some(FP_A),
        &fixes_only(&[fix_at("f-new", T_MINUS_1H)]),
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK);
}

// ---------------------------------------------------------------------------
// TC-005
// ---------------------------------------------------------------------------

/// The answers of the panel queries for `id`.
async fn panel_answers(panel: &Router, id: &str) -> Vec<(StatusCode, String)> {
    let paths = [
        range_path(id, T_MINUS_48H, T_PLUS_1H),
        format!("/locations/{id}/latest"),
        format!("/status/{id}"),
    ];
    let mut answers = Vec::new();
    for path in paths {
        let reply = reply(panel, get(&path, &[])).await;
        answers.push((reply.status, reply.text()));
    }
    answers
}

#[tokio::test]
async fn tc_005_purging_an_empty_database_twice_succeeds() {
    let db = Db::migrated().await;

    let results = (
        purge(&db, T, &config(&[])).await.is_ok(),
        purge(&db, T, &config(&[])).await.is_ok(),
    );

    assert_eq!(results, (true, true));
}

#[tokio::test]
async fn tc_005_purging_an_empty_database_changes_no_answer() {
    let db = Db::migrated().await;
    let panel = db.panel_router();
    let before = panel_answers(&panel, "dev-1").await;

    purge(&db, T, &config(&[])).await.unwrap();
    purge(&db, T, &config(&[])).await.unwrap();

    assert_eq!(panel_answers(&panel, "dev-1").await, before);
}

#[tokio::test]
async fn tc_005_purging_when_nothing_is_old_changes_no_answer() {
    let (db, device, panel) = one_device().await;
    send_batch(
        &device,
        "dev-1",
        FP_A,
        &[fix_at("f-1", T_MINUS_1H)],
        &[sample_at("s-1", T_MINUS_1H, 60)],
    )
    .await;
    let before = panel_answers(&panel, "dev-1").await;

    purge(&db, T, &config(&[])).await.unwrap();
    purge(&db, T, &config(&[])).await.unwrap();

    assert_eq!(panel_answers(&panel, "dev-1").await, before);
}

// ---------------------------------------------------------------------------
// TC-012
// ---------------------------------------------------------------------------

/// `T − 4h`.
const T_MINUS_4H: i64 = 1_768_032_000_000;

async fn tc_012_purged() -> (Db, Router) {
    let (db, device, panel) = one_device().await;
    send_batch(
        &device,
        "dev-1",
        FP_A,
        &[
            fix_at("f-old", 1_768_039_140_000),
            fix_at("f-new", 1_768_039_260_000),
        ],
        &[
            sample_at("s-old", 1_768_039_140_000, 40),
            sample_at("s-new", 1_768_039_260_000, 80),
        ],
    )
    .await;
    let two_hours = config(&[("ATALAYA_RETENTION_HOURS", "2")]);
    purge(&db, T, &two_hours).await.unwrap();
    (db, panel)
}

#[tokio::test]
async fn tc_012_a_retention_of_2_hours_keeps_only_the_younger_fix() {
    let (_db, panel) = tc_012_purged().await;

    assert_eq!(
        range_ts(&panel, "dev-1", T_MINUS_4H, T_PLUS_1H).await,
        Some(vec![1_768_039_260_000])
    );
}

#[tokio::test]
async fn tc_012_a_retention_of_2_hours_keeps_only_the_younger_sample() {
    let (_db, panel) = tc_012_purged().await;

    assert_eq!(
        status(&panel, "dev-1").await["sample"]["ts"],
        Value::from(1_768_039_260_000_i64)
    );
}

// ---------------------------------------------------------------------------
// TC-018
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tc_018_no_purge_route_exists_on_either_listener() {
    let db = Db::migrated().await;
    let routers = [("device", db.device_router()), ("panel", db.panel_router())];
    let mut found = Vec::new();
    for (listener, router) in &routers {
        for path in ["/purge", "/retention", "/purge/dev-1", "/admin/purge"] {
            for method in [Method::GET, Method::POST, Method::DELETE] {
                let status = reply(router, request(method.clone(), path, &[], ""))
                    .await
                    .status;
                if status != StatusCode::NOT_FOUND {
                    found.push(format!("{listener} {method} {path}: {status}"));
                }
            }
        }
    }

    assert_eq!(found, Vec::<String>::new());
}

// ---------------------------------------------------------------------------
// TC-019
// ---------------------------------------------------------------------------

/// The ack of `{"fixes":[f-old]}`.
const F_OLD_ACK: &str = r#"{"fixes":["f-old"],"samples":[]}"#;

fn old_batch() -> String {
    fixes_only(&[fix_at("f-old", T_MINUS_30H)])
}

#[tokio::test]
async fn tc_019_a_fix_older_than_the_retention_is_accepted_and_stored() {
    let (_db, device, panel) = one_device().await;

    let reply = post(&device, "dev-1", Some(FP_A), &old_batch()).await;

    assert_eq!(
        (
            reply.is_ack(F_OLD_ACK),
            range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
        ),
        (true, Some(vec![T_MINUS_30H]))
    );
}

#[tokio::test]
async fn tc_019_a_resend_before_the_purge_is_acknowledged_and_stored_once() {
    let (_db, device, panel) = one_device().await;
    post(&device, "dev-1", Some(FP_A), &old_batch()).await;

    let reply = post(&device, "dev-1", Some(FP_A), &old_batch()).await;

    assert_eq!(
        (
            reply.is_ack(F_OLD_ACK),
            range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
        ),
        (true, Some(vec![T_MINUS_30H]))
    );
}

#[tokio::test]
async fn tc_019_the_purge_deletes_the_re_sent_old_fix() {
    let (db, device, panel) = one_device().await;
    post(&device, "dev-1", Some(FP_A), &old_batch()).await;
    post(&device, "dev-1", Some(FP_A), &old_batch()).await;

    purge(&db, T, &pinned_24h()).await.unwrap();

    assert_eq!(
        range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
        Some(vec![])
    );
}

#[tokio::test]
async fn tc_019_a_resend_after_the_purge_is_stored_again_once() {
    let (db, device, panel) = one_device().await;
    post(&device, "dev-1", Some(FP_A), &old_batch()).await;
    purge(&db, T, &pinned_24h()).await.unwrap();

    let reply = post(&device, "dev-1", Some(FP_A), &old_batch()).await;

    assert_eq!(
        (
            reply.is_ack(F_OLD_ACK),
            range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
        ),
        (true, Some(vec![T_MINUS_30H]))
    );
}

#[tokio::test]
async fn tc_019_the_next_purge_deletes_the_fix_stored_again() {
    let (db, device, panel) = one_device().await;
    post(&device, "dev-1", Some(FP_A), &old_batch()).await;
    purge(&db, T, &pinned_24h()).await.unwrap();
    post(&device, "dev-1", Some(FP_A), &old_batch()).await;

    purge(&db, T + M, &pinned_24h()).await.unwrap();

    assert_eq!(
        range_ts(&panel, "dev-1", T_MINUS_48H, T_PLUS_1H).await,
        Some(vec![])
    );
}

//! Accepted batches and resends on `POST /telemetry/{device}`: what is stored,
//! what the device is told, and that a client id is never stored twice.

mod common;

use atalaya_server::{device_router, open_database};
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

/// TC-042
#[tokio::test]
async fn tc_042_a_batch_of_three_fixes_and_two_samples_is_stored_and_acknowledged_in_order() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    db.cli().enrol("phone-2", "Otro", FP_B);

    let t0 = now_ms();
    let reply = post(&db.device_router(), "phone-1", Some(FP_A), BATCH_3_2).await;
    let t1 = now_ms();

    assert_eq!(reply.status, StatusCode::OK);
    assert!(
        reply
            .content_type
            .as_deref()
            .is_some_and(|value| value.starts_with("application/json")),
        "{reply:?}"
    );
    assert_eq!(reply.json(), json(R_3_2));
    let last_contact = db.last_contact("phone-1").await.unwrap_or_default();
    assert!(
        (t0..=t1).contains(&last_contact),
        "last contact {last_contact} not in [{t0}, {t1}]"
    );
    assert_eq!(
        db.fixes("phone-1").await,
        vec![
            FixRow {
                client_id: Some("fix-a".into()),
                lat: -33.5,
                lon: 151.0,
                acc: 0.0,
                ts: 1_700_000_002_000,
                prov: "network".into(),
                received_at: last_contact,
            },
            FixRow {
                client_id: Some("fix-b".into()),
                lat: 40.0,
                lon: -3.0,
                acc: 12.5,
                ts: 1_700_000_003_000,
                prov: "fused".into(),
                received_at: last_contact,
            },
            FixRow {
                client_id: Some("fix-c".into()),
                lat: 10.5,
                lon: 20.25,
                acc: 3.0,
                ts: 1_700_000_001_000,
                prov: "gps".into(),
                received_at: last_contact,
            },
        ]
    );
    assert_eq!(
        db.samples("phone-1").await,
        vec![
            SampleRow {
                client_id: "s-1".into(),
                ts: 1_700_000_005_000,
                battery_level: 0,
                charging: false,
                network_type: "none".into(),
                signal: None,
                received_at: last_contact,
            },
            SampleRow {
                client_id: "s-2".into(),
                ts: 1_700_000_004_000,
                battery_level: 100,
                charging: true,
                network_type: "wifi".into(),
                signal: Some(-60),
                received_at: last_contact,
            },
        ]
    );
    assert!(db.fixes("phone-2").await.is_empty());
    assert!(db.samples("phone-2").await.is_empty());
    assert_eq!(db.last_contact("phone-2").await, None);
}

/// TC-043
#[tokio::test]
async fn tc_043_an_absent_or_empty_list_is_acknowledged_as_empty() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();

    let only_samples = post(&router, "phone-1", Some(FP_A), &samples_only(&[json(S1)])).await;
    let empty_samples = post(&router, "phone-1", Some(FP_A), &batch(&[json(F2)], &[])).await;

    assert!(
        only_samples.is_ack(r#"{"fixes":[],"samples":["s-1"]}"#),
        "{only_samples:?}"
    );
    assert!(
        empty_samples.is_ack(r#"{"fixes":["fix-0002"],"samples":[]}"#),
        "{empty_samples:?}"
    );
    assert_eq!(db.fix_ids("phone-1").await, ["fix-0002"]);
    let samples: Vec<_> = db
        .samples("phone-1")
        .await
        .into_iter()
        .map(|s| (s.client_id, s.battery_level, s.network_type, s.signal))
        .collect();
    assert_eq!(
        samples,
        vec![("s-1".to_string(), 72, "mobile".to_string(), Some(-90))]
    );
}

/// TC-044
#[tokio::test]
async fn tc_044_signal_bounds_and_the_optional_signal_of_each_network_type_are_accepted() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let samples = [
        set(
            sample("m-1"),
            "network",
            json!({"type":"wifi","signal":-150}),
        ),
        set(
            sample("m-2"),
            "network",
            json!({"type":"mobile","signal":0}),
        ),
        set(sample("m-3"), "network", json!({"type":"wifi"})),
        set(sample("m-4"), "network", json!({"type":"mobile"})),
        set(sample("m-5"), "network", json!({"type":"none"})),
        set(
            sample("m-6"),
            "battery",
            json!({"level":50,"charging":true}),
        ),
    ];

    let reply = post(
        &db.device_router(),
        "phone-1",
        Some(FP_A),
        &samples_only(&samples),
    )
    .await;

    assert!(
        reply.is_ack(r#"{"fixes":[],"samples":["m-1","m-2","m-3","m-4","m-5","m-6"]}"#),
        "{reply:?}"
    );
    let stored: Vec<_> = db
        .samples("phone-1")
        .await
        .into_iter()
        .map(|s| (s.client_id, s.network_type, s.signal))
        .collect();
    assert_eq!(
        stored,
        vec![
            ("m-1".to_string(), "wifi".to_string(), Some(-150)),
            ("m-2".to_string(), "mobile".to_string(), Some(0)),
            ("m-3".to_string(), "wifi".to_string(), None),
            ("m-4".to_string(), "mobile".to_string(), None),
            ("m-5".to_string(), "none".to_string(), None),
            ("m-6".to_string(), "mobile".to_string(), Some(-90)),
        ]
    );
    let m6 = db.sample("phone-1", "m-6").await.unwrap();
    assert_eq!((m6.battery_level, m6.charging), (50, true));
}

/// TC-045
#[tokio::test]
async fn tc_045_a_batch_with_500_fixes_and_500_samples_is_accepted() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let fix_ids: Vec<String> = (0..500).map(|i| format!("f-{i:03}")).collect();
    let sample_ids: Vec<String> = (0..500).map(|i| format!("s-{i:03}")).collect();
    let fixes: Vec<Value> = fix_ids.iter().map(|id| fix(id)).collect();
    let samples: Vec<Value> = sample_ids.iter().map(|id| sample(id)).collect();

    let reply = post(
        &db.device_router(),
        "phone-1",
        Some(FP_A),
        &batch(&fixes, &samples),
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    assert_eq!(
        reply.json(),
        json!({ "fixes": fix_ids, "samples": sample_ids })
    );
    assert_eq!(db.fix_ids("phone-1").await, fix_ids);
    assert_eq!(db.sample_ids("phone-1").await, sample_ids);
}

/// TC-046
#[tokio::test]
async fn tc_046_the_same_id_in_both_lists_and_on_two_devices_is_stored_every_time() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    db.cli().enrol("phone-2", "Otro", FP_B);
    let router = db.device_router();

    let first = post(
        &router,
        "phone-1",
        Some(FP_A),
        &batch(&[set(fix("dup-1"), "lat", json!(10.5))], &[sample("dup-1")]),
    )
    .await;
    let second = post(
        &router,
        "phone-2",
        Some(FP_B),
        &fixes_only(&[set(fix("dup-1"), "lat", json!(20.25))]),
    )
    .await;

    assert!(
        first.is_ack(r#"{"fixes":["dup-1"],"samples":["dup-1"]}"#),
        "{first:?}"
    );
    assert!(
        second.is_ack(r#"{"fixes":["dup-1"],"samples":[]}"#),
        "{second:?}"
    );
    let phone_1: Vec<f64> = db.fixes("phone-1").await.iter().map(|f| f.lat).collect();
    let phone_2: Vec<f64> = db.fixes("phone-2").await.iter().map(|f| f.lat).collect();
    assert_eq!((phone_1, phone_2), (vec![10.5], vec![20.25]));
    assert_eq!(db.sample_ids("phone-1").await, ["dup-1"]);
}

/// TC-047
#[tokio::test]
async fn tc_047_ids_that_differ_only_in_case_are_different_items() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();

    let first = post(
        &router,
        "phone-1",
        Some(FP_A),
        &batch(
            &[fix("fix-a"), fix("FIX-A")],
            &[sample("s-a"), sample("S-A")],
        ),
    )
    .await;
    let second = post(&router, "phone-1", Some(FP_A), &fixes_only(&[fix("Fix-A")])).await;

    assert!(
        first.is_ack(r#"{"fixes":["fix-a","FIX-A"],"samples":["s-a","S-A"]}"#),
        "{first:?}"
    );
    assert!(
        second.is_ack(r#"{"fixes":["Fix-A"],"samples":[]}"#),
        "{second:?}"
    );
    assert_eq!(db.fix_ids("phone-1").await, ["FIX-A", "Fix-A", "fix-a"]);
    assert_eq!(db.sample_ids("phone-1").await, ["S-A", "s-a"]);
}

/// TC-048
#[tokio::test]
async fn tc_048_ids_of_every_allowed_length_and_character_class_are_accepted() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let longest = "z".repeat(64);
    let ids = ["a", "_", "-", "A_b-9", longest.as_str()];
    let fixes: Vec<Value> = ids.iter().map(|id| fix(id)).collect();

    let reply = post(
        &db.device_router(),
        "phone-1",
        Some(FP_A),
        &fixes_only(&fixes),
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    assert_eq!(reply.json(), json!({ "fixes": ids, "samples": [] }));
    let mut sorted = ids.map(str::to_string).to_vec();
    sorted.sort();
    assert_eq!(db.fix_ids("phone-1").await, sorted);
}

/// `phone-1` enrolled with `FP_A` and `BATCH_3_2` accepted; returns the
/// response body and the last contact.
async fn with_batch_3_2_accepted(db: &Db) -> (Vec<u8>, i64) {
    db.cli().enrol("phone-1", NAME, FP_A);
    let reply = post(&db.device_router(), "phone-1", Some(FP_A), BATCH_3_2).await;
    assert_eq!(reply.status, StatusCode::OK, "BATCH_3_2 is accepted");
    let last_contact = db.last_contact("phone-1").await.expect("a last contact");
    (reply.body, last_contact)
}

/// TC-049
#[tokio::test]
async fn tc_049_a_batch_with_known_and_new_ids_stores_only_the_new_ones_and_lists_all() {
    let db = Db::migrated().await;
    let (_, l1) = with_batch_3_2_accepted(&db).await;
    let body = batch(
        &[
            item_of_batch_3_2("fixes", "fix-a"),
            set(fix("fix-new"), "lat", json!(1.5)),
            item_of_batch_3_2("fixes", "fix-c"),
        ],
        &[item_of_batch_3_2("samples", "s-1")],
    );
    until_past(l1, 5).await;

    let t0 = now_ms();
    let reply = post(&db.device_router(), "phone-1", Some(FP_A), &body).await;
    let t1 = now_ms();

    assert!(
        reply.is_ack(r#"{"fixes":["fix-a","fix-new","fix-c"],"samples":["s-1"]}"#),
        "{reply:?}"
    );
    assert_eq!(
        db.fix_ids("phone-1").await,
        ["fix-a", "fix-b", "fix-c", "fix-new"]
    );
    assert_eq!(db.sample_ids("phone-1").await, ["s-1", "s-2"]);
    let new = db.fix("phone-1", "fix-new").await.unwrap();
    assert_eq!(new.lat, 1.5);
    assert!(
        (t0..=t1).contains(&new.received_at),
        "received_at {} not in [{t0}, {t1}]",
        new.received_at
    );
    assert_eq!(
        db.fix("phone-1", "fix-a").await.unwrap().received_at,
        l1,
        "a known fix keeps its first reception time"
    );
}

/// TC-050
#[tokio::test]
async fn tc_050_a_known_id_with_other_values_keeps_the_first_values_but_is_still_validated() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    let accepted = post(
        &router,
        "phone-1",
        Some(FP_A),
        &batch(&[json(F1)], &[json(S1)]),
    )
    .await;
    assert_eq!(
        accepted.status,
        StatusCode::OK,
        "the first batch is accepted"
    );
    let l1 = db.last_contact("phone-1").await.unwrap();

    let other_values = post(
        &router,
        "phone-1",
        Some(FP_A),
        &batch(
            &[set(json(F1), "lat", json!(41.5))],
            &[set(json(S1), "battery.level", json!(10))],
        ),
    )
    .await;
    let invalid_value = post(
        &router,
        "phone-1",
        Some(FP_A),
        &fixes_only(&[set(json(F1), "lat", json!(91))]),
    )
    .await;

    assert!(
        other_values.is_ack(r#"{"fixes":["fix-0001"],"samples":["s-1"]}"#),
        "{other_values:?}"
    );
    let fix = db.fix("phone-1", "fix-0001").await.unwrap();
    assert_eq!((fix.lat, fix.received_at), (40.0, l1));
    assert_eq!(db.sample("phone-1", "s-1").await.unwrap().battery_level, 72);
    assert!(
        invalid_value.is_rejection_naming("fixes[0].lat"),
        "{invalid_value:?}"
    );
}

/// TC-051
#[tokio::test]
async fn tc_051_a_known_id_is_still_recognised_after_the_fingerprint_is_replaced() {
    let db = Db::migrated().await;
    with_batch_3_2_accepted(&db).await;
    db.cli()
        .expect_success(&["device", "set-fingerprint", "phone-1", FP_B]);

    let reply = post(&db.device_router(), "phone-1", Some(FP_B), BATCH_3_2).await;

    assert!(reply.is_ack(R_3_2), "{reply:?}");
    assert_eq!(db.fix_ids("phone-1").await, ["fix-a", "fix-b", "fix-c"]);
    assert_eq!(db.sample_ids("phone-1").await, ["s-1", "s-2"]);
}

/// TC-052
#[tokio::test]
async fn tc_052_a_known_id_is_still_recognised_after_the_database_is_reopened() {
    let db = Db::migrated().await;
    let (b1, _) = with_batch_3_2_accepted(&db).await;
    db.pool.close().await;

    let reopened = open_database(&db.path).await.unwrap();
    let router = device_router(reopened.clone(), default_header());
    let reply = post(&router, "phone-1", Some(FP_A), BATCH_3_2).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.body, b1, "the bodies are byte-identical");
    assert_eq!(db.fix_ids("phone-1").await, ["fix-a", "fix-b", "fix-c"]);
    assert_eq!(db.sample_ids("phone-1").await, ["s-1", "s-2"]);
    reopened.close().await;
}

/// TC-053
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_053_concurrent_identical_resends_store_each_item_once() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();

    let handles: Vec<_> = (0..10)
        .map(|_| {
            let router = router.clone();
            tokio::spawn(async move { post(&router, "phone-1", Some(FP_A), BATCH_3_2).await })
        })
        .collect();
    let mut wrong = Vec::new();
    for handle in handles {
        let reply = handle.await.unwrap();
        if !reply.is_ack(R_3_2) {
            wrong.push(reply);
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.fix_ids("phone-1").await, ["fix-a", "fix-b", "fix-c"]);
    assert_eq!(db.sample_ids("phone-1").await, ["s-1", "s-2"]);
}

/// TC-054
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_054_concurrent_overlapping_batches_store_each_id_once() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    let pairs = [["fix-x", "fix-y"], ["fix-y", "fix-z"]];

    let handles: Vec<_> = (0..10)
        .map(|i| {
            let router = router.clone();
            let ids = pairs[i % 2];
            tokio::spawn(async move {
                let body = fixes_only(&[fix(ids[0]), fix(ids[1])]);
                (ids, post(&router, "phone-1", Some(FP_A), &body).await)
            })
        })
        .collect();
    let mut wrong = Vec::new();
    for handle in handles {
        let (ids, reply) = handle.await.unwrap();
        if !(reply.status == StatusCode::OK
            && reply.json() == json!({ "fixes": ids, "samples": [] }))
        {
            wrong.push((ids, reply));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.fix_ids("phone-1").await, ["fix-x", "fix-y", "fix-z"]);
}

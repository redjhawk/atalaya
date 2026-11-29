//! `POST /telemetry/{device}` on the device router: identity by the forwarded
//! fingerprint, batch validation and storage, against a temporary database on
//! which devices are enrolled with the CLI binary.

mod common;

use atalaya_server::{Config, device_router};
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};

/// The fixes of `BATCH_3_2` as stored, with every reception time `received`.
fn fixes_of_batch_3_2(received: i64) -> Vec<FixRow> {
    vec![
        FixRow {
            client_id: Some("fix-a".into()),
            lat: -33.5,
            lon: 151.0,
            acc: 0.0,
            ts: 1_700_000_002_000,
            prov: "network".into(),
            received_at: received,
        },
        FixRow {
            client_id: Some("fix-b".into()),
            lat: 40.0,
            lon: -3.0,
            acc: 12.5,
            ts: 1_700_000_003_000,
            prov: "fused".into(),
            received_at: received,
        },
        FixRow {
            client_id: Some("fix-c".into()),
            lat: 10.5,
            lon: 20.25,
            acc: 3.0,
            ts: 1_700_000_001_000,
            prov: "gps".into(),
            received_at: received,
        },
    ]
}

/// The samples of `BATCH_3_2` as stored, with every reception time
/// `received`.
fn samples_of_batch_3_2(received: i64) -> Vec<SampleRow> {
    vec![
        SampleRow {
            client_id: "s-1".into(),
            ts: 1_700_000_005_000,
            battery_level: 0,
            charging: false,
            network_type: "none".into(),
            signal: None,
            received_at: received,
        },
        SampleRow {
            client_id: "s-2".into(),
            ts: 1_700_000_004_000,
            battery_level: 100,
            charging: true,
            network_type: "wifi".into(),
            signal: Some(-60),
            received_at: received,
        },
    ]
}

/// TC-027
#[tokio::test]
async fn tc_027_an_accepted_batch_is_stored_for_its_device_with_the_reception_time() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    db.cli().enrol("phone-2", "Otro", FP_B);

    let t0 = now_ms();
    let reply = post(&db.device_router(), "phone-1", Some(FP_A), VALID).await;
    let t1 = now_ms();

    assert!(
        reply.is_ack(r#"{"fixes":["fix-0001"],"samples":[]}"#),
        "{reply:?}"
    );
    let fixes = db.fixes("phone-1").await;
    let stored: Vec<_> = fixes
        .iter()
        .map(|f| {
            (
                f.client_id.as_deref(),
                f.lat,
                f.lon,
                f.acc,
                f.ts,
                f.prov.as_str(),
            )
        })
        .collect();
    assert_eq!(
        stored,
        vec![(
            Some("fix-0001"),
            40.0,
            -3.0,
            12.5,
            1_700_000_000_000,
            "fused"
        )]
    );
    assert!(
        (t0..=t1).contains(&fixes[0].received_at),
        "received_at {} not in [{t0}, {t1}]",
        fixes[0].received_at
    );
    assert!(db.samples("phone-1").await.is_empty());
    let last_contact = db.last_contact("phone-1").await.unwrap_or_default();
    assert!(
        (t0..=t1).contains(&last_contact),
        "last contact {last_contact} not in [{t0}, {t1}]"
    );
    assert!(db.fixes("phone-2").await.is_empty());
    assert!(db.samples("phone-2").await.is_empty());
    assert_eq!(db.last_contact("phone-2").await, None);
}

/// TC-028
#[tokio::test]
async fn tc_028_fixes_at_the_bounds_are_accepted() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let body = r#"{"fixes":[
        {"id":"b-1","lat":-90,"lon":-180,"acc":0,"ts":1,"prov":"gps"},
        {"id":"b-2","lat":90,"lon":180,"acc":0.0,"ts":1700000000000,"prov":"network"},
        {"id":"b-3","lat":0,"lon":0,"acc":5,"ts":1700000000001,"prov":"fused"},
        {"id":"b-4","lat":40,"lon":-3,"acc":12.5,"ts":1700000000000,"prov":"fused"}
    ]}"#;

    let reply = post(&db.device_router(), "phone-1", Some(FP_A), body).await;

    assert!(
        reply.is_ack(r#"{"fixes":["b-1","b-2","b-3","b-4"],"samples":[]}"#),
        "{reply:?}"
    );
    assert_eq!(db.fix_ids("phone-1").await, ["b-1", "b-2", "b-3", "b-4"]);
    let south = db.fix("phone-1", "b-1").await.unwrap();
    assert_eq!(
        (
            south.lat,
            south.lon,
            south.acc,
            south.ts,
            south.prov.as_str()
        ),
        (-90.0, -180.0, 0.0, 1, "gps")
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_unknown_fields_at_every_level_are_ignored_and_the_ssid_is_not_stored() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let body = r#"{
        "location":{"lat":1},
        "wifi_scan":[1,2],
        "fixes":[{"id":"fix-0001","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused","alt":650,"speed":"x"}],
        "samples":[{"id":"s-1","ts":1700000000000,"battery":{"level":72,"charging":false},"network":{"type":"wifi","signal":-60,"ssid":"EjemploWifi"},"screen":"on"}]
    }"#;

    let reply = post(&db.device_router(), "phone-1", Some(FP_A), body).await;

    assert!(
        reply.is_ack(r#"{"fixes":["fix-0001"],"samples":["s-1"]}"#),
        "{reply:?}"
    );
    let lats: Vec<f64> = db.fixes("phone-1").await.iter().map(|f| f.lat).collect();
    assert_eq!(lats, vec![40.0]);
    let networks: Vec<_> = db
        .samples("phone-1")
        .await
        .into_iter()
        .map(|s| (s.network_type, s.signal))
        .collect();
    assert_eq!(networks, vec![("wifi".to_string(), Some(-60))]);
    let mut files = vec![db.path.clone()];
    files.push(db.path.with_file_name("atalaya.db-wal"));
    for file in files {
        let bytes = std::fs::read(&file).unwrap_or_default();
        assert!(
            !bytes.windows(11).any(|window| window == b"EjemploWifi"),
            "{} holds the SSID",
            file.display()
        );
    }
}

/// TC-030
#[tokio::test]
async fn tc_030_an_identical_resend_gets_the_same_body_stores_nothing_and_moves_the_last_contact() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    let first = post(&router, "phone-1", Some(FP_A), BATCH_3_2).await;
    assert_eq!(first.status, StatusCode::OK, "the batch is accepted");
    let l1 = db.last_contact("phone-1").await.unwrap();
    until_past(l1, 5).await;

    let t0 = now_ms();
    let reply = post(&router, "phone-1", Some(FP_A), BATCH_3_2).await;
    let t1 = now_ms();

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.body, first.body, "the bodies are byte-identical");
    assert_eq!(reply.json(), json(R_3_2));
    assert_eq!(db.fixes("phone-1").await, fixes_of_batch_3_2(l1));
    assert_eq!(db.samples("phone-1").await, samples_of_batch_3_2(l1));
    let last_contact = db.last_contact("phone-1").await.unwrap();
    assert!(
        (t0..=t1).contains(&last_contact) && last_contact > l1,
        "last contact {last_contact} not in [{t0}, {t1}] or not after {l1}"
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_031_concurrent_batches_with_distinct_ids_are_all_stored() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();

    let handles: Vec<_> = (0..10)
        .map(|i| {
            let router = router.clone();
            tokio::spawn(async move {
                let id = format!("c-{i}");
                let reply = post(&router, "phone-1", Some(FP_A), &fixes_only(&[fix(&id)])).await;
                (id, reply)
            })
        })
        .collect();
    let mut wrong = Vec::new();
    for handle in handles {
        let (id, reply) = handle.await.unwrap();
        let expected = format!(r#"{{"fixes":["{id}"],"samples":[]}}"#);
        if !reply.is_ack(&expected) {
            wrong.push((id, reply));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(
        db.fix_ids("phone-1").await,
        [
            "c-0", "c-1", "c-2", "c-3", "c-4", "c-5", "c-6", "c-7", "c-8", "c-9"
        ]
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_only_the_configured_fingerprint_header_is_read() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let config = Config::from_lookup(|name| {
        (name == "ATALAYA_FINGERPRINT_HEADER").then(|| "x-test-fingerprint".to_string())
    })
    .unwrap();
    let router = device_router(db.pool.clone(), config.fingerprint_header);
    let with_header =
        |name: &str| request(Method::POST, "/telemetry/phone-1", &[(name, FP_A)], VALID);

    let statuses = [
        send(&router, with_header("x-test-fingerprint")).await.0,
        send(&router, with_header("x-client-cert-sha256")).await.0,
    ];

    assert_eq!(statuses, [StatusCode::OK, StatusCode::UNAUTHORIZED]);
}

/// TC-033
#[tokio::test]
async fn tc_033_every_identity_failure_gets_the_same_401_and_stores_nothing() {
    let db = Db::migrated().await;
    let router = db.device_router();
    db.cli().enrol("phone-1", NAME, FP_A);
    db.cli().enrol("phone-2", "Otro", FP_B);
    db.cli().enrol("phone-3", "Tres", FP_C);
    db.cli().revoke("phone-3");
    for (device, fingerprint) in [("phone-1", FP_A), ("phone-2", FP_B)] {
        assert_eq!(
            post_fix(&router, device, Some(fingerprint), VALID).await,
            StatusCode::OK,
            "the first fix of {device} is accepted"
        );
    }
    let l1 = db.last_contact("phone-1").await;
    let l2 = db.last_contact("phone-2").await;

    let mut responses = Vec::new();
    for (device, fingerprint) in [
        ("phone-1", None),
        ("phone-1", Some(FP_F)),
        ("phone-1", Some(FP_B)),
        ("phone-9", Some(FP_A)),
        ("phone-3", Some(FP_C)),
    ] {
        responses.push(send(&router, fix_request(device, fingerprint, VALID)).await);
    }

    assert!(
        responses
            .iter()
            .all(|(status, _)| *status == StatusCode::UNAUTHORIZED),
        "{responses:?}"
    );
    assert!(
        responses.iter().all(|(_, body)| *body == responses[0].1),
        "{responses:?}"
    );
    let counts = [
        db.fixes("phone-1").await.len(),
        db.fixes("phone-2").await.len(),
        db.fixes("phone-3").await.len(),
    ];
    assert_eq!(counts, [1, 1, 0]);
    let last_contacts = [
        db.last_contact("phone-1").await,
        db.last_contact("phone-2").await,
        db.last_contact("phone-3").await,
    ];
    assert_eq!(last_contacts, [l1, l2, None]);
}

/// TC-034
#[tokio::test]
async fn tc_034_only_the_exact_lowercase_fingerprint_matches() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    let headers = [
        String::new(),
        FP_A_UPPER.to_string(),
        format!("{FP_A} "),
        format!("sha256:{FP_A}"),
        ["aa"; 32].join(":"),
    ];

    let mut statuses = Vec::new();
    for header in &headers {
        statuses.push(post_fix(&router, "phone-1", Some(header), VALID).await);
    }

    assert_eq!(statuses, vec![StatusCode::UNAUTHORIZED; 5]);
    assert!(db.fixes("phone-1").await.is_empty());
}

/// TC-035
#[tokio::test]
async fn tc_035_identity_is_checked_before_the_body_its_size_and_its_ids() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    let reference = post(&router, "phone-1", None, VALID).await;
    assert_eq!(reference.status, StatusCode::UNAUTHORIZED, "{reference:?}");
    let oversized = padded(VALID, MIB + 1);
    let repeated = fixes_only(&[json(F1), json(F1)]);
    let attempts: Vec<(&str, Option<&str>, &str)> = vec![
        ("phone-1", None, "not json"),
        ("phone-1", None, "{}"),
        ("phone-1", None, &oversized),
        ("phone-1", None, &repeated),
        ("phone-1", Some(FP_F), "not json"),
        ("phone-9", Some(FP_A), "{}"),
    ];

    let mut different = Vec::new();
    for (index, (device, fingerprint, body)) in attempts.into_iter().enumerate() {
        let reply = post(&router, device, fingerprint, body).await;
        if reply != reference {
            different.push((index, reply.status, reply.text()));
        }
    }

    assert!(different.is_empty(), "{different:#?}");
    assert_eq!(count_all_fixes(&db.path).await, 0);
    assert_eq!(count_all_samples(&db.path).await, 0);
}

/// TC-036
#[tokio::test]
async fn tc_036_a_fix_that_breaks_a_rule_is_rejected_naming_it_and_changes_nothing() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    assert_eq!(
        post(&router, "phone-1", Some(FP_A), VALID).await.status,
        StatusCode::OK,
        "the first batch is accepted"
    );
    let l1 = db.last_contact("phone-1").await;
    let base = fix("fix-new");
    let mut changed: Vec<(&str, Value)> = vec![
        ("lat", set(base.clone(), "lat", json!(91))),
        ("lat", set(base.clone(), "lat", json!(-90.5))),
        ("lat", set(base.clone(), "lat", json!("40.0"))),
        ("lon", set(base.clone(), "lon", json!(181))),
        ("lon", set(base.clone(), "lon", json!(-181))),
        ("acc", set(base.clone(), "acc", json!(-1))),
        ("ts", set(base.clone(), "ts", json!(0))),
        ("ts", set(base.clone(), "ts", json!(-5))),
        ("ts", set(base.clone(), "ts", json!(1.5))),
        ("ts", set(base.clone(), "ts", json!("1700000000000"))),
        ("prov", set(base.clone(), "prov", json!("wifi"))),
        ("prov", set(base.clone(), "prov", json!("GPS"))),
        ("prov", set(base.clone(), "prov", json!(""))),
    ];
    for field in ["id", "lat", "lon", "acc", "ts", "prov"] {
        changed.push((field, without(base.clone(), field)));
    }

    let mut wrong = Vec::new();
    for (field, item) in changed {
        let body = fixes_only(&[json(F2), item]);
        let reply = post(&router, "phone-1", Some(FP_A), &body).await;
        let path = format!("fixes[1].{field}");
        if !reply.is_rejection_naming(&path) {
            wrong.push((path, body, reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.fix_ids("phone-1").await, ["fix-0001"]);
    assert_eq!(db.last_contact("phone-1").await, l1);
}

/// TC-037
#[tokio::test]
async fn tc_037_the_panel_has_no_telemetry_route_even_with_the_fingerprint() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let panel = db.panel_router();

    let statuses = [
        post(&panel, "phone-1", Some(FP_A), BATCH_3_2).await.status,
        post(&panel, "phone-1", None, BATCH_3_2).await.status,
        post(&panel, "phone-1", Some(FP_A), "not json").await.status,
    ];

    assert_eq!(statuses, [StatusCode::NOT_FOUND; 3]);
    assert!(db.fixes("phone-1").await.is_empty());
    assert!(db.samples("phone-1").await.is_empty());
    assert_eq!(db.last_contact("phone-1").await, None);
}

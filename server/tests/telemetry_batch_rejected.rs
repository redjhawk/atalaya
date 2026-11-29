//! Rejected batches and storage failures on `POST /telemetry/{device}`: the
//! device is told the first problem, and nothing of the batch is stored.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

/// `phone-1` enrolled with `FP_A` and `VALID` accepted; returns what is
/// stored for it.
async fn with_valid_accepted(db: &Db) -> Stored {
    db.cli().enrol("phone-1", NAME, FP_A);
    let reply = post(&db.device_router(), "phone-1", Some(FP_A), VALID).await;
    assert_eq!(reply.status, StatusCode::OK, "VALID is accepted: {reply:?}");
    let stored = db.stored("phone-1").await;
    assert!(stored.last_contact.is_some(), "VALID sets the last contact");
    stored
}

/// Sends each body to `phone-1` with `FP_A` and returns those that do not
/// get a `400` whose message contains the expected text.
async fn not_rejected_naming(db: &Db, cases: &[(String, String)]) -> Vec<(String, String)> {
    let router = db.device_router();
    let mut wrong = Vec::new();
    for (body, expected) in cases {
        let reply = post(&router, "phone-1", Some(FP_A), body).await;
        if !reply.is_rejection_naming(expected) {
            wrong.push((
                format!("{body:.200} (expected {expected})"),
                format!("{} {}", reply.status, reply.text()),
            ));
        }
    }
    wrong
}

/// TC-055
#[tokio::test]
async fn tc_055_a_sample_that_breaks_a_rule_is_rejected_naming_its_path_and_changes_nothing() {
    let db = Db::migrated().await;
    let before = with_valid_accepted(&db).await;
    let s1 = json(S1);
    let changed: Vec<(Value, &str)> = vec![
        (without(s1.clone(), "battery"), "samples[0].battery"),
        (set(s1.clone(), "battery", json!(72)), "samples[0].battery"),
        (without(s1.clone(), "network"), "samples[0].network"),
        (
            set(s1.clone(), "battery.level", json!(-1)),
            "samples[0].battery.level",
        ),
        (
            set(s1.clone(), "battery.level", json!(101)),
            "samples[0].battery.level",
        ),
        (
            set(s1.clone(), "battery.level", json!(50.5)),
            "samples[0].battery.level",
        ),
        (
            set(s1.clone(), "battery.level", json!("72")),
            "samples[0].battery.level",
        ),
        (
            without(s1.clone(), "battery.level"),
            "samples[0].battery.level",
        ),
        (
            set(s1.clone(), "battery.charging", json!("true")),
            "samples[0].battery.charging",
        ),
        (
            set(s1.clone(), "battery.charging", json!(1)),
            "samples[0].battery.charging",
        ),
        (
            without(s1.clone(), "battery.charging"),
            "samples[0].battery.charging",
        ),
        (
            set(s1.clone(), "network.type", json!("WIFI")),
            "samples[0].network.type",
        ),
        (
            set(s1.clone(), "network.type", json!("ethernet")),
            "samples[0].network.type",
        ),
        (
            set(s1.clone(), "network.type", json!("")),
            "samples[0].network.type",
        ),
        (
            without(s1.clone(), "network.type"),
            "samples[0].network.type",
        ),
        (
            set(s1.clone(), "network.signal", json!(-151)),
            "samples[0].network.signal",
        ),
        (
            set(s1.clone(), "network.signal", json!(1)),
            "samples[0].network.signal",
        ),
        (
            set(s1.clone(), "network.signal", json!(-90.5)),
            "samples[0].network.signal",
        ),
        (
            set(s1.clone(), "network.signal", json!("-90")),
            "samples[0].network.signal",
        ),
        (
            set(s1.clone(), "network", json!({"type":"none","signal":-90})),
            "samples[0].network.signal",
        ),
        (set(s1.clone(), "ts", json!(0)), "samples[0].ts"),
        (set(s1.clone(), "ts", json!(-1)), "samples[0].ts"),
        (without(s1.clone(), "ts"), "samples[0].ts"),
        (without(s1.clone(), "id"), "samples[0].id"),
    ];
    let cases: Vec<(String, String)> = changed
        .into_iter()
        .map(|(item, path)| (samples_only(&[item]), path.to_string()))
        .collect();

    let wrong = not_rejected_naming(&db, &cases).await;

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.stored("phone-1").await, before);
}

/// TC-056
#[tokio::test]
async fn tc_056_empty_batches_wrong_shapes_lists_over_the_limit_and_bad_ids_are_rejected() {
    let db = Db::migrated().await;
    let before = with_valid_accepted(&db).await;
    let fixes_501: Vec<Value> = (0..501).map(|i| fix(&format!("f-{i:03}"))).collect();
    let fixes_500: Vec<Value> = (0..500).map(|i| fix(&format!("f-{i:03}"))).collect();
    let samples_501: Vec<Value> = (0..501).map(|i| sample(&format!("s-{i:03}"))).collect();
    let mut cases: Vec<(String, String)> = [
        "{}",
        r#"{"fixes":[],"samples":[]}"#,
        "[]",
        "null",
        r#""x""#,
        r#"{"fixes":{}}"#,
        r#"{"fixes":"x"}"#,
        r#"{"samples":[1]}"#,
    ]
    .into_iter()
    .map(|body| (body.to_string(), String::new()))
    .collect();
    cases.push((fixes_only(&fixes_501), String::new()));
    cases.push((samples_only(&samples_501), String::new()));
    cases.push((batch(&fixes_500, &samples_501), String::new()));
    for id in [
        json!(""),
        json!("z".repeat(65)),
        json!("fix 1"),
        json!("fix.1"),
        json!("fix/1"),
        json!("fixñ"),
        json!(1),
        Value::Null,
    ] {
        cases.push((
            fixes_only(&[set(json(F2), "id", id)]),
            "fixes[0].id".to_string(),
        ));
    }

    let wrong = not_rejected_naming(&db, &cases).await;

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.stored("phone-1").await, before);
}

/// TC-057
#[tokio::test]
async fn tc_057_an_id_repeated_in_the_same_list_is_rejected_naming_the_later_one() {
    let db = Db::migrated().await;
    let before = with_valid_accepted(&db).await;
    let cases = [
        (
            fixes_only(&[json(F2), json(F1), json(F2)]),
            "fixes[2].id".to_string(),
        ),
        (
            samples_only(&[json(S1), json(S1)]),
            "samples[1].id".to_string(),
        ),
    ];

    let wrong = not_rejected_naming(&db, &cases).await;

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.stored("phone-1").await, before);
}

/// TC-058
#[tokio::test]
async fn tc_058_the_old_single_fix_body_is_rejected() {
    let db = Db::migrated().await;
    let before = with_valid_accepted(&db).await;
    let cases = [
        (
            r#"{"location":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"}}"#
                .to_string(),
            String::new(),
        ),
        (
            r#"{"location":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"},"battery":{"level":72,"charging":false}}"#
                .to_string(),
            String::new(),
        ),
    ];

    let wrong = not_rejected_naming(&db, &cases).await;

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.stored("phone-1").await, before);
}

/// TC-059
#[tokio::test]
async fn tc_059_non_json_is_rejected_and_the_size_limit_is_exactly_1_mib() {
    let db = Db::migrated().await;
    let before = with_valid_accepted(&db).await;
    let router = db.device_router();
    let not_json = [
        ("not json".to_string(), "JSON".to_string()),
        (String::new(), "JSON".to_string()),
        (r#"{"fixes":["#.to_string(), "JSON".to_string()),
    ];

    let wrong = not_rejected_naming(&db, &not_json).await;
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(db.stored("phone-1").await, before);

    let at_limit = post(&router, "phone-1", Some(FP_A), &padded(VALID, MIB)).await;
    assert!(at_limit.is_ack(VALID_ACK), "{at_limit:?}");
    let after_limit = db.stored("phone-1").await;

    let over_limit = post(&router, "phone-1", Some(FP_A), &padded(VALID, MIB + 1)).await;
    assert!(over_limit.is_rejection_naming("1 MiB"), "{over_limit:?}");
    assert_eq!(db.stored("phone-1").await, after_limit);
    assert_eq!(
        (after_limit.fixes, after_limit.samples),
        (before.fixes, before.samples),
        "nothing new is stored"
    );
}

/// TC-060
#[tokio::test]
async fn tc_060_the_valid_items_of_a_rejected_batch_are_not_stored_nor_marked_as_received() {
    let db = Db::migrated().await;
    let before = with_valid_accepted(&db).await;
    let router = db.device_router();
    let n1 = fix("n-1");
    let n2 = set(fix("n-2"), "lat", json!(1.5));
    let n3 = set(fix("n-3"), "lat", json!(91));
    let s_new = sample("s-new");

    let rejected = post(
        &router,
        "phone-1",
        Some(FP_A),
        &batch(&[n1.clone(), n2.clone(), n3], std::slice::from_ref(&s_new)),
    )
    .await;
    let stored_after_rejection = db.stored("phone-1").await;
    let accepted = post(&router, "phone-1", Some(FP_A), &batch(&[n1, n2], &[s_new])).await;

    assert!(rejected.is_rejection_naming("fixes[2].lat"), "{rejected:?}");
    assert_eq!(stored_after_rejection, before);
    assert!(
        accepted.is_ack(r#"{"fixes":["n-1","n-2"],"samples":["s-new"]}"#),
        "{accepted:?}"
    );
    assert_eq!(db.fix_ids("phone-1").await, ["fix-0001", "n-1", "n-2"]);
    assert_eq!(db.sample_ids("phone-1").await, ["s-new"]);
}

/// TC-061
#[tokio::test]
async fn tc_061_a_rejected_body_sent_again_gets_the_same_400() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    let bodies = [
        fixes_only(&[set(json(F1), "lat", json!(91))]),
        "not json".to_string(),
        fixes_only(&[json(F1), json(F1)]),
        "{}".to_string(),
        padded(VALID, MIB + 1),
    ];

    let mut wrong = Vec::new();
    for body in &bodies {
        let first = post(&router, "phone-1", Some(FP_A), body).await;
        let second = post(&router, "phone-1", Some(FP_A), body).await;
        if first.status != StatusCode::BAD_REQUEST || first != second {
            wrong.push((format!("{body:.80}"), first, second));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(count_all_fixes(&db.path).await, 0);
    assert_eq!(count_all_samples(&db.path).await, 0);
    assert_eq!(db.last_contact("phone-1").await, None);
}

/// TC-062
#[tokio::test]
async fn tc_062_a_storage_failure_after_part_of_the_batch_stores_nothing_and_a_resend_succeeds() {
    let db = Db::migrated().await;
    let before = with_valid_accepted(&db).await;
    let router = db.device_router();
    let body = batch(
        &[set(fix("ok-1"), "lat", json!(1.5)), json(F2)],
        &[json(S1)],
    );
    db.execute(
        "CREATE TRIGGER injected_fault BEFORE INSERT ON fixes WHEN NEW.lat = 10.5 \
         BEGIN SELECT RAISE(ABORT, 'injected fault'); END",
    )
    .await;

    let failed = post(&router, "phone-1", Some(FP_A), &body).await;
    let stored_after_failure = db.stored("phone-1").await;
    db.execute("DROP TRIGGER injected_fault").await;
    let resent = post(&router, "phone-1", Some(FP_A), &body).await;

    assert_eq!(failed.status, StatusCode::SERVICE_UNAVAILABLE, "{failed:?}");
    assert_eq!(stored_after_failure, before);
    assert!(
        resent.is_ack(r#"{"fixes":["ok-1","fix-0002"],"samples":["s-1"]}"#),
        "{resent:?}"
    );
    assert_eq!(
        db.fix_ids("phone-1").await,
        ["fix-0001", "fix-0002", "ok-1"]
    );
    assert_eq!(db.sample_ids("phone-1").await, ["s-1"]);
}

/// TC-063
#[tokio::test]
async fn tc_063_an_unavailable_database_gets_503_and_stores_nothing() {
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);
    let router = db.device_router();
    db.pool.close().await;

    let reply = post(&router, "phone-1", Some(FP_A), VALID).await;

    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE, "{reply:?}");
    assert_eq!(
        db.stored("phone-1").await,
        Stored {
            fixes: vec![],
            samples: vec![],
            last_contact: None,
        }
    );
}

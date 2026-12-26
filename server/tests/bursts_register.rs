//! Registering a burst (#155): `POST /bursts/{device}` on the device router,
//! TC-001 to TC-010 and TC-012.

mod common;

use axum::http::StatusCode;
use common::bursts::*;
use common::*;
use serde_json::{Value, json};

/// TC-001
#[tokio::test]
async fn tc_001_a_valid_burst_is_accepted_with_no_files() {
    let fx = BurstFx::new().await;

    let reply = fx.register_1(REGISTER).await;

    assert!(is_status(&reply, BURST, &[]), "{reply:?}");
}

/// TC-001
#[tokio::test]
async fn tc_001_the_burst_is_stored_with_its_time_and_fix_and_no_file() {
    let fx = BurstFx::new().await;
    let t0 = now_ms();

    fx.register_1(REGISTER).await;

    let t1 = now_ms();
    let stored = fx.bursts("phone-1").await;
    assert_eq!(stored.len(), 1, "{stored:?}");
    let row = &stored[0];
    assert_eq!(
        (
            row.id.as_str(),
            row.ts,
            row.lat,
            row.lon,
            row.acc,
            row.fix_ts,
            row.prov.as_str()
        ),
        (
            BURST,
            1_700_000_000_000,
            40.0,
            -3.0,
            12.5,
            1_700_000_000_000,
            "gps"
        )
    );
    assert!(
        (t0..=t1).contains(&row.received_at),
        "{} not in {t0}..={t1}",
        row.received_at
    );
    assert_eq!(fx.files("phone-1", BURST).await, vec![]);
}

/// TC-002
#[tokio::test]
async fn tc_002_received_at_is_the_server_reception_time_not_the_device_ts() {
    let fx = BurstFx::new().await;
    let t0 = now_ms();

    fx.register_1(REGISTER).await;

    let t1 = now_ms();
    let received_at = fx.bursts("phone-1").await[0].received_at;
    assert!(
        (t0..=t1).contains(&received_at) && received_at != 1_700_000_000_000,
        "{received_at} not in {t0}..={t1}"
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_unknown_fields_are_accepted_and_not_stored() {
    let fx = BurstFx::new().await;
    let body = r#"{"id":"burst-demo-0001","ts":1700000000000,"extra":1,"fix":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"gps","speed":9}}"#;

    let reply = fx.register_1(body).await;

    assert!(is_status(&reply, BURST, &[]), "{reply:?}");
    let (rows, _) = fx.snapshot().await;
    assert_eq!(rows.len(), 1);
    assert!(
        !rows[0].contains("extra") && !rows[0].contains("speed"),
        "{rows:?}"
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_the_stored_fix_is_the_five_known_fields() {
    let fx = BurstFx::new().await;
    let body = r#"{"id":"burst-demo-0001","ts":1700000000000,"extra":1,"fix":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"gps","speed":9}}"#;

    fx.register_1(body).await;

    let row = fx.bursts("phone-1").await.remove(0);
    assert_eq!(
        (row.lat, row.lon, row.acc, row.fix_ts, row.prov),
        (40.0, -3.0, 12.5, 1_700_000_000_000, "gps".to_string())
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_ids_of_1_and_64_allowed_characters_are_accepted() {
    let fx = BurstFx::new().await;
    let long = "Az09-_".repeat(11)[..64].to_string();

    let mut wrong = Vec::new();
    for id in ["a", long.as_str()] {
        let reply = fx.register_1(&burst_body(id, TS, 40.0)).await;
        if !is_status(&reply, id, &[]) {
            wrong.push((id.to_string(), reply));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-004
#[tokio::test]
async fn tc_004_invalid_ids_are_rejected_naming_id_and_store_nothing() {
    let fx = BurstFx::new().await;
    let ids = [
        json!("a".repeat(65)),
        json!(""),
        json!("a b"),
        json!("a/b"),
        json!("a.b"),
        json!("ñ1"),
        json!(7),
    ];

    let mut wrong = Vec::new();
    for id in ids {
        let body = json!({"id": id, "ts": TS, "fix": burst_fix()}).to_string();
        let reply = fx.register_1(&body).await;
        if !names(&reply, "id") {
            wrong.push((body, reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(count_bursts(&fx.db.path).await, 0);
}

/// TC-005
#[tokio::test]
async fn tc_005_a_ts_of_1_is_accepted() {
    let fx = BurstFx::new().await;

    let reply = fx.register_1(&burst_body(BURST, 1, 40.0)).await;

    assert!(is_status(&reply, BURST, &[]), "{reply:?}");
}

/// TC-005
#[tokio::test]
async fn tc_005_invalid_ts_values_are_rejected_naming_ts_and_store_nothing() {
    let fx = BurstFx::new().await;
    let values = [
        Some(json!(0)),
        Some(json!(-1)),
        Some(json!(1.5)),
        Some(json!("1700000000000")),
        Some(Value::Null),
        None,
    ];

    let mut wrong = Vec::new();
    for value in values {
        let mut body = json!({"id": BURST, "fix": burst_fix()});
        if let Some(ts) = value {
            body["ts"] = ts;
        }
        let body = body.to_string();
        let reply = fx.register_1(&body).await;
        if !names(&reply, "ts") {
            wrong.push((body, reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(count_bursts(&fx.db.path).await, 0);
}

/// The fix of the burst with `field` set to `value`, or removed when `None`.
fn fix_with(field: &str, value: Option<Value>) -> Value {
    let mut fix = burst_fix();
    match value {
        Some(value) => fix[field] = value,
        None => {
            fix.as_object_mut().unwrap().remove(field);
        }
    }
    fix
}

/// Fixes that break one rule, with the field the message must name.
fn invalid_fixes() -> Vec<(Value, &'static str)> {
    vec![
        (fix_with("lat", Some(json!(91))), "fix.lat"),
        (fix_with("lat", Some(json!(-91.01))), "fix.lat"),
        (fix_with("lat", Some(json!("40"))), "fix.lat"),
        (fix_with("lat", None), "fix.lat"),
        (fix_with("lon", Some(json!(181))), "fix.lon"),
        (fix_with("lon", Some(json!(true))), "fix.lon"),
        (fix_with("lon", None), "fix.lon"),
        (fix_with("acc", Some(json!(-0.5))), "fix.acc"),
        (fix_with("acc", Some(json!("12"))), "fix.acc"),
        (fix_with("acc", None), "fix.acc"),
        (fix_with("ts", Some(json!(0))), "fix.ts"),
        (fix_with("ts", Some(json!("1700000000000"))), "fix.ts"),
        (fix_with("ts", None), "fix.ts"),
        (fix_with("prov", Some(json!("satellite"))), "fix.prov"),
        (fix_with("prov", Some(json!(1))), "fix.prov"),
        (fix_with("prov", None), "fix.prov"),
    ]
}

/// TC-006
#[tokio::test]
async fn tc_006_a_fix_that_breaks_a_rule_is_rejected_naming_the_field() {
    let fx = BurstFx::new().await;

    let mut wrong = Vec::new();
    for (fix, field) in invalid_fixes() {
        let body = body_with_fix(fix);
        let reply = fx.register_1(&body).await;
        if !names(&reply, field) {
            wrong.push((body, field, reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(count_bursts(&fx.db.path).await, 0);
}

/// TC-006
#[tokio::test]
async fn tc_006_edge_values_accepted_by_telemetry_are_accepted() {
    let fx = BurstFx::new().await;
    let fixes = [
        (fix_with("lat", Some(json!(90))), "edge-1"),
        (fix_with("lat", Some(json!(-90))), "edge-2"),
        (fix_with("lon", Some(json!(180))), "edge-3"),
        (fix_with("lon", Some(json!(-180))), "edge-4"),
    ];

    let mut wrong = Vec::new();
    for (fix, id) in fixes {
        let body = json!({"id": id, "ts": TS, "fix": fix}).to_string();
        let reply = fx.register_1(&body).await;
        if !is_status(&reply, id, &[]) {
            wrong.push((body, reply));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-006
#[tokio::test]
async fn tc_006_a_fix_gets_the_same_verdict_as_in_a_telemetry_batch() {
    let fx = BurstFx::new().await;
    let mut fixes: Vec<Value> = invalid_fixes().into_iter().map(|(fix, _)| fix).collect();
    fixes.push(fix_with("lat", Some(json!(90))));
    fixes.push(fix_with("lon", Some(json!(-180))));

    let mut wrong = Vec::new();
    for (n, fix) in fixes.into_iter().enumerate() {
        let id = format!("verdict-{n}");
        let mut item = fix.clone();
        item["id"] = json!(id);
        let telemetry = post(&fx.device, "phone-1", Some(FP_A), &fixes_only(&[item])).await;
        let burst = fx
            .register_1(&json!({"id": id, "ts": TS, "fix": fix}).to_string())
            .await;
        if telemetry.status != burst.status {
            wrong.push((fix, telemetry.status, burst.status));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-007
#[tokio::test]
async fn tc_007_malformed_bodies_are_rejected_and_store_nothing() {
    let fx = BurstFx::new().await;
    let bodies = [
        "not json".to_string(),
        String::new(),
        "[]".to_string(),
        json!({"ts": TS, "fix": burst_fix()}).to_string(),
        json!({"id": BURST, "fix": burst_fix()}).to_string(),
        json!({"id": BURST, "ts": TS}).to_string(),
        json!({"id": BURST, "ts": TS, "fix": null}).to_string(),
    ];

    let mut wrong = Vec::new();
    for body in &bodies {
        let reply = fx.register_1(body).await;
        if reply.status != StatusCode::BAD_REQUEST || reply.text().trim().is_empty() {
            wrong.push((body.clone(), reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(count_bursts(&fx.db.path).await, 0);
}

/// TC-007
#[tokio::test]
async fn tc_007_an_empty_object_is_rejected_naming_id() {
    let fx = BurstFx::new().await;

    let reply = fx.register_1("{}").await;

    assert!(names(&reply, "id"), "{} {}", reply.status, reply.text());
}

/// TC-007
#[tokio::test]
async fn tc_007_a_missing_required_field_is_named() {
    let fx = BurstFx::new().await;
    let cases = [
        (json!({"ts": TS, "fix": burst_fix()}), "id"),
        (json!({"id": BURST, "fix": burst_fix()}), "ts"),
        (json!({"id": BURST, "ts": TS}), "fix"),
        (json!({"id": BURST, "ts": TS, "fix": null}), "fix"),
    ];

    let mut wrong = Vec::new();
    for (body, field) in cases {
        let reply = fx.register_1(&body.to_string()).await;
        if !names(&reply, field) {
            wrong.push((body, field, reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-008
#[tokio::test]
async fn tc_008_a_body_of_exactly_64_kib_is_accepted() {
    let fx = BurstFx::new().await;

    let reply = fx.register_1(&padded_register(KIB_64)).await;

    assert!(is_status(&reply, BURST, &[]), "{reply:?}");
}

/// TC-008
#[tokio::test]
async fn tc_008_a_body_one_byte_over_64_kib_is_rejected_and_stores_nothing() {
    let fx = BurstFx::new().await;

    let reply = fx.register_1(&padded_register(KIB_64 + 1)).await;

    assert_eq!(
        (reply.status, count_bursts(&fx.db.path).await),
        (StatusCode::BAD_REQUEST, 0)
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_with_two_problems_the_first_one_is_named_every_time() {
    let fx = BurstFx::new().await;
    let body = json!({"id": "a".repeat(65), "ts": TS, "fix": fix_with("lat", Some(json!(91)))})
        .to_string();

    let first = fx.register_1(&body).await;
    let second = fx.register_1(&body).await;

    assert!(
        names(&first, "id") && !names(&first, "fix.lat"),
        "{}",
        first.text()
    );
    assert_eq!(first.text(), second.text());
}

/// TC-010
#[tokio::test]
async fn tc_010_a_repeated_registration_answers_200_with_no_files() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let reply = fx
        .register_1(&burst_body(BURST, 1_700_000_999_999, 41.0))
        .await;

    assert!(is_status(&reply, BURST, &[]), "{reply:?}");
}

/// TC-010
#[tokio::test]
async fn tc_010_a_repeated_registration_keeps_the_first_values() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    let before = fx.bursts("phone-1").await;

    fx.register_1(&burst_body(BURST, 1_700_000_999_999, 41.0))
        .await;
    fx.register_1(REGISTER).await;

    let after = fx.bursts("phone-1").await;
    assert_eq!(after, before);
    assert_eq!((after[0].ts, after[0].lat), (1_700_000_000_000, 40.0));
}

/// TC-012
#[tokio::test]
async fn tc_012_two_devices_register_the_same_id_each_with_its_own_values() {
    let fx = BurstFx::new().await;

    let one = fx
        .register_1(&burst_body(BURST, 1_700_000_000_001, 1.0))
        .await;
    let two = fx
        .register_2(&burst_body(BURST, 1_700_000_000_002, 2.0))
        .await;

    assert!(is_status(&one, BURST, &[]), "{one:?}");
    assert!(is_status(&two, BURST, &[]), "{two:?}");
    let first = fx.bursts("phone-1").await;
    let second = fx.bursts("phone-2").await;
    assert_eq!(
        (
            first.iter().map(|b| (b.ts, b.lat)).collect::<Vec<_>>(),
            second.iter().map(|b| (b.ts, b.lat)).collect::<Vec<_>>()
        ),
        (
            vec![(1_700_000_000_001, 1.0)],
            vec![(1_700_000_000_002, 2.0)]
        )
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_ids_that_differ_only_in_case_are_two_bursts() {
    let fx = BurstFx::new().await;

    let upper = fx.register_1(&burst_body("BURST-A", TS, 1.0)).await;
    let lower = fx.register_1(&burst_body("burst-a", TS, 2.0)).await;

    assert!(is_status(&upper, "BURST-A", &[]), "{upper:?}");
    assert!(is_status(&lower, "burst-a", &[]), "{lower:?}");
    let ids: Vec<(String, f64)> = fx
        .bursts("phone-1")
        .await
        .into_iter()
        .map(|b| (b.id, b.lat))
        .collect();
    assert_eq!(
        ids,
        vec![("BURST-A".to_string(), 1.0), ("burst-a".to_string(), 2.0)]
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_a_file_of_one_burst_is_absent_from_the_others() {
    let fx = BurstFx::new().await;
    fx.register_1(&burst_body("BURST-A", TS, 1.0)).await;
    fx.register_1(&burst_body("burst-a", TS, 2.0)).await;
    fx.register_2(&burst_body("burst-a", TS, 3.0)).await;

    let uploaded = fx
        .upload_1("burst-a", "front_photo", b"front-bytes-1")
        .await;

    assert!(
        is_status(&uploaded, "burst-a", &["front_photo"]),
        "{uploaded:?}"
    );
    let upper = fx.register_1(&burst_body("BURST-A", TS, 1.0)).await;
    let other = fx.register_2(&burst_body("burst-a", TS, 3.0)).await;
    assert!(is_status(&upper, "BURST-A", &[]), "{upper:?}");
    assert!(is_status(&other, "burst-a", &[]), "{other:?}");
}

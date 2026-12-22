//! Lock schedules in the panel (#127): `GET`/`PUT
//! /policies/{device}/lock-schedules`. TC-001..TC-012.

mod common;

use axum::http::{Method, StatusCode};
use common::lock::*;
use common::{FP_A, FP_B, HEADER, Reply, json, padded, reply, request, set, without};
use serde_json::Value;

/// `schedule` (JSON text) with `field` set to `value`.
fn with(schedule: &str, field: &str, value: Value) -> String {
    set(json(schedule), field, value).to_string()
}

/// `schedule` (JSON text) without `field`.
fn missing(schedule: &str, field: &str) -> String {
    without(json(schedule), field).to_string()
}

#[tokio::test]
/// TC-001
async fn tc_001_a_device_without_schedules_has_an_empty_set() {
    let env = LockEnv::new(mon_noon_winter()).await;

    let reply = env.get_schedules(DEV_A).await;

    assert!(reply.is_ack(EMPTY_SET), "{reply:?}");
}

#[tokio::test]
/// TC-002
async fn tc_002_put_stores_the_set_in_order_without_unknown_fields() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let a = r#"{"days":["fri","mon"],"start":"22:00","end":"07:00","enabled":false,"x":1}"#;
    let b = r#"{"days":["sat"],"start":"14:00","end":"16:00","enabled":false}"#;
    let expected = json(
        r#"{"schedules":[
            {"days":["fri","mon"],"start":"22:00","end":"07:00","enabled":false},
            {"days":["sat"],"start":"14:00","end":"16:00","enabled":false}]}"#,
    );

    let put = env.put_schedules(DEV_A, &set_of(&[a, b])).await;
    let get = env.get_schedules(DEV_A).await;

    assert_eq!(
        (put.status, put.json(), get.status, get.json()),
        (StatusCode::OK, expected.clone(), StatusCode::OK, expected)
    );
}

#[tokio::test]
/// TC-003
async fn tc_003_put_replaces_the_whole_set_and_accepts_an_empty_one() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT, MON_NIGHT])).await;
    let c = r#"{"days":["sun"],"start":"10:00","end":"11:00","enabled":true}"#;

    env.put_ok(DEV_A, &set_of(&[c])).await;
    let after_first = env.get_schedules(DEV_A).await.json();
    let emptied = env.put_schedules(DEV_A, EMPTY_SET).await;
    let after_second = env.get_schedules(DEV_A).await.json();

    assert_eq!(
        (after_first, emptied.status, emptied.json(), after_second),
        (
            json(&set_of(&[c])),
            StatusCode::OK,
            json(EMPTY_SET),
            json(EMPTY_SET)
        )
    );
}

#[tokio::test]
/// TC-004
async fn tc_004_a_revoked_device_is_served_and_the_header_is_ignored() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.enrol_revoked();
    let set_body = set_of(&[NIGHT]);
    let path = format!("/policies/{DEV_REV}/lock-schedules");
    let json_type = ("content-type", "application/json");

    let put_plain = reply(
        &env.routers.panel,
        request(Method::PUT, &path, &[json_type], &set_body),
    )
    .await;
    let put_header = reply(
        &env.routers.panel,
        request(Method::PUT, &path, &[json_type, (HEADER, FP_A)], &set_body),
    )
    .await;
    let get_plain = reply(&env.routers.panel, request(Method::GET, &path, &[], "")).await;
    let get_header = reply(
        &env.routers.panel,
        request(Method::GET, &path, &[(HEADER, FP_A)], ""),
    )
    .await;

    let expected = (StatusCode::OK, json(&set_body));
    let seen: Vec<(StatusCode, Value)> = [put_plain, put_header, get_plain, get_header]
        .iter()
        .map(|reply| (reply.status, reply.json()))
        .collect();
    assert_eq!(seen, vec![expected; 4]);
}

#[tokio::test]
/// TC-005
async fn tc_005_boundary_hours_are_accepted_unchanged() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let night = r#"{"days":["tue"],"start":"22:00","end":"07:00","enabled":true}"#;
    let long = r#"{"days":["wed"],"start":"00:00","end":"23:59","enabled":true}"#;
    let body = set_of(&[night, long]);

    let put = env.put_schedules(DEV_A, &body).await;

    assert!(put.is_ack(&body), "{put:?}");
}

/// Every invalid body of TC-006 with the text the rejection must contain.
fn invalid_bodies() -> Vec<(String, &'static str)> {
    let fifty_one = vec![NIGHT; 51];
    let big = padded(&set_of(&[NIGHT]), 64 * 1024 + 1);
    let mut cases: Vec<(String, &'static str)> = vec![
        ("not json".to_string(), "schedules"),
        ("{}".to_string(), "schedules"),
        (r#"{"schedules":"x"}"#.to_string(), "schedules"),
        (format!("[{NIGHT}]"), "schedules"),
        (set_of(&fifty_one), "schedules"),
        (big, "schedules"),
    ];
    let one = |schedule: String| set_of(&[&schedule]);
    cases.push((one(missing(NIGHT, "days")), "days"));
    for days in [
        json("[]"),
        json(r#"["monday"]"#),
        json(r#"["MON"]"#),
        json("[1]"),
        json(r#"["mon","mon"]"#),
    ] {
        cases.push((one(with(NIGHT, "days", days)), "days"));
    }
    for field in ["start", "end"] {
        cases.push((one(missing(NIGHT, field)), field));
        for value in [
            Value::from("7:00"),
            Value::from("24:00"),
            Value::from("22:60"),
            Value::from("22:00:00"),
            Value::from(2200),
        ] {
            cases.push((one(with(NIGHT, field, value)), field));
        }
    }
    cases.push((one(with(NIGHT, "end", Value::from("22:00"))), "start"));
    cases.push((one(missing(NIGHT, "enabled")), "enabled"));
    cases.push((one(with(NIGHT, "enabled", Value::from("true"))), "enabled"));
    cases.push((one(with(NIGHT, "enabled", Value::from(1))), "enabled"));
    cases
}

#[tokio::test]
/// TC-006
async fn tc_006_each_invalid_body_is_rejected_naming_the_problem_and_changes_nothing() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;
    let stored = json(&set_of(&[NIGHT]));

    let mut wrong = Vec::new();
    for (body, named) in invalid_bodies() {
        let reply = env.put_schedules(DEV_A, &body).await;
        let after = env.get_schedules(DEV_A).await.json();
        if !reply.is_rejection_naming(named) || after != stored {
            let shown: String = body.chars().take(120).collect();
            wrong.push(format!("{shown} -> {} {:?}", reply.status, reply.text()));
        }
    }

    assert!(wrong.is_empty(), "not rejected as expected: {wrong:#?}");
}

#[tokio::test]
/// TC-007
async fn tc_007_fifty_schedules_are_accepted() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let fifty = vec![NIGHT; 50];

    let put = env.put_schedules(DEV_A, &set_of(&fifty)).await;
    let count = env.get_schedules(DEV_A).await.json()["schedules"]
        .as_array()
        .map(Vec::len);

    assert_eq!((put.status, count), (StatusCode::OK, Some(50)));
}

#[tokio::test]
/// TC-008
async fn tc_008_the_rejection_names_the_first_invalid_schedule() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let bad = with(NIGHT, "days", json(r#"["monday"]"#));

    let second = env.put_schedules(DEV_A, &set_of(&[NIGHT, &bad])).await;
    let first = env.put_schedules(DEV_A, &set_of(&[&bad, NIGHT])).await;

    assert_eq!(
        (
            second.is_rejection_naming("schedules[1]"),
            first.is_rejection_naming("schedules[0]")
        ),
        (true, true),
        "{second:?} {first:?}"
    );
}

#[tokio::test]
/// TC-009
async fn tc_009_a_rejected_put_keeps_the_manual_order_and_creates_nothing() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;
    env.drain(DEV_A, FP_A).await;
    let unlock = env.unlock(DEV_A).await;
    let state_before = env.state(DEV_A).await.json();
    let bad = with(NIGHT, "start", Value::from("7:00"));

    let put = env.put_schedules(DEV_A, &set_of(&[NIGHT, &bad])).await;
    let (schedules, state, commands) = env.snapshot(DEV_A, FP_A).await;
    let ids: Vec<Value> = commands.iter().map(|c| c["id"].clone()).collect();

    assert_eq!(
        (put.status, schedules, state, ids),
        (
            StatusCode::BAD_REQUEST,
            json(&set_of(&[NIGHT])),
            state_before,
            vec![unlock.json()["id"].clone()]
        )
    );
}

#[tokio::test]
/// TC-010
async fn tc_010_an_unknown_device_is_404_even_with_an_invalid_body() {
    let env = LockEnv::new(mon_noon_winter()).await;

    let statuses = [
        env.get_schedules(DEV_GONE).await.status,
        env.put_schedules(DEV_GONE, &set_of(&[NIGHT])).await.status,
        env.put_schedules(DEV_GONE, "not json").await.status,
    ];
    env.db.cli().enrol(DEV_GONE, common::NAME, common::FP_C);
    let later = env.get_schedules(DEV_GONE).await;

    assert_eq!(
        (statuses, later.json()),
        ([StatusCode::NOT_FOUND; 3], json(EMPTY_SET))
    );
}

#[tokio::test]
/// TC-011
async fn tc_011_a_put_on_one_device_leaves_the_others_alone() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_B, &set_of(&[NIGHT])).await;
    env.drain(DEV_B, FP_B).await;

    env.put_ok(DEV_A, &allday()).await;

    let (schedules, state, commands) = env.snapshot(DEV_B, FP_B).await;
    assert_eq!(
        (schedules, state["desired"].clone(), commands),
        (json(&set_of(&[NIGHT])), Value::from("NORMAL"), vec![])
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
/// TC-012
async fn tc_012_concurrent_puts_leave_one_whole_set() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let s1 = set_of(&[NIGHT]);
    let s2 = set_of(&[MON_NIGHT, &daily("08:00", "09:00", false)]);

    for round in 0..20 {
        let first = {
            let panel = env.routers.panel.clone();
            let body = s1.clone();
            tokio::spawn(async move {
                reply(&panel, lock_schedules_request(DEV_A, Method::PUT, &body)).await
            })
        };
        let second = {
            let panel = env.routers.panel.clone();
            let body = s2.clone();
            tokio::spawn(async move {
                reply(&panel, lock_schedules_request(DEV_A, Method::PUT, &body)).await
            })
        };
        let replies: Vec<Reply> = vec![first.await.unwrap(), second.await.unwrap()];
        let stored = env.get_schedules(DEV_A).await.json();

        assert!(
            replies.iter().all(|r| r.status == StatusCode::OK)
                && (stored == json(&s1) || stored == json(&s2)),
            "round {round}: {replies:?} left {stored}"
        );
    }
}

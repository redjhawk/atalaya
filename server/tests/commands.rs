//! The command queue (#16): `POST /locations/{device}/refresh` on the panel,
//! `GET /commands/{device}` and `POST /commands/{device}/ack` on the device
//! API. State is read back through the public routes only.

mod common;

use atalaya_server::{device_router, open_database};
use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::Value;

/// A database with `dev-a` enrolled with `FP_A`, and its device and panel
/// routers.
async fn with_dev_a() -> (Db, Router, Router) {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);
    let (device, panel) = (db.device_router(), db.panel_router());
    (db, device, panel)
}

/// As `with_dev_a`, plus `dev-b` enrolled with `FP_B`.
async fn with_dev_a_and_b() -> (Db, Router, Router) {
    let (db, device, panel) = with_dev_a().await;
    db.cli().enrol("dev-b", NAME, FP_B);
    (db, device, panel)
}

/// Refreshes `device` and delivers its command with a query; returns the
/// command as created (`pending`).
async fn delivered(device_api: &Router, panel: &Router, device: &str, fingerprint: &str) -> Value {
    let created = refresh(panel, device).await;
    assert_eq!(created.status, StatusCode::CREATED, "the refresh creates");
    let delivered = query(device_api, device, fingerprint).await;
    assert_eq!(
        ids(&delivered),
        [command_id(&created)],
        "the query delivers it"
    );
    created.json()
}

fn id_of(command: &Value) -> i64 {
    command["id"].as_i64().unwrap_or_default()
}

/// TC-002
#[tokio::test]
async fn tc_002_refresh_creates_a_pending_request_location_command() {
    let (_db, _device, panel) = with_dev_a().await;

    let t0 = now_ms();
    let reply = reply(&panel, refresh_request("dev-a", &[], "")).await;
    let t1 = now_ms();

    assert_eq!(reply.status, StatusCode::CREATED);
    let command = reply.json();
    assert!(is_command_object(&command), "{command}");
    assert_eq!(command["type"], "REQUEST_LOCATION");
    assert_eq!(command["status"], "pending");
    assert!(id_of(&command) >= 1, "{command}");
    let created_at = command["created_at"].as_i64().unwrap_or_default();
    assert!(
        (t0..=t1).contains(&created_at),
        "created_at {created_at} not in [{t0}, {t1}]"
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_refresh_works_for_a_revoked_device() {
    let (db, _device, panel) = with_dev_a().await;
    db.cli().revoke("dev-a");

    let reply = refresh(&panel, "dev-a").await;

    assert_eq!(
        (
            reply.status,
            reply.json()["type"].clone(),
            reply.json()["status"].clone()
        ),
        (
            StatusCode::CREATED,
            Value::from("REQUEST_LOCATION"),
            Value::from("pending")
        ),
        "{}",
        reply.text()
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_repeated_refresh_returns_the_same_pending_command() {
    let (_db, device, panel) = with_dev_a().await;
    let first = refresh(&panel, "dev-a").await;
    assert_eq!(
        first.status,
        StatusCode::CREATED,
        "the first refresh creates"
    );
    let c = first.json();

    let second = refresh(&panel, "dev-a").await;
    let third = refresh(&panel, "dev-a").await;
    let delivered = query(&device, "dev-a", FP_A).await;

    assert_eq!(
        [(second.status, second.json()), (third.status, third.json())],
        [(StatusCode::OK, c.clone()), (StatusCode::OK, c.clone())]
    );
    assert_eq!(ids(&delivered), [id_of(&c)]);
}

/// TC-005
#[tokio::test]
async fn tc_005_refresh_after_delivery_creates_a_new_command() {
    let (_db, device, panel) = with_dev_a().await;
    let c1 = delivered(&device, &panel, "dev-a", FP_A).await;

    let refreshed = refresh(&panel, "dev-a").await;
    let queried = query(&device, "dev-a", FP_A).await;

    assert_eq!(refreshed.status, StatusCode::CREATED);
    assert_eq!(refreshed.json()["status"], "pending");
    let new_id = command_id(&refreshed);
    assert_ne!(new_id, id_of(&c1));
    assert_eq!(ids(&queried), [new_id]);
    assert_eq!(queried.json()["commands"][0]["status"], "sent");
}

/// TC-006
#[tokio::test]
async fn tc_006_refresh_after_an_ok_or_error_ack_creates_a_new_command() {
    for status in ["ok", "error"] {
        let (_db, device, panel) = with_dev_a().await;
        let c1 = delivered(&device, &panel, "dev-a", FP_A).await;
        let acked = ack(&device, "dev-a", FP_A, id_of(&c1), status).await;
        assert_eq!(acked.status, StatusCode::OK, "the {status} ack applies");

        let refreshed = refresh(&panel, "dev-a").await;

        assert_eq!(refreshed.status, StatusCode::CREATED, "after {status}");
        assert_eq!(refreshed.json()["status"], "pending", "after {status}");
        assert_ne!(command_id(&refreshed), id_of(&c1), "after {status}");
    }
}

/// TC-007
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_007_simultaneous_refreshes_leave_one_pending_command() {
    let (_db, device, panel) = with_dev_a().await;

    let handles: Vec<_> = (0..10)
        .map(|_| {
            let panel = panel.clone();
            tokio::spawn(async move { refresh(&panel, "dev-a").await })
        })
        .collect();
    let mut replies = Vec::new();
    for handle in handles {
        replies.push(handle.await.unwrap());
    }
    let delivered = query(&device, "dev-a", FP_A).await;

    let created = replies
        .iter()
        .filter(|r| r.status == StatusCode::CREATED)
        .count();
    let found = replies
        .iter()
        .filter(|r| r.status == StatusCode::OK)
        .count();
    assert_eq!((created, found), (1, 9));
    let id = command_id(&replies[0]);
    assert!(
        replies.iter().all(|r| command_id(r) == id),
        "{:?}",
        replies.iter().map(Reply::text).collect::<Vec<_>>()
    );
    assert_eq!(ids(&delivered), [id]);
}

/// TC-008
#[tokio::test]
async fn tc_008_refresh_of_an_unknown_device_is_404_and_creates_nothing() {
    let db = Db::migrated().await;
    let (device, panel) = (db.device_router(), db.panel_router());

    let refreshed = refresh(&panel, "dev-ghost").await;
    db.cli().enrol("dev-ghost", NAME, FP_A);
    let queried = query(&device, "dev-ghost", FP_A).await;

    assert_eq!(refreshed.status, StatusCode::NOT_FOUND);
    assert_eq!(
        (queried.status, queried.json()),
        (StatusCode::OK, json(NO_COMMANDS))
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_refresh_ignores_the_body_and_the_fingerprint_header() {
    let (_db, _device, panel) = with_dev_a_and_b().await;

    let first = reply(
        &panel,
        refresh_request("dev-a", &[(HEADER, FP_B)], "not json"),
    )
    .await;
    let second = reply(
        &panel,
        refresh_request(
            "dev-a",
            &[("content-type", "application/json")],
            r#"{"type": "OTHER", "status": "ok", "id": 999}"#,
        ),
    )
    .await;
    let third = reply(&panel, refresh_request("dev-b", &[], "")).await;

    let kind = |r: &Reply| {
        (
            r.status,
            r.json()["type"].clone(),
            r.json()["status"].clone(),
        )
    };
    let request_location = Value::from("REQUEST_LOCATION");
    let pending = Value::from("pending");
    assert_eq!(
        kind(&first),
        (
            StatusCode::CREATED,
            request_location.clone(),
            pending.clone()
        )
    );
    assert_eq!(kind(&second), (StatusCode::OK, request_location, pending));
    assert_eq!(command_id(&second), command_id(&first));
    assert_eq!(third.status, StatusCode::CREATED);
    assert_ne!(command_id(&third), command_id(&first));
}

/// TC-011
#[tokio::test]
async fn tc_011_query_delivers_the_pending_command_as_sent() {
    let (_db, device, panel) = with_dev_a().await;
    let created = refresh(&panel, "dev-a").await;
    assert_eq!(created.status, StatusCode::CREATED, "the refresh creates");
    let c = created.json();

    let queried = query(&device, "dev-a", FP_A).await;

    assert_eq!(
        (queried.status, queried.json()),
        (
            StatusCode::OK,
            serde_json::json!({ "commands": [with_status(&c, "sent")] })
        )
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_query_orders_commands_by_created_at_then_id() {
    let (db, device, _panel) = with_dev_a().await;
    seed_command(&db.path, 5, "dev-a", "pending", 1000).await;
    seed_command(&db.path, 3, "dev-a", "pending", 2000).await;
    seed_command(&db.path, 4, "dev-a", "pending", 1000).await;

    let queried = query(&device, "dev-a", FP_A).await;

    assert_eq!(
        (queried.status, queried.json()),
        (
            StatusCode::OK,
            json(
                r#"{"commands":[
                    {"id":4,"type":"REQUEST_LOCATION","status":"sent","created_at":1000},
                    {"id":5,"type":"REQUEST_LOCATION","status":"sent","created_at":1000},
                    {"id":3,"type":"REQUEST_LOCATION","status":"sent","created_at":2000}
                ]}"#
            )
        )
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_query_with_no_commands_returns_an_empty_list() {
    let (_db, device, _panel) = with_dev_a().await;

    let queried = query(&device, "dev-a", FP_A).await;

    assert_eq!(
        (queried.status, queried.text()),
        (StatusCode::OK, NO_COMMANDS.to_string())
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_second_query_does_not_deliver_again() {
    let (_db, device, panel) = with_dev_a().await;
    delivered(&device, &panel, "dev-a", FP_A).await;

    let second = query(&device, "dev-a", FP_A).await;
    let third = query(&device, "dev-a", FP_A).await;

    assert_eq!(
        [(second.status, second.json()), (third.status, third.json())],
        [
            (StatusCode::OK, json(NO_COMMANDS)),
            (StatusCode::OK, json(NO_COMMANDS))
        ]
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_query_returns_only_the_route_devices_commands() {
    let (_db, device, panel) = with_dev_a_and_b().await;
    let ca = command_id(&refresh(&panel, "dev-a").await);
    let cb = command_id(&refresh(&panel, "dev-b").await);

    let of_a = query(&device, "dev-a", FP_A).await;
    let of_b = query(&device, "dev-b", FP_B).await;

    assert_eq!(ids(&of_a), [ca]);
    assert_eq!(ids(&of_b), [cb]);
    assert_eq!(of_b.json()["commands"][0]["status"], "sent");
}

/// TC-016
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_016_simultaneous_queries_deliver_each_command_once() {
    let (_db, device, panel) = with_dev_a().await;
    let created = refresh(&panel, "dev-a").await;
    assert_eq!(created.status, StatusCode::CREATED, "the refresh creates");
    let c = command_id(&created);

    let handles: Vec<_> = (0..10)
        .map(|_| {
            let device = device.clone();
            tokio::spawn(async move { query(&device, "dev-a", FP_A).await })
        })
        .collect();
    let mut replies = Vec::new();
    for handle in handles {
        replies.push(handle.await.unwrap());
    }

    assert!(replies.iter().all(|r| r.status == StatusCode::OK));
    let delivering = replies.iter().filter(|r| ids(r) == [c]).count();
    let empty = replies
        .iter()
        .filter(|r| r.json() == json(NO_COMMANDS))
        .count();
    assert_eq!((delivering, empty), (1, 9));
}

/// TC-017
#[tokio::test]
async fn tc_017_ack_ok_moves_a_sent_command_to_ok_and_ignores_extra_fields() {
    let (_db, device, panel) = with_dev_a().await;
    let c = delivered(&device, &panel, "dev-a", FP_A).await;
    let body = format!(
        r#"{{"id": {}, "status": "ok", "detail": "example text", "extra": 1}}"#,
        id_of(&c)
    );

    let acked = reply(&device, ack_request("dev-a", Some(FP_A), &body)).await;

    assert_eq!(
        (acked.status, acked.json()),
        (StatusCode::OK, with_status(&c, "ok"))
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_ack_error_moves_a_sent_command_to_error() {
    let (_db, device, panel) = with_dev_a().await;
    let c = delivered(&device, &panel, "dev-a", FP_A).await;

    let acked = ack(&device, "dev-a", FP_A, id_of(&c), "error").await;
    let then_ok = ack(&device, "dev-a", FP_A, id_of(&c), "ok").await;

    assert_eq!(
        (acked.status, acked.json()),
        (StatusCode::OK, with_status(&c, "error"))
    );
    assert_eq!(then_ok.status, StatusCode::CONFLICT);
}

/// TC-019
#[tokio::test]
async fn tc_019_a_repeated_ack_with_the_same_status_succeeds_unchanged() {
    for status in ["ok", "error"] {
        let (_db, device, panel) = with_dev_a().await;
        let c = delivered(&device, &panel, "dev-a", FP_A).await;
        let first = ack(&device, "dev-a", FP_A, id_of(&c), status).await;
        assert_eq!(first.status, StatusCode::OK, "the first {status} ack");

        let again = ack(&device, "dev-a", FP_A, id_of(&c), status).await;
        let once_more = ack(&device, "dev-a", FP_A, id_of(&c), status).await;

        let expected = (StatusCode::OK, with_status(&c, status));
        assert_eq!(
            [
                (again.status, again.json()),
                (once_more.status, once_more.json())
            ],
            [expected.clone(), expected],
            "repeated {status}"
        );
    }
}

/// TC-020
#[tokio::test]
async fn tc_020_ack_of_a_pending_command_is_409() {
    let (_db, device, panel) = with_dev_a().await;
    let created = refresh(&panel, "dev-a").await;
    assert_eq!(created.status, StatusCode::CREATED, "the refresh creates");
    let c = command_id(&created);

    let acked = ack(&device, "dev-a", FP_A, c, "ok").await;
    let queried = query(&device, "dev-a", FP_A).await;

    assert_eq!(acked.status, StatusCode::CONFLICT);
    assert_eq!(ids(&queried), [c]);
    assert_eq!(queried.json()["commands"][0]["status"], "sent");
}

/// TC-021
#[tokio::test]
async fn tc_021_ack_with_the_opposite_final_status_is_409() {
    for (first, opposite) in [("ok", "error"), ("error", "ok")] {
        let (_db, device, panel) = with_dev_a().await;
        let c = id_of(&delivered(&device, &panel, "dev-a", FP_A).await);
        let acked = ack(&device, "dev-a", FP_A, c, first).await;
        assert_eq!(acked.status, StatusCode::OK, "the {first} ack applies");

        let conflicting = ack(&device, "dev-a", FP_A, c, opposite).await;
        let same = ack(&device, "dev-a", FP_A, c, first).await;

        assert_eq!(
            conflicting.status,
            StatusCode::CONFLICT,
            "{opposite} after {first}"
        );
        assert_eq!(
            (same.status, same.json()["status"].clone()),
            (StatusCode::OK, Value::from(first)),
            "{first} after the conflict"
        );
    }
}

/// TC-022
#[tokio::test]
async fn tc_022_ack_of_an_unknown_or_foreign_id_is_an_identical_404() {
    let (_db, device, panel) = with_dev_a_and_b().await;
    let cb = id_of(&delivered(&device, &panel, "dev-b", FP_B).await);

    let foreign = ack(&device, "dev-a", FP_A, cb, "error").await;
    let unknown = ack(&device, "dev-a", FP_A, 999_999, "error").await;
    let own = ack(&device, "dev-b", FP_B, cb, "ok").await;

    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
    assert_eq!(foreign, unknown, "the two 404 responses are identical");
    assert_eq!(
        (own.status, own.json()["status"].clone()),
        (StatusCode::OK, Value::from("ok"))
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_ack_with_an_invalid_body_is_400_and_changes_nothing() {
    let (_db, device, panel) = with_dev_a().await;
    let c = id_of(&delivered(&device, &panel, "dev-a", FP_A).await);
    let bodies = [
        String::new(),
        "not json".to_string(),
        "[]".to_string(),
        "{}".to_string(),
        r#"{"status": "ok"}"#.to_string(),
        format!(r#"{{"id": {c}}}"#),
        format!(r#"{{"id": "{c}", "status": "ok"}}"#),
        r#"{"id": 7.5, "status": "ok"}"#.to_string(),
        r#"{"id": 0, "status": "ok"}"#.to_string(),
        r#"{"id": -1, "status": "ok"}"#.to_string(),
        r#"{"id": null, "status": "ok"}"#.to_string(),
        format!(r#"{{"id": {c}, "status": "OK"}}"#),
        format!(r#"{{"id": {c}, "status": "done"}}"#),
        format!(r#"{{"id": {c}, "status": "pending"}}"#),
        format!(r#"{{"id": {c}, "status": "sent"}}"#),
        format!(r#"{{"id": {c}, "status": null}}"#),
    ];

    let mut accepted = Vec::new();
    for body in &bodies {
        let answer = reply(&device, ack_request("dev-a", Some(FP_A), body)).await;
        if answer.status != StatusCode::BAD_REQUEST {
            accepted.push((body.clone(), answer.status));
        }
    }
    let valid = ack(&device, "dev-a", FP_A, c, "ok").await;

    assert!(accepted.is_empty(), "{accepted:#?}");
    assert_eq!(
        (valid.status, valid.json()["status"].clone()),
        (StatusCode::OK, Value::from("ok"))
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_database_failure_is_503_and_leaves_no_partial_change() {
    let (db, device, panel) = with_dev_a_and_b().await;
    let c1 = id_of(&delivered(&device, &panel, "dev-a", FP_A).await);
    let created = refresh(&panel, "dev-a").await;
    assert_eq!(created.status, StatusCode::CREATED, "C2 is created");
    let c2 = command_id(&created);
    db.pool.close().await;
    let (closed_device, closed_panel) = (db.device_router(), db.panel_router());

    let statuses = [
        refresh(&closed_panel, "dev-b").await.status,
        query(&closed_device, "dev-a", FP_A).await.status,
        ack(&closed_device, "dev-a", FP_A, c1, "ok").await.status,
    ];

    assert_eq!(statuses, [StatusCode::SERVICE_UNAVAILABLE; 3]);
    let pool = open_database(&db.path).await.unwrap();
    let device = device_router(pool, default_header());
    let of_b = query(&device, "dev-b", FP_B).await;
    let of_a = query(&device, "dev-a", FP_A).await;
    let acked = ack(&device, "dev-a", FP_A, c1, "error").await;
    assert_eq!(of_b.json(), json(NO_COMMANDS), "nothing was created");
    assert_eq!(ids(&of_a), [c2], "C2 was not marked earlier");
    assert_eq!(of_a.json()["commands"][0]["status"], "sent");
    assert_eq!(
        (acked.status, acked.json()["status"].clone()),
        (StatusCode::OK, Value::from("error")),
        "C1 was still sent"
    );
}

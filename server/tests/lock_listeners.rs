//! Each lock route lives on one listener only, and deleting a device removes
//! its schedules, state and order (#127). TC-070..TC-072.

mod common;

use atalaya_server::Zone;
use axum::http::{Method, StatusCode};
use common::lock::*;
use common::{Db, FP_A, HEADER, NAME, delete, refresh_request, request};

/// TC-070
#[tokio::test]
async fn tc_070_the_device_listener_has_no_panel_lock_route() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let routes = [
        (Method::GET, "lock-schedules", String::new()),
        (Method::PUT, "lock-schedules", set_of(&[NIGHT])),
        (Method::POST, "lock", String::new()),
        (Method::POST, "unlock", String::new()),
        (Method::GET, "lock-state", String::new()),
    ];

    let mut statuses = Vec::new();
    for (method, route, body) in &routes {
        let path = format!("/policies/{DEV_A}/{route}");
        for headers in [vec![(HEADER, FP_A)], vec![]] {
            let mut headers = headers;
            headers.push(("content-type", "application/json"));
            let reply = env
                .device_api(request(method.clone(), &path, &headers, body))
                .await;
            statuses.push(reply.status);
        }
    }
    let (schedules, state, commands) = env.snapshot(DEV_A, FP_A).await;

    assert_eq!(
        (statuses, schedules, state, commands),
        (
            vec![StatusCode::NOT_FOUND; 10],
            common::json(EMPTY_SET),
            empty_state(),
            vec![]
        )
    );
}

/// TC-071
#[tokio::test]
async fn tc_071_the_panel_listener_has_no_device_lock_route() {
    let env = LockEnv::new(mon_noon_winter()).await;
    // Given: the device listener serves the route.
    assert_eq!(
        env.device_schedules(DEV_A, Some(FP_A)).await.status,
        StatusCode::OK
    );

    let with_header = env.panel(device_schedules_request(DEV_A, Some(FP_A))).await;
    let without = env.panel(device_schedules_request(DEV_A, None)).await;

    assert_eq!(
        (with_header.status, without.status),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
}

/// TC-072
#[tokio::test]
async fn tc_072_a_deleted_device_leaves_no_lock_data_and_its_id_starts_clean() {
    let db = Db::migrated().await;
    db.insert_device(
        DEV_A,
        NAME,
        Some(FP_A),
        Some(at_utc("2026-01-01T00:00:00Z")),
        None,
    )
    .await;
    // Mon 2 Feb 2026, 15:00 Madrid.
    let env = LockEnv::on(db, at_utc("2026-02-02T14:00:00Z"), Zone::default_madrid()).await;
    env.put_ok(DEV_A, &allday()).await;
    env.drain(DEV_A, FP_A).await;
    env.unlock(DEV_A).await;
    env.panel(refresh_request(DEV_A, &[], "")).await;

    let deleted = delete(&env.routers.panel, DEV_A).await.status;
    env.tick_at(at_utc("2026-02-02T23:00:30Z")).await;
    env.tick_at(at_utc("2026-02-03T11:00:30Z")).await;
    let leftovers = env.db.tables_with_rows_of(DEV_A).await;
    env.db.cli().enrol(DEV_A, NAME, FP_A);
    let (schedules, state, commands) = env.snapshot(DEV_A, FP_A).await;

    assert_eq!(
        (deleted, leftovers, schedules, state, commands),
        (
            StatusCode::NO_CONTENT,
            Vec::<String>::new(),
            common::json(EMPTY_SET),
            empty_state(),
            vec![]
        )
    );
}

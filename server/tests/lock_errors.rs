//! Database failures (#127): every write is all or nothing and answers `503`;
//! a failed slot-change tick is reported and retried by the next one. Faults
//! are injected at the database boundary with triggers or by closing the
//! pool. TC-069, TC-073..TC-076.

mod common;

use axum::http::{Method, StatusCode};
use common::lock::*;
use common::{FP_A, command_id};
use serde_json::Value;

const FAIL_INSERTS: &str = "CREATE TRIGGER fail_insert BEFORE INSERT ON commands \
     BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";
const REMOVE_FAIL_INSERTS: &str = "DROP TRIGGER fail_insert;";

/// TC-069
#[tokio::test]
async fn tc_069_a_failed_tick_is_reported_and_the_next_one_creates_the_command_once() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.drain(DEV_A, FP_A).await;
    env.db.execute(FAIL_INSERTS).await;

    let failed = env.tick_at(at_utc("2026-01-05T21:00:30Z")).await;
    let panel_answers = env.get_schedules(DEV_A).await.status;
    let device_answers = env.commands(DEV_A, FP_A).await.status;
    env.db.execute(REMOVE_FAIL_INSERTS).await;
    env.tick_at(at_utc("2026-01-05T21:01:30Z")).await;
    env.tick_at(at_utc("2026-01-05T21:02:30Z")).await;
    let created = lock_unlock(&env.commands(DEV_A, FP_A).await);

    let reported: Vec<(String, bool)> = failed
        .failed
        .iter()
        .map(|(device, error)| (device.clone(), error.contains("injected fault")))
        .collect();
    assert_eq!(
        (reported, panel_answers, device_answers, created),
        (
            vec![(DEV_A.to_string(), true)],
            StatusCode::OK,
            StatusCode::OK,
            vec![kind("LOCK", Some("schedule"))]
        )
    );
}

/// TC-073
#[tokio::test]
async fn tc_073_every_panel_route_answers_503_without_a_database() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.db.pool.close().await;

    let statuses = vec![
        env.panel(lock_schedules_request(DEV_A, Method::GET, ""))
            .await
            .status,
        env.panel(lock_schedules_request(
            DEV_A,
            Method::PUT,
            &set_of(&[NIGHT]),
        ))
        .await
        .status,
        env.lock(DEV_A).await.status,
        env.unlock(DEV_A).await.status,
        env.state(DEV_A).await.status,
    ];

    assert_eq!(statuses, vec![StatusCode::SERVICE_UNAVAILABLE; 5]);
}

/// TC-074
#[tokio::test]
async fn tc_074_a_put_that_cannot_write_its_commands_changes_nothing() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;
    env.drain(DEV_A, FP_A).await;
    env.db.execute(FAIL_INSERTS).await;

    let put = env.put_schedules(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.db.execute(REMOVE_FAIL_INSERTS).await;
    let schedules = env.get_schedules(DEV_A).await.json();
    let commands = commands_of(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (put.status, schedules, commands),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            common::json(&set_of(&[NIGHT])),
            vec![]
        )
    );
}

/// TC-075
#[tokio::test]
async fn tc_075_an_unlock_that_cannot_be_inserted_keeps_the_pending_lock() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let lock = command_id(&env.lock(DEV_A).await);
    env.db
        .execute(
            "CREATE TRIGGER fail_unlock BEFORE INSERT ON commands WHEN NEW.type = 'UNLOCK' \
             BEGIN SELECT RAISE(ABORT, 'injected fault'); END;",
        )
        .await;

    let unlock = env.unlock(DEV_A).await;
    env.db.execute("DROP TRIGGER fail_unlock;").await;
    let delivered = common::ids(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (unlock.status, delivered),
        (StatusCode::SERVICE_UNAVAILABLE, vec![lock])
    );
}

/// TC-076
#[tokio::test]
async fn tc_076_an_ack_whose_lock_state_cannot_be_written_is_not_applied() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let lock = command_id(&env.lock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;
    env.db
        .execute(
            "CREATE TRIGGER fail_state_insert BEFORE INSERT ON lock_state \
             BEGIN SELECT RAISE(ABORT, 'injected fault'); END; \
             CREATE TRIGGER fail_state_update BEFORE UPDATE ON lock_state \
             BEGIN SELECT RAISE(ABORT, 'injected fault'); END;",
        )
        .await;

    let failed = env.ack(DEV_A, FP_A, lock, "ok").await;
    let state_after_failure = env.state(DEV_A).await.json()["state"].clone();
    env.db
        .execute("DROP TRIGGER fail_state_insert; DROP TRIGGER fail_state_update;")
        .await;
    let retried = env.ack(DEV_A, FP_A, lock, "ok").await;
    let state_after_retry = env.state(DEV_A).await.json()["state"].clone();

    assert_eq!(
        (
            failed.status,
            state_after_failure,
            retried.status,
            state_after_retry
        ),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Value::from("NORMAL"),
            StatusCode::OK,
            Value::from("LOCKED")
        )
    );
}

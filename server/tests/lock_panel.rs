//! The last lock command and its ack time in the lock state (#130):
//! `GET /policies/{device}/lock-state` gains `last_command`, and an ack
//! stores when it arrived. Also the schedule saves the lock page makes.
//! TC-001..TC-013, TC-020..TC-022.

mod common;

use atalaya_server::Zone;
use axum::http::StatusCode;
use common::lock::*;
use common::{Db, FP_A, NAME, SECOND, ack_body, command_id, delete, refresh_request};
use serde_json::{Value, json};

/// Mon 5 Jan 2026, 12:00 Madrid.
const T0: &str = "2026-01-05T11:00:00Z";

/// The `last_command` of the lock state of `device`.
async fn last_command(env: &LockEnv, device: &str) -> Value {
    env.state(device).await.json()["last_command"].clone()
}

/// `{"id":…,"type":…,"reason":…,"status":…,"created_at":…,"acked_at":…}`.
fn command(
    id: i64,
    kind: &str,
    reason: &str,
    status: &str,
    created_at: i64,
    acked_at: Option<i64>,
) -> Value {
    json!({
        "id": id, "type": kind, "reason": reason, "status": status,
        "created_at": created_at, "acked_at": acked_at,
    })
}

/// Delivers the device's commands over HTTP and returns the id of the one
/// of type `kind`.
async fn deliver(env: &LockEnv, kind: &str) -> i64 {
    commands_of(&env.commands(DEV_A, FP_A).await)
        .iter()
        .find(|c| c["type"] == kind)
        .and_then(|c| c["id"].as_i64())
        .unwrap_or_default()
}

/// TC-001
#[tokio::test]
async fn tc_001_a_device_without_commands_has_a_null_last_command() {
    let env = LockEnv::new(at_utc(T0)).await;

    let reply = env.state(DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            json!({
                "state": "NORMAL", "origin": null, "since": null,
                "desired": "NORMAL", "last_command": null,
            })
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_a_pending_manual_lock_is_the_last_command_without_ack_time() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let id = command_id(&env.lock(DEV_A).await);

    let body = env.state(DEV_A).await.json();

    assert_eq!(
        (
            keys(&body["last_command"]),
            body["state"].clone(),
            body["desired"].clone(),
            body["last_command"].clone()
        ),
        (
            vec![
                "acked_at".to_string(),
                "created_at".to_string(),
                "id".to_string(),
                "reason".to_string(),
                "status".to_string(),
                "type".to_string()
            ],
            Value::from("NORMAL"),
            Value::from("LOCKED"),
            command(id, "LOCK", "manual", "pending", t0, None)
        )
    );
}

/// TC-003
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_003_a_lock_sent_over_the_connection_is_sent_without_ack_time() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    client.expect_nothing(SECOND).await;
    let id = command_id(&env.lock(DEV_A).await);
    client.recv_command(SECOND).await;

    let last = last_command(&env, DEV_A).await;

    assert_eq!(last, command(id, "LOCK", "manual", "sent", t0, None));
}

/// TC-004
#[tokio::test]
async fn tc_004_an_http_ok_ack_stores_its_time() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let id = command_id(&env.lock(DEV_A).await);
    deliver(&env, "LOCK").await;

    env.clock.set(t0 + 5_000);
    env.ack(DEV_A, FP_A, id, "ok").await;
    let body = env.state(DEV_A).await.json();

    assert_eq!(
        body,
        json!({
            "state": "LOCKED", "origin": "MANUAL", "since": t0 + 5_000, "desired": "LOCKED",
            "last_command": command(id, "LOCK", "manual", "ok", t0, Some(t0 + 5_000)),
        })
    );
}

/// TC-005
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_005_an_error_ack_over_the_connection_stores_its_time() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    client.expect_nothing(SECOND).await;
    let id = command_id(&env.lock(DEV_A).await);
    client.recv_command(SECOND).await;

    env.clock.set(t0 + 7_000);
    client.send_text(&ack_body(id, "error")).await;
    eventually(|| async { last_command(&env, DEV_A).await["status"] == "error" }).await;
    let body = env.state(DEV_A).await.json();

    assert_eq!(
        (body["state"].clone(), body["last_command"].clone()),
        (
            Value::from("NORMAL"),
            command(id, "LOCK", "manual", "error", t0, Some(t0 + 7_000))
        )
    );
}

/// TC-006
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_006_repeated_and_rejected_acks_keep_the_stored_ack_time() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let id = command_id(&env.lock(DEV_A).await);
    deliver(&env, "LOCK").await;
    env.clock.set(t0 + 5_000);
    env.ack(DEV_A, FP_A, id, "ok").await;
    let before = last_command(&env, DEV_A).await;

    env.clock.set(t0 + 9_000);
    let repeated = env.ack(DEV_A, FP_A, id, "ok").await.status;
    let contradicted = env.ack(DEV_A, FP_A, id, "error").await.status;
    let mut client = env.connect(DEV_A, FP_A).await;
    client.expect_nothing(SECOND).await;
    client.send_text(&ack_body(id, "ok")).await;
    client.send_text(&ack_body(id, "error")).await;
    // Barrier: a later ack on the same connection is applied after those.
    let refresh = command_id(&env.panel(refresh_request(DEV_A, &[], "")).await);
    client.recv_command(SECOND).await;
    client.send_text(&ack_body(refresh, "ok")).await;
    eventually(|| async {
        env.db
            .commands_with(DEV_A, "REQUEST_LOCATION", "ok")
            .await
            .len()
            == 1
    })
    .await;
    let after = last_command(&env, DEV_A).await;

    assert_eq!(
        (repeated, contradicted, before, after),
        (
            StatusCode::OK,
            StatusCode::CONFLICT,
            command(id, "LOCK", "manual", "ok", t0, Some(t0 + 5_000)),
            command(id, "LOCK", "manual", "ok", t0, Some(t0 + 5_000))
        )
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_the_newest_lock_command_is_the_last_one_whatever_its_reason() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    env.put_ok(DEV_A, &allday()).await;
    let lock = deliver(&env, "LOCK").await;
    env.ack(DEV_A, FP_A, lock, "ok").await;
    env.clock.set(t0 + 1_000);
    let unlock = command_id(&env.unlock(DEV_A).await);

    let last = last_command(&env, DEV_A).await;

    assert_eq!(
        last,
        command(unlock, "UNLOCK", "manual", "pending", t0 + 1_000, None)
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_with_equal_creation_times_the_higher_id_is_the_last_command() {
    let env = LockEnv::new(at_utc(T0)).await;
    env.db
        .execute(
            "INSERT INTO commands (id, device_id, type, reason, status, created_at) VALUES \
             (40, 'dev-a', 'UNLOCK', 'manual', 'pending', 1767610800000), \
             (30, 'dev-a', 'LOCK', 'schedule', 'pending', 1767610800000);",
        )
        .await;

    let last = last_command(&env, DEV_A).await;

    assert_eq!(
        last,
        command(40, "UNLOCK", "manual", "pending", 1_767_610_800_000, None)
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_a_schedule_lock_has_reason_schedule() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    env.put_ok(DEV_A, &allday()).await;

    let last = last_command(&env, DEV_A).await;

    assert_eq!(last["reason"], Value::from("schedule"));
}

/// TC-009
#[tokio::test]
async fn tc_009_voided_and_non_lock_commands_are_never_the_last_command() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let voided = command_id(&env.lock(DEV_A).await);
    env.clock.set(t0 + 1_000);
    let unlock = command_id(&env.unlock(DEV_A).await);
    env.clock.set(t0 + 2_000);
    env.panel(refresh_request(DEV_A, &[], "")).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;

    let last = last_command(&env, DEV_A).await;

    assert_eq!(
        (last, voided != unlock),
        (
            command(unlock, "UNLOCK", "manual", "pending", t0 + 1_000, None),
            true
        )
    );
}

/// TC-010
#[tokio::test]
async fn tc_010_a_command_confirmed_before_this_change_has_no_ack_time() {
    let env = LockEnv::new(at_utc(T0)).await;
    env.db
        .execute(
            "INSERT INTO commands (id, device_id, type, reason, status, created_at) VALUES \
             (70, 'dev-a', 'LOCK', 'manual', 'ok', 1767600000000);",
        )
        .await;

    let last = last_command(&env, DEV_A).await;

    assert_eq!(
        last,
        command(70, "LOCK", "manual", "ok", 1_767_600_000_000, None)
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_a_re_enrolled_device_has_no_last_command() {
    let db = Db::migrated().await;
    db.insert_device(
        DEV_A,
        NAME,
        Some(FP_A),
        Some(at_utc("2026-01-01T00:00:00Z")),
        None,
    )
    .await;
    let env = LockEnv::on(db, at_utc("2026-02-02T14:00:00Z"), Zone::default_madrid()).await;
    env.lock(DEV_A).await;
    // Given: the device has a last command before the deletion.
    assert_eq!(last_command(&env, DEV_A).await["type"], Value::from("LOCK"));

    assert_eq!(
        delete(&env.routers.panel, DEV_A).await.status,
        StatusCode::NO_CONTENT
    );
    env.db.cli().enrol(DEV_A, NAME, FP_A);
    let last = last_command(&env, DEV_A).await;

    assert_eq!(last, Value::Null);
}

/// TC-012
#[tokio::test]
async fn tc_012_an_unknown_device_has_the_same_not_found_answer() {
    let env = LockEnv::new(at_utc(T0)).await;
    let schedules = env.get_schedules(DEV_GONE).await;

    let reply = env.state(DEV_GONE).await;

    assert_eq!(
        (reply.status, reply.body),
        (StatusCode::NOT_FOUND, schedules.body)
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_the_existing_fields_keep_their_meaning_after_lock_and_unlock() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let lock = command_id(&env.lock(DEV_A).await);
    deliver(&env, "LOCK").await;
    env.ack(DEV_A, FP_A, lock, "ok").await;
    env.clock.set(t0 + 3_000);
    let unlock = command_id(&env.unlock(DEV_A).await);
    deliver(&env, "UNLOCK").await;
    env.clock.set(t0 + 4_000);
    env.ack(DEV_A, FP_A, unlock, "ok").await;

    let body = env.state(DEV_A).await.json();

    assert_eq!(
        body,
        json!({
            "state": "NORMAL", "origin": "MANUAL", "since": t0 + 4_000, "desired": "NORMAL",
            "last_command": command(unlock, "UNLOCK", "manual", "ok", t0 + 3_000, Some(t0 + 4_000)),
        })
    );
}

/// The disabled Monday-to-Friday schedule of the feature path.
const DISABLED_NIGHT: &str =
    r#"{"days":["mon","tue","wed","thu","fri"],"start":"22:00","end":"07:00","enabled":false}"#;

/// TC-020: the feature path through both routers.
#[tokio::test]
async fn tc_020_the_feature_path_on_the_server() {
    let t0 = at_utc(T0);
    let env = LockEnv::new(t0).await;
    let mut seen = Vec::new();

    seen.push(env.get_schedules(DEV_A).await.json());
    seen.push(env.state(DEV_A).await.json());
    let shuffled =
        r#"{"days":["fri","mon","wed","tue","thu"],"start":"22:00","end":"07:00","enabled":false}"#;
    seen.push(env.put_schedules(DEV_A, &set_of(&[shuffled])).await.json());
    seen.push(env.get_schedules(DEV_A).await.json());
    let empty_days = r#"{"days":[],"start":"22:00","end":"07:00","enabled":true}"#;
    let rejected = env.put_schedules(DEV_A, &set_of(&[empty_days])).await;
    seen.push(json!([
        rejected.status.as_u16(),
        !rejected.text().is_empty()
    ]));
    seen.push(env.get_schedules(DEV_A).await.json());

    let lock = env.lock(DEV_A).await;
    let lock_id = command_id(&lock);
    seen.push(json!([lock.json()["reason"], lock.json()["status"]]));
    seen.push(env.state(DEV_A).await.json());
    deliver(&env, "LOCK").await;
    env.clock.set(t0 + 5_000);
    env.ack(DEV_A, FP_A, lock_id, "ok").await;
    seen.push(env.state(DEV_A).await.json());

    env.clock.set(t0 + 10_000);
    let unlock = env.unlock(DEV_A).await;
    let unlock_id = command_id(&unlock);
    seen.push(json!([unlock.json()["type"], unlock.json()["reason"]]));
    seen.push(env.state(DEV_A).await.json()["last_command"].clone());
    deliver(&env, "UNLOCK").await;
    env.clock.set(t0 + 12_000);
    env.ack(DEV_A, FP_A, unlock_id, "error").await;
    seen.push(env.state(DEV_A).await.json());

    let saved = common::json(&set_of(&[DISABLED_NIGHT]));
    assert_eq!(
        seen,
        vec![
            common::json(EMPTY_SET),
            json!({"state": "NORMAL", "origin": null, "since": null, "desired": "NORMAL", "last_command": null}),
            saved.clone(),
            saved.clone(),
            json!([400, true]),
            saved,
            json!(["manual", "pending"]),
            json!({
                "state": "NORMAL", "origin": null, "since": null, "desired": "LOCKED",
                "last_command": command(lock_id, "LOCK", "manual", "pending", t0, None),
            }),
            json!({
                "state": "LOCKED", "origin": "MANUAL", "since": t0 + 5_000, "desired": "LOCKED",
                "last_command": command(lock_id, "LOCK", "manual", "ok", t0, Some(t0 + 5_000)),
            }),
            json!(["UNLOCK", "manual"]),
            command(unlock_id, "UNLOCK", "manual", "pending", t0 + 10_000, None),
            json!({
                "state": "LOCKED", "origin": "MANUAL", "since": t0 + 5_000, "desired": "NORMAL",
                "last_command": command(
                    unlock_id, "UNLOCK", "manual", "error", t0 + 10_000, Some(t0 + 12_000)
                ),
            }),
        ]
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_invalid_schedules_are_rejected_and_keep_the_stored_list() {
    let env = LockEnv::new(at_utc(T0)).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;
    let no_days = r#"{"days":[],"start":"22:00","end":"07:00","enabled":true}"#;
    let same = r#"{"days":["mon"],"start":"22:00","end":"22:00","enabled":true}"#;

    let first = env.put_schedules(DEV_A, &set_of(&[no_days])).await;
    let second = env.put_schedules(DEV_A, &set_of(&[same])).await;
    let stored = env.get_schedules(DEV_A).await.json();

    assert_eq!(
        (
            first.status,
            first.text().is_empty(),
            second.status,
            second.text().is_empty(),
            stored
        ),
        (
            StatusCode::BAD_REQUEST,
            false,
            StatusCode::BAD_REQUEST,
            false,
            common::json(&set_of(&[NIGHT]))
        )
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_saving_an_empty_list_clears_the_schedules() {
    let env = LockEnv::new(at_utc(T0)).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;

    env.put_ok(DEV_A, EMPTY_SET).await;
    let stored = env.get_schedules(DEV_A).await.json();

    assert_eq!(stored, common::json(EMPTY_SET));
}

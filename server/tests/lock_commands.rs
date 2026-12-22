//! The lock commands and their delivery (#127): `LOCK`, `UNLOCK` and
//! `RELOAD_LOCK_SCHEDULES` through the HTTP query, the ack and the command
//! connection. TC-017..TC-023.

mod common;

use axum::http::StatusCode;
use common::lock::*;
use common::{FP_A, SECOND, ack_body, command_id, refresh_request};
use serde_json::Value;

/// The command of `type_` in a list, if any.
fn find<'a>(commands: &'a [Value], type_: &str) -> Option<&'a Value> {
    commands.iter().find(|command| command["type"] == type_)
}

/// TC-017
#[tokio::test]
async fn tc_017_a_manual_lock_has_five_fields_at_every_surface() {
    let env = LockEnv::new(mon_noon_winter()).await;

    let created = env.lock(DEV_A).await;
    let id = command_id(&created);
    let delivered = commands_of(&env.commands(DEV_A, FP_A).await);
    let acked = env.ack(DEV_A, FP_A, id, "ok").await;

    let c = created.json();
    let d = delivered.first().cloned().unwrap_or_default();
    let a = acked.json();
    assert_eq!(
        (
            created.status,
            keys(&c),
            (c["type"].clone(), c["reason"].clone(), c["status"].clone()),
            delivered.len(),
            keys(&d),
            (d["id"].clone(), d["status"].clone(), d["reason"].clone()),
            keys(&a),
            (a["id"].clone(), a["status"].clone()),
        ),
        (
            StatusCode::CREATED,
            FIVE_KEYS.map(String::from).to_vec(),
            (
                Value::from("LOCK"),
                Value::from("manual"),
                Value::from("pending")
            ),
            1,
            FIVE_KEYS.map(String::from).to_vec(),
            (Value::from(id), Value::from("sent"), Value::from("manual")),
            FIVE_KEYS.map(String::from).to_vec(),
            (Value::from(id), Value::from("ok")),
        )
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_reload_and_request_location_have_no_reason() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.panel(refresh_request(DEV_A, &[], "")).await;

    let commands = commands_of(&env.commands(DEV_A, FP_A).await);

    let reload = find(&commands, "RELOAD_LOCK_SCHEDULES")
        .cloned()
        .unwrap_or_default();
    let location = find(&commands, "REQUEST_LOCATION")
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        (keys(&reload), reload["status"].clone(), keys(&location)),
        (
            FOUR_KEYS.map(String::from).to_vec(),
            Value::from("sent"),
            FOUR_KEYS.map(String::from).to_vec()
        ),
        "{commands:?}"
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_lock_and_reload_are_pushed_over_the_connection_and_acked_on_it() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    client.expect_nothing(SECOND).await;

    env.lock(DEV_A).await;
    let lock = client.recv_command(SECOND).await.unwrap_or_default();
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    let reload = client.recv_command(SECOND).await.unwrap_or_default();
    let reload_id = reload["id"].as_i64().unwrap_or_default();
    client.send_text(&ack_body(reload_id, "ok")).await;
    client
        .send_text(&ack_body(lock["id"].as_i64().unwrap_or_default(), "ok"))
        .await;
    let locked = eventually(|| async { env.state(DEV_A).await.json()["state"] == "LOCKED" }).await;
    // A repeated ack of a command already `ok` answers it unchanged.
    let reload_after = env.ack(DEV_A, FP_A, reload_id, "ok").await;

    assert_eq!(
        (
            keys(&lock),
            (lock["type"].clone(), lock["status"].clone()),
            keys(&reload),
            (reload["type"].clone(), reload["status"].clone()),
            locked,
            (reload_after.status, reload_after.json()["status"].clone()),
        ),
        (
            FIVE_KEYS.map(String::from).to_vec(),
            (Value::from("LOCK"), Value::from("sent")),
            FOUR_KEYS.map(String::from).to_vec(),
            (Value::from("RELOAD_LOCK_SCHEDULES"), Value::from("sent")),
            true,
            (StatusCode::OK, Value::from("ok")),
        )
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_pending_lock_commands_are_delivered_when_the_connection_opens() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.lock(DEV_A).await;

    let mut client = env.connect(DEV_A, FP_A).await;
    let first = client.recv_command(SECOND).await;
    let second = client.recv_command(SECOND).await;
    client.close().await;
    let mut again = env.connect(DEV_A, FP_A).await;
    let third = again.recv_command(SECOND).await;

    let mut types: Vec<(Value, Value)> = [first, second]
        .into_iter()
        .flatten()
        .map(|command| (command["type"].clone(), command["status"].clone()))
        .collect();
    types.sort_by_key(|(kind, _)| kind.to_string());
    assert_eq!(
        (types, third),
        (
            vec![
                (Value::from("LOCK"), Value::from("sent")),
                (Value::from("RELOAD_LOCK_SCHEDULES"), Value::from("sent")),
            ],
            None
        )
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_an_annulled_lock_is_never_delivered_and_its_ack_is_unknown() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let lock = command_id(&env.lock(DEV_A).await);
    let unlock = command_id(&env.unlock(DEV_A).await);

    let delivered = common::ids(&env.commands(DEV_A, FP_A).await);
    let annulled = env.ack(DEV_A, FP_A, lock, "ok").await;
    let unknown = env.ack(DEV_A, FP_A, 999_999, "ok").await;

    assert_eq!(
        (
            delivered,
            annulled.status,
            annulled.content_type.clone(),
            annulled.body.clone()
        ),
        (
            vec![unlock],
            StatusCode::NOT_FOUND,
            unknown.content_type,
            unknown.body
        )
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_only_a_pending_lock_is_annulled() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let done = command_id(&env.lock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;
    env.ack(DEV_A, FP_A, done, "ok").await;
    let sent = command_id(&env.lock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;

    env.unlock(DEV_A).await;
    let sent_ack = env.ack(DEV_A, FP_A, sent, "ok").await;
    let done_ack = env.ack(DEV_A, FP_A, done, "ok").await;

    assert_eq!(
        (sent_ack.status, done_ack.status),
        (StatusCode::OK, StatusCode::OK)
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_a_slot_change_does_not_duplicate_a_pending_lock() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    env.drain(DEV_A, FP_A).await;
    env.lock(DEV_A).await;

    env.tick_at(at_utc("2026-01-05T21:00:30Z")).await;

    let received = lock_unlock(&env.commands(DEV_A, FP_A).await);
    assert_eq!(received, vec![kind("LOCK", Some("manual"))]);
}

//! The server side of the whole high-frequency tracking path (#238, part of
//! #146): the panel activates, the device receives the notice, reads its
//! state, confirms, sends its high-frequency fixes and its `anti_theft`
//! sample, and the panel reads them; then a renewal and a deactivation.
//! Both routers in process, manual clock. TC-024..TC-026.

mod common;

use axum::http::StatusCode;
use common::anti_theft::{activated, at, current, deactivate, history, ok, renew, status};
use common::lock::{DEV_A, LockEnv, commands_of};
use common::notice::{NOTICE, only_notices};
use common::{FP_A, Reply, batch, get, range_path, samples_only};
use serde_json::{Value, json};

/// The time of the activation.
const T: i64 = 1_800_000_000_000;
/// The time of the renewal, `T + 10 min`.
const T_RENEW: i64 = 1_800_000_600_000;
/// The time of the deactivation, `T + 20 min`.
const T_OFF: i64 = 1_800_001_200_000;

fn high_frequency_fixes() -> Vec<Value> {
    (0..4)
        .map(|n| {
            json!({
                "id": format!("fx-path-{n}"), "lat": 10.0, "lon": 20.0, "acc": 5.0,
                "ts": T + 30_000 * (n + 1), "prov": "gps",
            })
        })
        .collect()
}

fn sample(id: &str, ts: i64, state: &str) -> Value {
    json!({
        "id": id, "ts": ts,
        "battery": {"level": 80, "charging": false},
        "network": {"type": "wifi", "signal": -60},
        "tracking": {"state": state},
    })
}

async fn post_batch(env: &LockEnv, body: &str) -> Reply {
    env.device_api(common::fix_request(DEV_A, Some(FP_A), body))
        .await
}

async fn panel_status(env: &LockEnv) -> Value {
    env.panel(get(&format!("/status/{DEV_A}"), &[]))
        .await
        .json()
}

async fn range_ts(env: &LockEnv) -> Vec<i64> {
    let body = env
        .panel(get(&range_path(DEV_A, T, T + 3_600_000), &[]))
        .await
        .json();
    common::fix_ts(&body)
}

/// What the device sees and does after a change: its notices (the
/// `RELOAD_ANTI_THEFT` of #242 aside), its state, and the status of its `ok`
/// ack of the notice.
async fn device_follows(env: &LockEnv) -> (Vec<(Value, Value)>, i64, Value, StatusCode) {
    let commands = only_notices(&commands_of(&env.commands(DEV_A, FP_A).await));
    let id = commands
        .first()
        .and_then(|command| command["id"].as_i64())
        .unwrap_or(0);
    let state = status(env, DEV_A, Some(FP_A)).await.json();
    let acked = env.ack(DEV_A, FP_A, id, "ok").await.status;
    let seen = commands
        .iter()
        .map(|command| (command["type"].clone(), command["status"].clone()))
        .collect();
    (seen, id, state, acked)
}

fn one_notice() -> Vec<(Value, Value)> {
    vec![(json!(NOTICE), json!("sent"))]
}

/// Part 1 done: activated at `T`, notice confirmed, the batch sent.
async fn part_1() -> (LockEnv, i64) {
    let env = LockEnv::new(T).await;
    assert!(
        env.drain(DEV_A, FP_A).await.is_empty(),
        "no commands at first"
    );
    activated(&env, DEV_A).await;
    let (commands, id, _, acked) = device_follows(&env).await;
    assert_eq!((commands, acked), (one_notice(), StatusCode::OK), "part 1");
    let body = batch(
        &high_frequency_fixes(),
        &[sample("sm-path-0", T, "anti_theft")],
    );
    assert_eq!(post_batch(&env, &body).await.status, StatusCode::OK);
    (env, id)
}

/// TC-024
#[tokio::test]
async fn tc_024_activation_notice_state_ack_batch_and_panel_reads() {
    let env = LockEnv::new(T).await;
    let drained: Vec<Value> = env.drain(DEV_A, FP_A).await;
    activated(&env, DEV_A).await;

    let (commands, _, state, acked) = device_follows(&env).await;
    let body = batch(
        &high_frequency_fixes(),
        &[sample("sm-path-0", T, "anti_theft")],
    );
    let confirmed = post_batch(&env, &body).await.json();
    let fixes = range_ts(&env).await;
    let tracking = panel_status(&env).await["sample"]["tracking"].clone();

    assert_eq!(
        (drained, commands, state, acked, confirmed, fixes, tracking),
        (
            vec![],
            one_notice(),
            json!({"active": true, "ends_at": 1_800_003_600_000_i64}),
            StatusCode::OK,
            json!({
                "fixes": ["fx-path-0", "fx-path-1", "fx-path-2", "fx-path-3"],
                "samples": ["sm-path-0"]
            }),
            vec![
                1_800_000_030_000,
                1_800_000_060_000,
                1_800_000_090_000,
                1_800_000_120_000
            ],
            json!({"state": "anti_theft"})
        )
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_a_renewal_sends_a_new_notice_and_the_device_sees_the_new_end() {
    let (env, first) = part_1().await;
    at(&env, T_RENEW);

    let renewed = ok(renew(&env, DEV_A).await).await;
    let (commands, id, state, acked) = device_follows(&env).await;
    let events: Vec<Value> = renewed["events"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|event| event["type"].clone())
        .collect();

    assert_eq!(
        (
            renewed["ends_at"].clone(),
            events,
            commands,
            id != first,
            state,
            acked
        ),
        (
            json!(1_800_004_200_000_i64),
            vec![json!("ACTIVATED"), json!("RENEWED")],
            one_notice(),
            true,
            json!({"active": true, "ends_at": 1_800_004_200_000_i64}),
            StatusCode::OK
        )
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_a_deactivation_sends_a_notice_and_keeps_the_fixes() {
    let (env, _) = part_1().await;
    at(&env, T_RENEW);
    ok(renew(&env, DEV_A).await).await;
    env.drain(DEV_A, FP_A).await;
    at(&env, T_OFF);

    let off = ok(deactivate(&env, DEV_A).await).await;
    let (commands, _, state, acked) = device_follows(&env).await;
    let moving = post_batch(
        &env,
        &samples_only(&[sample("sm-path-1", T_OFF + 1_000, "moving")]),
    )
    .await
    .status;
    let tracking = panel_status(&env).await["sample"]["tracking"].clone();
    let fixes = range_ts(&env).await;
    let vigente = current(&env, DEV_A).await.json();
    let listed = history(&env, DEV_A).await.json()["activations"]
        .as_array()
        .map(Vec::len);

    assert_eq!(
        (
            off["end_reason"].clone(),
            commands,
            state,
            acked,
            moving,
            tracking,
            fixes,
            vigente,
            listed
        ),
        (
            json!("DEACTIVATED"),
            one_notice(),
            json!({"active": false, "ends_at": null}),
            StatusCode::OK,
            StatusCode::OK,
            json!({"state": "moving"}),
            vec![
                1_800_000_030_000,
                1_800_000_060_000,
                1_800_000_090_000,
                1_800_000_120_000
            ],
            json!({"activation": null}),
            Some(1)
        )
    );
}

//! What the device information never does (#263, server part of #204): no
//! anti-theft notice, reload, event, alert or message job, and no change to
//! the device's contact or state. Both routers in process with a manual
//! clock. TC-039, TC-040.

mod common;

use std::collections::BTreeMap;

use common::anti_theft::{T0, activated, at, counts, history};
use common::device_info::*;
use common::lock::{DEV_A, LockEnv};
use common::{FP_A, VALID, get, post};
use serde_json::Value;

const MIN: i64 = 60_000;

/// The number of commands of `dev-a` per type.
async fn by_type(env: &LockEnv) -> BTreeMap<String, usize> {
    let mut counted = BTreeMap::new();
    for command in env.db.commands(DEV_A).await {
        *counted.entry(command.kind).or_insert(0) += 1;
    }
    counted
}

/// Everything an anti-theft notice or alert would change: activations and
/// events, the history, the alerts and every table but the devices (their
/// contact), the commands and the two of this change.
async fn alerts_state(env: &LockEnv) -> (Value, Value, (i64, i64), BTreeMap<String, Vec<String>>) {
    let mut rows = env.db.all_rows().await;
    for table in [
        "devices",
        "commands",
        "device_info_requests",
        "device_info_replies",
    ] {
        rows.remove(table);
    }
    (
        history(env, DEV_A).await.json(),
        env.panel(get("/anti-theft/dev-a/alerts", &[])).await.json(),
        counts(&env.db.path).await,
        rows,
    )
}

/// TC-039
#[tokio::test]
async fn tc_039_requests_replies_and_error_acks_create_only_info_commands() {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;
    env.drain(DEV_A, FP_A).await;
    let before = by_type(&env).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    asked(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;

    let mut added = by_type(&env).await;
    for (kind, count) in &before {
        if let Some(now) = added.get_mut(kind) {
            *now -= count;
        }
    }
    added.retain(|_, count| *count > 0);

    assert_eq!(
        added,
        BTreeMap::from([(INFO.to_string(), 1)]),
        "before: {before:?}"
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_requests_replies_and_error_acks_record_no_event_nor_alert() {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;
    env.drain(DEV_A, FP_A).await;
    let before = alerts_state(&env).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    asked(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;

    assert_eq!(alerts_state(&env).await, before);
}

/// TC-040
#[tokio::test]
async fn tc_040_the_device_state_of_the_panel_is_the_same_before_and_after_a_reply() {
    let env = LockEnv::new(T0).await;
    activated(&env, DEV_A).await;
    post(&env.routers.device, DEV_A, Some(FP_A), VALID).await;
    let before = (
        env.panel(get("/status/dev-a", &[])).await.json(),
        env.db.stored(DEV_A).await,
    );
    at(&env, T0 + MIN);

    answer_current(&env, DEV_A, FP_A).await;

    assert_eq!(
        (
            env.panel(get("/status/dev-a", &[])).await.json(),
            env.db.stored(DEV_A).await
        ),
        before
    );
}

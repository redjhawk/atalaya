//! The panel's reads of the device information (#263, server part of #204):
//! `GET /anti-theft/{device}/device-info` (current request and last reply)
//! and `GET /anti-theft/{device}/device-info/replies` (newest first), equal
//! to what each operation returned, with headers ignored, and the activation
//! objects unchanged. Both routers in process with a manual clock.
//! TC-041..TC-046.

mod common;

use axum::http::StatusCode;
use common::anti_theft::{T0, activated, at, current, deactivate, history, id_of, ok};
use common::device_info::*;
use common::lock::{DEV_A, LockEnv, keys};
use common::{FP_A, HEADER};
use serde_json::{Value, json};

const MIN: i64 = 60_000;

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

fn field(list: &[Value], key: &str) -> Vec<Value> {
    list.iter().map(|item| item[key].clone()).collect()
}

/// TC-041
#[tokio::test]
async fn tc_041_a_new_device_has_no_request_and_no_reply() {
    let env = env().await;

    let reply = info_reply(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({"request": null, "reply": null}))
    );
}

/// TC-041
#[tokio::test]
async fn tc_041_a_new_device_has_an_empty_reply_list() {
    let env = env().await;

    let reply = replies_reply(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({"replies": []}))
    );
}

/// TC-042
#[tokio::test]
async fn tc_042_the_current_request_is_pending_while_the_last_reply_is_the_older_one() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    let first = answer_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    let second = asked(&env, DEV_A).await;

    assert_eq!(
        info(&env, DEV_A).await,
        json!({"request": second, "reply": first})
    );
}

/// TC-042
#[tokio::test]
async fn tc_042_with_the_same_request_time_the_higher_id_is_current() {
    let env = env().await;
    activated(&env, DEV_A).await;
    fail_current(&env, DEV_A, FP_A).await;

    let second = asked(&env, DEV_A).await;

    assert_eq!(current_request(&env, DEV_A).await, second);
}

/// TC-042
#[tokio::test]
async fn tc_042_with_the_same_reception_time_the_higher_id_is_the_last_reply() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    asked(&env, DEV_A).await;

    let second = answer_current(&env, DEV_A, FP_A).await;

    assert_eq!(last_reply(&env, DEV_A).await, second);
}

/// Three replies at `T0 + 1, 4, 7 min`: under the first activation, under
/// the second, and after the mode ended. Returns the env and the two
/// activation ids.
async fn three_replies() -> (LockEnv, i64, i64) {
    let env = env().await;
    let first = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 2 * MIN);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 3 * MIN);
    let second = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    at(&env, T0 + 4 * MIN);
    answer_current(&env, DEV_A, FP_A).await;
    at(&env, T0 + 5 * MIN);
    asked(&env, DEV_A).await;
    at(&env, T0 + 6 * MIN);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 7 * MIN);
    answer_current(&env, DEV_A, FP_A).await;
    (env, first, second)
}

/// TC-043
#[tokio::test]
async fn tc_043_the_replies_are_listed_newest_first_with_their_activations() {
    let (env, first, second) = three_replies().await;

    let listed = replies(&env, DEV_A).await;

    assert_eq!(
        (
            field(&listed, "received_at"),
            field(&listed, "activation_id")
        ),
        (
            vec![json!(T0 + 7 * MIN), json!(T0 + 4 * MIN), json!(T0 + MIN)],
            vec![Value::Null, json!(second), json!(first)]
        )
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_the_ids_of_the_list_decrease() {
    let (env, _, _) = three_replies().await;

    let ids: Vec<i64> = replies(&env, DEV_A)
        .await
        .iter()
        .filter_map(|reply| reply["id"].as_i64())
        .collect();

    assert!(
        ids.len() == 3 && ids[0] > ids[1] && ids[1] > ids[2],
        "{ids:?}"
    );
}

/// TC-042, TC-043: the last reply of a closed activation is still shown.
#[tokio::test]
async fn tc_043_the_last_reply_is_the_first_of_the_list() {
    let (env, _, _) = three_replies().await;

    assert_eq!(
        Some(last_reply(&env, DEV_A).await),
        replies(&env, DEV_A).await.first().cloned()
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_replies_received_at_the_same_time_list_the_higher_id_first() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    let first = answer_current(&env, DEV_A, FP_A).await;
    asked(&env, DEV_A).await;
    let second = answer_current(&env, DEV_A, FP_A).await;

    assert_eq!(replies(&env, DEV_A).await, vec![second, first]);
}

/// TC-044
#[tokio::test]
async fn tc_044_the_query_shows_what_each_operation_returned() {
    let env = env().await;
    let mut differing = Vec::new();

    activated(&env, DEV_A).await;
    let pending = current_request(&env, DEV_A).await;
    if pending["status"] != json!("pending") {
        differing.push(("activation", pending.clone()));
    }
    at(&env, T0 + MIN);
    let command = deliver_info(&env, DEV_A, FP_A).await;
    env.ack(DEV_A, FP_A, command, "ok").await;
    if current_request(&env, DEV_A).await != pending {
        differing.push(("ok ack", current_request(&env, DEV_A).await));
    }
    at(&env, T0 + 2 * MIN);
    let reply = answer_current(&env, DEV_A, FP_A).await;
    if last_reply(&env, DEV_A).await != reply {
        differing.push(("reply", last_reply(&env, DEV_A).await));
    }
    at(&env, T0 + 3 * MIN);
    let created = asked(&env, DEV_A).await;
    if current_request(&env, DEV_A).await != created {
        differing.push(("panel request", current_request(&env, DEV_A).await));
    }
    let voiding = answer_current(&env, DEV_A, FP_A).await;
    if replies(&env, DEV_A).await.first() != Some(&voiding) {
        differing.push(("void by reply", json!(replies(&env, DEV_A).await)));
    }
    at(&env, T0 + 4 * MIN);
    let failed = asked(&env, DEV_A).await["id"].clone();
    fail_current(&env, DEV_A, FP_A).await;
    let shown = current_request(&env, DEV_A).await;
    if (shown["id"].clone(), shown["status"].clone()) != (failed, json!("error")) {
        differing.push(("error ack", shown));
    }

    assert!(differing.is_empty(), "the query differs: {differing:#?}");
}

/// TC-045
#[tokio::test]
async fn tc_045_any_header_gives_the_same_answers_and_changes_nothing() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    env.db.set_last_contact(DEV_A, Some(T0 - MIN)).await;

    let mut seen = Vec::new();
    for headers in [vec![], vec![(HEADER, FP_A)], vec![("x-junk", "junk")]] {
        let shown = env.panel(info_request(DEV_A, &headers)).await;
        let listed = env.panel(replies_request(DEV_A, &headers)).await;
        seen.push((shown.status, shown.json(), listed.status, listed.json()));
    }
    seen.dedup();

    assert_eq!(
        (seen.len(), env.db.last_contact(DEV_A).await),
        (1, Some(T0 - MIN))
    );
}

const SIX_KEYS: [&str; 6] = [
    "ended_at",
    "end_reason",
    "ends_at",
    "events",
    "id",
    "started_at",
];

fn six_keys() -> Vec<String> {
    let mut keys = SIX_KEYS.map(String::from).to_vec();
    keys.sort();
    keys
}

/// TC-046
#[tokio::test]
async fn tc_046_the_vigente_activation_keeps_its_six_fields() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    asked(&env, DEV_A).await;

    let activation = current(&env, DEV_A).await.json()["activation"].clone();

    assert_eq!(keys(&activation), six_keys());
}

/// TC-046
#[tokio::test]
async fn tc_046_the_history_activations_keep_their_six_fields() {
    let (env, _, _) = three_replies().await;

    let listed = history(&env, DEV_A).await.json()["activations"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    assert_eq!(
        listed.iter().map(keys).collect::<Vec<_>>(),
        vec![six_keys(), six_keys()]
    );
}

//! The `ANTI_THEFT_CHANGED` notice (#238, part of #146): which anti-theft
//! changes create it, the rule of one pending notice, atomicity with the
//! change, delivery over the command connection and HTTP, its ack, and its
//! independence from the other command types and devices. Both routers of
//! one server run in process on a temporary database with a manual clock.
//! TC-001..TC-007, TC-011..TC-014, TC-073.
//! The locator cases TC-027 to TC-072 belong to the locator component, not
//! to this server change, so no server test covers them.

mod common;

use axum::http::{Method, StatusCode};
use common::anti_theft::{
    EVENT_FAULT, HOUR, REMOVE_EVENT_FAULT, activate, activated, at, counts, deactivate, ok, renew,
    status, stored_activations, stored_events,
};
use common::lock::{DEV_A, DEV_B, LockEnv, commands_of, eventually, keys};
use common::notice::*;
use common::{D, FP_A, FP_B, SECOND, ack_body, delete, policy, put_policy, refresh, reply_owned};
use common::{request, seed_typed_command};
use serde_json::{Value, json};

/// `T` of the test cases: the contract's example time.
const T: i64 = 1_800_000_000_000;
/// `T + 10 min`.
const T_10M: i64 = 1_800_000_600_000;
/// `T + 20 min`.
const T_20M: i64 = 1_800_001_200_000;

async fn env() -> LockEnv {
    LockEnv::new(T).await
}

/// `dev-a` activated by the panel at `T` and its notice confirmed `ok`.
async fn confirmed_activation() -> LockEnv {
    let env = env().await;
    activated(&env, DEV_A).await;
    confirm_all(&env, DEV_A, FP_A).await;
    assert_eq!(
        notices_in(&env, DEV_A, "ok").await.len(),
        1,
        "the activation leaves one notice to confirm"
    );
    env
}

// ---------------------------------------------------------------------------
// Which changes create the notice
// ---------------------------------------------------------------------------

/// TC-001
#[tokio::test]
async fn tc_001_a_panel_activation_gives_the_device_one_notice_with_four_fields() {
    let env = env().await;
    activated(&env, DEV_A).await;

    let commands = only_notices(&commands_of(&env.commands(DEV_A, FP_A).await));
    let seen: Vec<(Vec<String>, Value, Value, Value)> = commands
        .iter()
        .map(|command| {
            (
                keys(command),
                command["type"].clone(),
                command["status"].clone(),
                command["created_at"].clone(),
            )
        })
        .collect();

    assert_eq!(
        seen,
        vec![(
            vec![
                "created_at".to_string(),
                "id".to_string(),
                "status".to_string(),
                "type".to_string()
            ],
            json!("ANTI_THEFT_CHANGED"),
            json!("sent"),
            json!(1_800_000_000_000_i64)
        )]
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_activating_again_over_a_vigente_one_creates_no_notice() {
    let env = confirmed_activation().await;
    at(&env, T_10M);

    let again = activate(&env, DEV_A).await.status;

    assert_eq!(
        (again, notice_count(&env, DEV_A).await),
        (StatusCode::OK, 1)
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_a_renewal_creates_a_new_notice_and_the_device_sees_the_new_end() {
    let env = confirmed_activation().await;
    let first = only_notice(&env, DEV_A).await;
    at(&env, T_10M);

    ok(renew(&env, DEV_A).await).await;
    let ids = notice_ids(&env, DEV_A).await;
    let state = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (ids.len(), ids.last() != Some(&first), state),
        (
            2,
            true,
            json!({ "active": true, "ends_at": 1_800_004_200_000_i64 })
        )
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_each_confirmed_renewal_creates_its_own_notice() {
    let env = confirmed_activation().await;
    at(&env, T_10M);
    ok(renew(&env, DEV_A).await).await;
    confirm_all(&env, DEV_A, FP_A).await;
    at(&env, T_20M);
    ok(renew(&env, DEV_A).await).await;

    let mut ids = notice_ids(&env, DEV_A).await;
    let total = ids.len();
    ids.dedup();

    assert_eq!((total, ids.len()), (3, 3));
}

/// TC-004
#[tokio::test]
async fn tc_004_a_deactivation_creates_a_new_notice_and_the_device_sees_inactive() {
    let env = confirmed_activation().await;
    at(&env, T_10M);

    ok(deactivate(&env, DEV_A).await).await;
    let pending = notices_in(&env, DEV_A, "pending").await.len();
    let state = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (notice_count(&env, DEV_A).await, pending, state),
        (2, 1, json!({ "active": false, "ends_at": null }))
    );
}

// ---------------------------------------------------------------------------
// One pending notice
// ---------------------------------------------------------------------------

/// TC-005
#[tokio::test]
async fn tc_005_chained_changes_of_an_offline_device_leave_one_pending_notice() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T_10M);
    ok(renew(&env, DEV_A).await).await;
    at(&env, T_20M);
    ok(deactivate(&env, DEV_A).await).await;

    let stored: Vec<String> = notices(&env, DEV_A)
        .await
        .into_iter()
        .map(|command| command.status)
        .collect();

    assert_eq!(stored, vec!["pending".to_string()]);
}

/// TC-005
#[tokio::test]
async fn tc_005_once_confirmed_the_next_change_creates_a_new_pending_notice() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T_10M);
    ok(renew(&env, DEV_A).await).await;
    confirm_all(&env, DEV_A, FP_A).await;
    at(&env, T_20M);
    ok(renew(&env, DEV_A).await).await;

    let stored: Vec<String> = notices(&env, DEV_A)
        .await
        .into_iter()
        .map(|command| command.status)
        .collect();

    assert_eq!(stored, vec!["ok".to_string(), "pending".to_string()]);
}

/// TC-006
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_006_concurrent_activations_and_renewals_leave_one_pending_notice() {
    let env = env().await;
    let mut tasks = Vec::new();
    for n in 0..15 {
        let action = if n % 3 == 2 { "renew" } else { "activate" };
        tasks.push(tokio::spawn(reply_owned(
            env.routers.panel.clone(),
            request(
                Method::POST,
                &format!("/anti-theft/{DEV_A}/{action}"),
                &[],
                "",
            ),
        )));
    }
    for task in tasks {
        task.await.unwrap();
    }

    let activated_events = stored_events(&env.db.path, DEV_A)
        .await
        .into_iter()
        .filter(|(kind, _, _)| kind == "ACTIVATED")
        .count();
    let activations = stored_activations(&env.db.path, DEV_A).await.len();
    let pending = notices_in(&env, DEV_A, "pending").await.len();

    assert_eq!((activations, activated_events, pending), (1, 1, 1));
}

// ---------------------------------------------------------------------------
// Atomicity
// ---------------------------------------------------------------------------

/// TC-007
#[tokio::test]
async fn tc_007_an_activation_whose_notice_cannot_be_stored_is_503_and_leaves_nothing() {
    let env = env().await;
    env.db.execute(COMMAND_FAULT).await;

    let reply = activate(&env, DEV_A).await;
    env.db.execute(REMOVE_COMMAND_FAULT).await;

    assert_eq!(
        (
            reply.status,
            counts(&env.db.path).await,
            notice_count(&env, DEV_A).await
        ),
        (StatusCode::SERVICE_UNAVAILABLE, (0, 0), 0)
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_a_renewal_whose_notice_cannot_be_stored_is_503_and_changes_nothing() {
    let env = confirmed_activation().await;
    let before = (
        stored_activations(&env.db.path, DEV_A).await,
        stored_events(&env.db.path, DEV_A).await,
    );
    at(&env, T_10M);
    env.db.execute(COMMAND_FAULT).await;

    let reply = renew(&env, DEV_A).await;
    env.db.execute(REMOVE_COMMAND_FAULT).await;
    let after = (
        stored_activations(&env.db.path, DEV_A).await,
        stored_events(&env.db.path, DEV_A).await,
    );

    assert_eq!(
        (
            reply.status,
            after == before,
            notice_count(&env, DEV_A).await
        ),
        (StatusCode::SERVICE_UNAVAILABLE, true, 1)
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_a_deactivation_whose_notice_cannot_be_stored_is_503_and_changes_nothing() {
    let env = confirmed_activation().await;
    at(&env, T_10M);
    env.db.execute(COMMAND_FAULT).await;

    let reply = deactivate(&env, DEV_A).await;
    env.db.execute(REMOVE_COMMAND_FAULT).await;
    let state = status(&env, DEV_A, Some(FP_A)).await.json();
    let events = stored_events(&env.db.path, DEV_A).await.len();

    assert_eq!(
        (reply.status, state, events, notice_count(&env, DEV_A).await),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({ "active": true, "ends_at": 1_800_003_600_000_i64 }),
            1,
            1
        )
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_an_activation_whose_event_cannot_be_stored_leaves_no_notice() {
    let env = env().await;
    env.db.execute(EVENT_FAULT).await;

    let reply = activate(&env, DEV_A).await;
    env.db.execute(REMOVE_EVENT_FAULT).await;

    assert_eq!(
        (reply.status, notice_count(&env, DEV_A).await),
        (StatusCode::SERVICE_UNAVAILABLE, 0)
    );
}

// ---------------------------------------------------------------------------
// Delivery and ack
// ---------------------------------------------------------------------------

/// TC-011
#[tokio::test]
async fn tc_011_with_the_connection_open_the_notice_arrives_within_one_second() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;

    activated(&env, DEV_A).await;
    let arrived = recv_notice(&mut client).await;
    let stored = notices(&env, DEV_A).await;

    assert_eq!(
        (
            arrived.map(|command| (command["type"].clone(), command["status"].clone())),
            stored
                .iter()
                .map(|command| command.status.as_str())
                .collect::<Vec<_>>()
        ),
        (
            Some((json!("ANTI_THEFT_CHANGED"), json!("sent"))),
            vec!["sent"]
        )
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_an_ok_ack_over_the_connection_confirms_the_notice() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    activated(&env, DEV_A).await;
    let arrived = recv_notice(&mut client)
        .await
        .expect("the notice arrives on the connection");
    let id = arrived["id"].as_i64().unwrap_or_default();

    client.send_text(&ack_body(id, "ok")).await;
    let confirmed = eventually(|| async { notices_in(&env, DEV_A, "ok").await.len() == 1 }).await;

    assert!(confirmed, "the notice must become ok");
}

/// TC-012
#[tokio::test]
async fn tc_012_a_pending_notice_arrives_when_the_connection_opens() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let id = only_notice(&env, DEV_A).await;

    let mut client = env.connect(DEV_A, FP_A).await;
    let arrived = recv_notice(&mut client).await;
    // The server commits `sent` after writing the message; wait for that commit.
    let sent = eventually(|| async { notices_in(&env, DEV_A, "sent").await.len() == 1 }).await;

    assert_eq!(
        (
            arrived.map(|command| (command["id"].clone(), command["type"].clone())),
            sent
        ),
        (Some((json!(id), json!("ANTI_THEFT_CHANGED"))), true)
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_a_pending_notice_is_listed_sent_and_an_http_ok_confirms_it() {
    let env = env().await;
    activated(&env, DEV_A).await;

    let listed = only_notices(&commands_of(&env.commands(DEV_A, FP_A).await));
    let id = listed
        .first()
        .and_then(|command| command["id"].as_i64())
        .unwrap_or_default();
    let acked = env.ack(DEV_A, FP_A, id, "ok").await.status;

    assert_eq!(
        (
            listed
                .iter()
                .map(|command| (command["type"].clone(), command["status"].clone()))
                .collect::<Vec<_>>(),
            acked,
            notices_in(&env, DEV_A, "ok").await.len()
        ),
        (
            vec![(json!("ANTI_THEFT_CHANGED"), json!("sent"))],
            StatusCode::OK,
            1
        )
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_an_http_error_ack_leaves_the_notice_in_error() {
    let env = env().await;
    activated(&env, DEV_A).await;
    commands_of(&env.commands(DEV_A, FP_A).await);
    let id = only_notice(&env, DEV_A).await;

    let acked = env.ack(DEV_A, FP_A, id, "error").await.status;

    assert_eq!(
        (acked, notices_in(&env, DEV_A, "error").await.len()),
        (StatusCode::OK, 1)
    );
}

// ---------------------------------------------------------------------------
// Other command types and other devices
// ---------------------------------------------------------------------------

/// TC-013
#[tokio::test]
async fn tc_013_a_pending_notice_does_not_block_a_location_request() {
    let env = env().await;
    activated(&env, DEV_A).await;
    assert_eq!(notices_in(&env, DEV_A, "pending").await.len(), 1);

    let reply = refresh(&env.routers.panel, DEV_A).await;

    assert_eq!(
        (
            reply.status,
            env.db
                .commands_with(DEV_A, "REQUEST_LOCATION", "pending")
                .await
                .len()
        ),
        (StatusCode::CREATED, 1)
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_a_pending_location_request_does_not_block_the_notice() {
    let env = env().await;
    let refreshed = refresh(&env.routers.panel, DEV_A).await.status;

    activated(&env, DEV_A).await;

    assert_eq!(
        (refreshed, notices_in(&env, DEV_A, "pending").await.len()),
        (StatusCode::CREATED, 1)
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_a_pending_call_policy_update_does_not_block_the_notice() {
    let env = env().await;
    seed_typed_command(&env.db.path, 900, DEV_A, "UPDATE_CALL_POLICY", "pending", T).await;

    activated(&env, DEV_A).await;

    assert_eq!(notices_in(&env, DEV_A, "pending").await.len(), 1);
}

/// TC-013
#[tokio::test]
async fn tc_013_a_pending_notice_does_not_block_a_call_policy_update() {
    let env = env().await;
    activated(&env, DEV_A).await;

    let put = put_policy(
        &env.routers.panel,
        DEV_A,
        &policy("EXPLICIT_LIST", &["+15555550101"], "ES"),
    )
    .await
    .status;

    assert_eq!(
        (
            put,
            env.db
                .commands_with(DEV_A, "UPDATE_CALL_POLICY", "pending")
                .await
                .len(),
            notices_in(&env, DEV_A, "pending").await.len()
        ),
        (StatusCode::OK, 1, 1)
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_an_activation_of_one_device_gives_another_no_command() {
    let env = env().await;
    activated(&env, DEV_A).await;

    let other = commands_of(&env.commands(DEV_B, FP_B).await);
    let own = notice_count(&env, DEV_A).await;

    assert_eq!((other, own), (vec![], 1));
}

/// TC-014
#[tokio::test]
async fn tc_014_deleting_the_device_removes_its_notices() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let before = notice_count(&env, DEV_A).await;
    env.db.set_last_contact(DEV_A, Some(T - 8 * D)).await;

    let deleted = delete(&env.routers.panel, DEV_A).await.status;

    assert_eq!(
        (before, deleted, notice_count(&env, DEV_A).await),
        (1, StatusCode::NO_CONTENT, 0)
    );
}

// ---------------------------------------------------------------------------
// The device's own activation (#150)
// ---------------------------------------------------------------------------

/// TC-073
#[tokio::test]
async fn tc_073_a_device_activation_sends_one_notice_within_one_second() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;

    let created = device_activate(&env, DEV_A, FP_A).await.status;
    let arrived = recv_notice(&mut client).await;

    assert_eq!(
        (
            created,
            arrived.map(|command| command["type"].clone()),
            notice_count(&env, DEV_A).await
        ),
        (StatusCode::CREATED, Some(json!("ANTI_THEFT_CHANGED")), 1)
    );
}

/// TC-073
#[tokio::test]
async fn tc_073_a_repeated_device_activation_creates_no_command() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    device_activate(&env, DEV_A, FP_A).await;
    // The first activation sends its notice and, since #242, its
    // `RELOAD_ANTI_THEFT`.
    let first = client.received_within(SECOND).await;
    assert!(!first.is_empty(), "the first activation sends its notice");
    let before = env.db.commands(DEV_A).await.len();
    at(&env, T + HOUR / 6);

    let again = device_activate(&env, DEV_A, FP_A).await.status;
    client.expect_nothing(SECOND).await;

    assert_eq!(
        (again, env.db.commands(DEV_A).await.len()),
        (StatusCode::OK, before)
    );
}

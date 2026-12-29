//! Provider side of `docs/specifications/locator-anti-theft-tracking/contract.md`
//! for the anti-theft state and its notice (#238, part of #146): section 1
//! (`GET /anti-theft-status/{device}`), section 2 (the `ANTI_THEFT_CHANGED`
//! command), section 3 (its ack) and section 6 (ordering). Expected values
//! are the contract's literals. Both routers in process, manual clock.
//! TC-074..TC-084.

mod common;

use axum::http::StatusCode;
use common::anti_theft::{
    EVENT_FAULT, HOUR, REMOVE_EVENT_FAULT, activate, activated, at, deactivate, ok, renew,
    seed_activation, status,
};
use common::lock::{DEV_A, DEV_GONE, LockEnv, commands_of, eventually};
use common::notice::*;
use common::ws::Event;
use common::{FP_A, FP_B, FP_F, SECOND, ack_body, listed_last_contact};
use serde_json::{Value, json};

/// The contract's example time.
const T: i64 = 1_800_000_000_000;

async fn env() -> LockEnv {
    LockEnv::new(T).await
}

// ---------------------------------------------------------------------------
// Section 1: the device's query
// ---------------------------------------------------------------------------

/// TC-074
#[tokio::test]
async fn tc_074_a_vigente_activation_is_exactly_active_and_its_end() {
    let env = env().await;
    activated(&env, DEV_A).await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.content_type.clone(), reply.json()),
        (
            StatusCode::OK,
            Some("application/json".to_string()),
            json!({"active": true, "ends_at": 1800003600000_i64})
        )
    );
}

/// TC-075
#[tokio::test]
async fn tc_075_without_activation_the_answer_is_inactive_with_a_null_end() {
    let env = env().await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.text()),
        (
            StatusCode::OK,
            r#"{"active":false,"ends_at":null}"#.to_string()
        )
    );
}

/// TC-075
#[tokio::test]
async fn tc_075_a_past_end_without_the_expiry_pass_is_inactive() {
    let env = env().await;
    activated(&env, DEV_A).await;
    at(&env, T + HOUR);

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({"active": false, "ends_at": null}))
    );
}

/// TC-076
#[tokio::test]
async fn tc_076_every_identity_failure_is_401_unauthorized() {
    let env = env().await;
    let cases: [Option<&str>; 3] = [Some(FP_F), None, Some(FP_B)];

    let mut seen = Vec::new();
    for fingerprint in cases {
        let reply = status(&env, DEV_A, fingerprint).await;
        seen.push((reply.status, reply.text()));
    }

    assert_eq!(
        seen,
        vec![(StatusCode::UNAUTHORIZED, "unauthorized\n".to_string()); 3]
    );
}

/// TC-076
#[tokio::test]
async fn tc_076_a_database_fault_is_503_database_unavailable() {
    let env = env().await;
    env.db.pool.close().await;

    let reply = status(&env, DEV_A, Some(FP_A)).await;

    assert_eq!(
        (reply.status, reply.text()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database unavailable\n".to_string()
        )
    );
}

/// TC-077
#[tokio::test]
async fn tc_077_repeated_queries_are_identical_and_have_no_side_effect() {
    let env = env().await;
    env.db
        .set_last_contact(DEV_A, Some(1_799_000_000_000))
        .await;

    let mut inactive = Vec::new();
    for _ in 0..2 {
        inactive.push(status(&env, DEV_A, Some(FP_A)).await.json());
    }
    seed_activation(&env.db.path, DEV_A, T, T + HOUR).await;
    let mut active = Vec::new();
    for _ in 0..2 {
        active.push(status(&env, DEV_A, Some(FP_A)).await.json());
    }
    let last_contact = listed_last_contact(&env.routers.panel, DEV_A).await;

    assert_eq!(
        (inactive, active, last_contact, env.db.commands(DEV_A).await),
        (
            vec![json!({"active": false, "ends_at": null}); 2],
            vec![json!({"active": true, "ends_at": 1800003600000_i64}); 2],
            Some(1_799_000_000_000),
            vec![]
        )
    );
}

// ---------------------------------------------------------------------------
// Section 2: the command
// ---------------------------------------------------------------------------

/// TC-078
#[tokio::test]
async fn tc_078_the_connection_message_has_exactly_the_four_fields_in_order() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;

    activated(&env, DEV_A).await;
    let text = loop {
        match client.next_message(SECOND).await {
            Event::Ping => continue,
            Event::Text(text) => break Some(text),
            _ => break None,
        }
    };
    let id = notice_ids(&env, DEV_A).await.first().copied().unwrap_or(0);

    assert_eq!(
        (text, id >= 1),
        (
            Some(format!(
                r#"{{"id":{id},"type":"ANTI_THEFT_CHANGED","status":"sent","created_at":1800000000000}}"#
            )),
            true
        )
    );
}

/// TC-079
#[tokio::test]
async fn tc_079_the_http_list_holds_the_notice_in_sent() {
    let env = LockEnv::new(1_800_000_100_000).await;
    activated(&env, DEV_A).await;
    let id = notice_ids(&env, DEV_A).await.first().copied().unwrap_or(0);

    let reply = env.commands(DEV_A, FP_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            json!({"commands": [{"id": id, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000100000_i64}]})
        )
    );
}

/// TC-080
#[tokio::test]
async fn tc_080_only_a_created_activation_a_renewal_and_a_deactivation_create_a_notice() {
    let env = env().await;
    let mut steps: Vec<(&str, u16, usize)> = Vec::new();
    let mut record = |name, code: StatusCode, before: usize, after: usize| {
        steps.push((name, code.as_u16(), after - before));
    };

    let before = notice_count(&env, DEV_A).await;
    let code = activate(&env, DEV_A).await.status;
    record(
        "panel activate",
        code,
        before,
        notice_count(&env, DEV_A).await,
    );
    confirm_all(&env, DEV_A, FP_A).await;

    at(&env, T + 60_000);
    let before = notice_count(&env, DEV_A).await;
    let code = device_activate(&env, DEV_A, FP_A).await.status;
    record(
        "device activate",
        code,
        before,
        notice_count(&env, DEV_A).await,
    );
    confirm_all(&env, DEV_A, FP_A).await;

    at(&env, T + 120_000);
    let before = notice_count(&env, DEV_A).await;
    let code = renew(&env, DEV_A).await.status;
    record("renew", code, before, notice_count(&env, DEV_A).await);
    confirm_all(&env, DEV_A, FP_A).await;

    at(&env, T + 180_000);
    let before = notice_count(&env, DEV_A).await;
    let code = deactivate(&env, DEV_A).await.status;
    record("deactivate", code, before, notice_count(&env, DEV_A).await);
    confirm_all(&env, DEV_A, FP_A).await;

    let before = notice_count(&env, DEV_A).await;
    let code = renew(&env, DEV_A).await.status;
    record(
        "renew inactive",
        code,
        before,
        notice_count(&env, DEV_A).await,
    );

    let before = notice_count(&env, DEV_A).await;
    let code = activate(&env, DEV_GONE).await.status;
    record(
        "activate unknown",
        code,
        before,
        notice_count(&env, DEV_A).await,
    );

    env.db.execute(EVENT_FAULT).await;
    let before = notice_count(&env, DEV_A).await;
    let code = activate(&env, DEV_A).await.status;
    env.db.execute(REMOVE_EVENT_FAULT).await;
    record(
        "activate fault",
        code,
        before,
        notice_count(&env, DEV_A).await,
    );

    assert_eq!(
        steps,
        vec![
            ("panel activate", 201, 1),
            ("device activate", 200, 0),
            ("renew", 200, 1),
            ("deactivate", 200, 1),
            ("renew inactive", 409, 0),
            ("activate unknown", 404, 0),
            ("activate fault", 503, 0),
        ]
    );
}

/// TC-081
#[tokio::test]
async fn tc_081_sent_ok_and_error_notices_do_not_block_a_new_one() {
    let env = env().await;
    activated(&env, DEV_A).await;
    commands_of(&env.commands(DEV_A, FP_A).await);

    at(&env, T + 60_000);
    ok(renew(&env, DEV_A).await).await;
    let after_sent = notice_ids(&env, DEV_A).await;
    let first = after_sent.first().copied().unwrap_or(0);
    env.ack(DEV_A, FP_A, first, "ok").await;
    let delivered = commands_of(&env.commands(DEV_A, FP_A).await);
    let second = delivered
        .first()
        .and_then(|command| command["id"].as_i64())
        .unwrap_or(0);
    env.ack(DEV_A, FP_A, second, "error").await;

    at(&env, T + 120_000);
    ok(renew(&env, DEV_A).await).await;
    let mut ids = notice_ids(&env, DEV_A).await;
    let total = ids.len();
    ids.dedup();

    assert_eq!((after_sent.len(), total, ids.len()), (2, 3, 3));
}

/// TC-082
#[tokio::test]
async fn tc_082_a_query_right_after_the_notice_sees_the_committed_renewal() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    activated(&env, DEV_A).await;
    let first = client.recv_command(SECOND).await;
    assert!(first.is_some(), "the activation notice arrives");
    client
        .send_text(&ack_body(only_notice(&env, DEV_A).await, "ok"))
        .await;
    let confirmed = eventually(|| async { notices_in(&env, DEV_A, "ok").await.len() == 1 }).await;
    assert!(confirmed, "the activation notice is confirmed");
    at(&env, T + 600_000);

    ok(renew(&env, DEV_A).await).await;
    let arrived = client.recv_command(SECOND).await;
    let state = status(&env, DEV_A, Some(FP_A)).await.json();

    assert_eq!(
        (arrived.is_some(), state),
        (true, json!({"active": true, "ends_at": 1800004200000_i64}))
    );
}

// ---------------------------------------------------------------------------
// Section 3: the ack
// ---------------------------------------------------------------------------

/// TC-083
#[tokio::test]
async fn tc_083_the_ack_rules_apply_to_the_notice() {
    let env = env().await;
    let mut client = env.connect(DEV_A, FP_A).await;
    activated(&env, DEV_A).await;
    let arrived = client.recv_command(SECOND).await.unwrap_or(Value::Null);
    let id = arrived["id"].as_i64().unwrap_or(0);

    client.send_text(&ack_body(id, "ok")).await;
    let confirmed = eventually(|| async { notices_in(&env, DEV_A, "ok").await.len() == 1 }).await;
    let repeated = env.ack(DEV_A, FP_A, id, "ok").await.status;
    let contrary = env.ack(DEV_A, FP_A, id, "error").await.status;
    let unknown = env.ack(DEV_A, FP_A, id + 1000, "ok").await.status;

    assert_eq!(
        (
            arrived["type"].clone(),
            confirmed,
            repeated,
            contrary,
            unknown,
            notices_in(&env, DEV_A, "ok").await.len()
        ),
        (
            json!("ANTI_THEFT_CHANGED"),
            true,
            StatusCode::OK,
            StatusCode::CONFLICT,
            StatusCode::NOT_FOUND,
            1
        )
    );
}

/// TC-083
#[tokio::test]
async fn tc_083_an_http_ok_ack_confirms_a_sent_notice() {
    let env = env().await;
    activated(&env, DEV_A).await;
    commands_of(&env.commands(DEV_A, FP_A).await);
    let id = only_notice(&env, DEV_A).await;

    let acked = env.ack(DEV_A, FP_A, id, "ok").await.status;

    assert_eq!(
        (acked, notices_in(&env, DEV_A, "ok").await.len()),
        (StatusCode::OK, 1)
    );
}

/// TC-084
#[tokio::test]
async fn tc_084_an_ack_of_a_pending_notice_is_refused_and_it_stays_pending() {
    let env = env().await;
    activated(&env, DEV_A).await;
    let id = only_notice(&env, DEV_A).await;

    let acked = env.ack(DEV_A, FP_A, id, "ok").await.status;

    assert_eq!(
        (acked, notices_in(&env, DEV_A, "pending").await.len()),
        (StatusCode::CONFLICT, 1)
    );
}

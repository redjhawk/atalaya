//! Contract tests, provider side, of `docs/specifications/device-info/
//! contract.md` (#263, server part of #204): the server answers the literal
//! examples of the contract byte for byte. The ids of the examples come out
//! by seeding rows and sequences: device `dev-a` with `FP_A`, activation 7,
//! request 9, command 12, reply 4; the clock at `1700000000000` for the
//! request and `1700000060000` for the reply. TC-068..TC-077.

mod common;

use axum::http::{Method, StatusCode};
use common::anti_theft::{HOUR, T0, activate, at, deactivate, ok};
use common::device_info::*;
use common::lock::{DEV_A, DEV_B, DEV_GONE, LockEnv, commands_of};
use common::{FP_A, FP_B, FP_F, HEADER, MIB, Reply, post, refresh, request, seed_command};
use serde_json::{Value, json};

/// The reply time of the contract.
const T1: i64 = 1_700_000_060_000;

/// The command of the contract, as text.
const COMMAND: &str = r#"{"id":12,"type":"REQUEST_DEVICE_INFO","request_id":9,"status":"sent","created_at":1700000000000}"#;

/// The request body of the contract.
const REPLY_BODY: &str = r#"{"request_id":9,"battery":{"level":57,"charging":true},"network":{"type":"mobile","generation":"4G"},
 "operator":"Operador de ejemplo","sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},
 "imei":"000000000000000"}"#;

/// The stored reply of the contract.
const STORED: &str = r#"{"id":4,"request_id":9,"activation_id":7,"received_at":1700000060000,"battery":{"level":57,"charging":true},
        "network":{"type":"mobile","generation":"4G"},"operator":"Operador de ejemplo",
        "sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},"imei":"000000000000000"}"#;

fn value(text: &str) -> Value {
    serde_json::from_str(text).expect("the contract literal is JSON")
}

/// `dev-a` with activation 7 vigente, the sequences set so that the next
/// request is 9, the next command 12 and the next reply 4, and the clock at
/// `T0`.
async fn seeded() -> LockEnv {
    let env = LockEnv::new(T0).await;
    seed_activation_id(&env.db.path, 7, DEV_A, T0 - 60_000, T0 - 60_000 + HOUR).await;
    seed_command(&env.db.path, 11, DEV_A, "ok", T0 - 120_000).await;
    next_id(&env.db.path, "device_info_requests", 9).await;
    next_id(&env.db.path, "device_info_replies", 4).await;
    env
}

/// `seeded` with request 9 asked by the panel at `T0` (command 12 pending).
async fn requested() -> LockEnv {
    let env = seeded().await;
    let reply = ask(&env, DEV_A).await;
    assert_eq!(
        reply.status,
        StatusCode::CREATED,
        "request 9 must be created: {}",
        reply.text()
    );
    env
}

/// `requested` with the contract reply stored at `T1`.
async fn replied() -> (LockEnv, Reply) {
    let env = requested().await;
    at(&env, T1);
    let reply = post_reply(&env, DEV_A, Some(FP_A), REPLY_BODY).await;
    (env, reply)
}

fn status_and_text(reply: &Reply) -> (StatusCode, String) {
    (reply.status, reply.text())
}

// ---------------------------------------------------------------------------
// TC-068: the command
// ---------------------------------------------------------------------------

/// TC-068
#[tokio::test]
async fn tc_068_contract_the_command_is_pending_before_delivery() {
    let env = requested().await;

    let pending = env.db.commands_with(DEV_A, INFO, "pending").await;

    assert_eq!(
        pending.iter().map(|command| command.id).collect::<Vec<_>>(),
        vec![12]
    );
}

/// TC-068
#[tokio::test]
async fn tc_068_contract_the_query_delivers_the_command_of_the_example() {
    let env = requested().await;

    let infos = deliver_infos(&env, DEV_A, FP_A).await;

    assert_eq!(infos, vec![value(COMMAND)]);
}

/// TC-068
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_068_contract_the_connection_sends_the_command_text_of_the_example() {
    let env = seeded().await;
    let mut client = env.connect(DEV_A, FP_A).await;

    ask(&env, DEV_A).await;
    let text = recv_info_text(&mut client).await;

    assert_eq!(text.as_deref(), Some(COMMAND));
}

/// TC-068
#[tokio::test]
async fn tc_068_contract_the_ack_answers_the_command_of_the_example() {
    let env = requested().await;
    deliver_infos(&env, DEV_A, FP_A).await;

    let acked = env.ack(DEV_A, FP_A, 12, "ok").await;

    assert_eq!(
        (acked.status, acked.json()),
        (
            StatusCode::OK,
            json!({"id": 12, "type": "REQUEST_DEVICE_INFO", "request_id": 9,
                   "status": "ok", "created_at": 1_700_000_000_000_i64})
        )
    );
}

/// TC-068
#[tokio::test]
async fn tc_068_contract_other_command_types_have_no_request_id() {
    let env = requested().await;
    refresh(&env.routers.panel, DEV_A).await;

    let others: Vec<Value> = commands_of(&env.commands(DEV_A, FP_A).await)
        .into_iter()
        .filter(|command| command["type"] != INFO)
        .collect();

    assert_eq!(
        (
            others.len(),
            others
                .iter()
                .any(|command| command.get("request_id").is_some())
        ),
        (1, false)
    );
}

// ---------------------------------------------------------------------------
// TC-069 to TC-073: the reply route
// ---------------------------------------------------------------------------

/// TC-069
#[tokio::test]
async fn tc_069_contract_the_example_reply_is_stored_as_the_example() {
    let (_env, reply) = replied().await;

    assert_eq!(
        (reply.status, reply.content_type.clone(), reply.json()),
        (
            StatusCode::CREATED,
            Some("application/json".to_string()),
            value(STORED)
        )
    );
}

/// TC-070
#[tokio::test]
async fn tc_070_contract_a_repeated_reply_returns_the_stored_one_with_200() {
    let (env, _) = replied().await;
    at(&env, T1 + 60_000);

    let again = post_reply(&env, DEV_A, Some(FP_A), r#"{"request_id":9}"#).await;

    assert_eq!(
        (again.status, again.json()),
        (StatusCode::OK, value(STORED))
    );
}

/// TC-071
#[tokio::test]
async fn tc_071_contract_an_invalid_reply_is_400_with_its_text() {
    let env = requested().await;

    let reply = post_reply(
        &env,
        DEV_A,
        Some(FP_A),
        r#"{"request_id":9,"battery":{"level":101}}"#,
    )
    .await;

    assert_eq!(
        status_and_text(&reply),
        (StatusCode::BAD_REQUEST, "invalid reply\n".to_string())
    );
}

/// TC-071
#[tokio::test]
async fn tc_071_contract_an_unknown_request_is_404_with_its_text() {
    let env = requested().await;

    let reply = post_reply(&env, DEV_A, Some(FP_A), r#"{"request_id":99999}"#).await;

    assert_eq!(
        status_and_text(&reply),
        (StatusCode::NOT_FOUND, "request not found\n".to_string())
    );
}

/// TC-071
#[tokio::test]
async fn tc_071_contract_the_body_is_checked_before_the_look_up() {
    let env = requested().await;

    let reply = post_reply(
        &env,
        DEV_A,
        Some(FP_A),
        r#"{"request_id":99999,"battery":{"level":101}}"#,
    )
    .await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
}

/// TC-072
#[tokio::test]
async fn tc_072_contract_a_request_in_error_is_409_status_conflict() {
    let env = requested().await;
    deliver_infos(&env, DEV_A, FP_A).await;
    env.ack(DEV_A, FP_A, 12, "error").await;
    at(&env, T1);

    let reply = post_reply(&env, DEV_A, Some(FP_A), REPLY_BODY).await;

    assert_eq!(
        status_and_text(&reply),
        (StatusCode::CONFLICT, "status conflict\n".to_string())
    );
}

/// TC-072
#[tokio::test]
async fn tc_072_contract_a_database_failure_is_503_with_nothing_stored() {
    let env = requested().await;
    at(&env, T1);
    env.db.execute(REPLY_FAULT).await;

    let reply = post_reply(&env, DEV_A, Some(FP_A), REPLY_BODY).await;
    env.db.execute(REMOVE_REPLY_FAULT).await;

    assert_eq!(
        (status_and_text(&reply), replies(&env, DEV_A).await),
        (
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "database unavailable\n".to_string()
            ),
            vec![]
        )
    );
}

/// TC-072
#[tokio::test]
async fn tc_072_contract_identity_failures_are_identical_to_telemetry() {
    let env = requested().await;

    let mut differing = Vec::new();
    for fingerprint in [None, Some(FP_F), Some(FP_B)] {
        let reply = post_reply(&env, DEV_A, fingerprint, REPLY_BODY).await;
        let telemetry = post(&env.routers.device, DEV_A, fingerprint, common::VALID).await;
        if (reply.status, reply.body.clone()) != (telemetry.status, telemetry.body.clone())
            || reply.status != StatusCode::UNAUTHORIZED
        {
            differing.push((fingerprint, reply.status, reply.text(), telemetry.text()));
        }
    }

    assert!(differing.is_empty(), "{differing:#?}");
}

/// A valid reply to request 9 padded with spaces inside an unknown field
/// up to exactly `len` bytes.
fn padded_reply(len: usize) -> String {
    let head = r#"{"request_id":9,"padding":""#;
    let tail = r#""}"#;
    let mut body = String::from(head);
    body.extend(std::iter::repeat_n('x', len - head.len() - tail.len()));
    body.push_str(tail);
    assert_eq!(body.len(), len);
    body
}

/// TC-073
#[tokio::test]
async fn tc_073_contract_a_body_of_exactly_64_kib_is_accepted() {
    let env = requested().await;
    at(&env, T1);

    let reply = post_reply(&env, DEV_A, Some(FP_A), &padded_reply(65_536)).await;

    assert_eq!(reply.status, StatusCode::CREATED);
}

/// TC-073
#[tokio::test]
async fn tc_073_contract_one_byte_over_64_kib_is_rejected_as_telemetry_rejects_oversize() {
    let env = requested().await;
    at(&env, T1);
    let oversized = post(&env.routers.device, DEV_A, Some(FP_A), &" ".repeat(MIB + 1))
        .await
        .status;

    let reply = post_reply(&env, DEV_A, Some(FP_A), &padded_reply(65_537)).await;

    assert_eq!(
        (
            reply.status,
            oversized,
            current_request(&env, DEV_A).await["status"].clone(),
            replies(&env, DEV_A).await
        ),
        (
            StatusCode::BAD_REQUEST,
            StatusCode::BAD_REQUEST,
            json!("pending"),
            vec![]
        )
    );
}

// ---------------------------------------------------------------------------
// TC-074, TC-075: the panel routes
// ---------------------------------------------------------------------------

/// TC-074
#[tokio::test]
async fn tc_074_contract_a_panel_request_answers_the_example_request() {
    let env = seeded().await;

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::CREATED,
            value(
                r#"{"id":9,"status":"pending","requested_by":"panel","requested_at":1700000000000,"ended_at":null}"#
            )
        )
    );
}

/// TC-074
#[tokio::test]
async fn tc_074_contract_a_repeated_panel_request_answers_200_with_the_same_body() {
    let env = requested().await;

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            StatusCode::OK,
            value(
                r#"{"id":9,"status":"pending","requested_by":"panel","requested_at":1700000000000,"ended_at":null}"#
            )
        )
    );
}

/// TC-074
#[tokio::test]
async fn tc_074_contract_a_request_created_by_an_activation_is_by_the_server() {
    let env = LockEnv::new(T0).await;
    next_id(&env.db.path, "anti_theft_activations", 7).await;
    next_id(&env.db.path, "device_info_requests", 9).await;
    activate(&env, DEV_A).await;

    let shown = info_reply(&env, DEV_A).await;

    assert_eq!(
        (shown.status, shown.json()),
        (
            StatusCode::OK,
            value(
                r#"{"request":{"id":9,"status":"pending","requested_by":"server","requested_at":1700000000000,"ended_at":null},"reply":null}"#
            )
        )
    );
}

/// TC-074
#[tokio::test]
async fn tc_074_contract_an_inactive_mode_is_409_with_the_accented_text() {
    let env = requested().await;
    ok(deactivate(&env, DEV_A).await).await;

    let reply = ask(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.body.clone()),
        (
            StatusCode::CONFLICT,
            "el modo antirrobo no está activo\n".as_bytes().to_vec()
        )
    );
}

/// TC-074
#[tokio::test]
async fn tc_074_contract_an_unknown_device_is_404_device_not_found() {
    let env = seeded().await;

    let reply = ask(&env, DEV_GONE).await;

    assert_eq!(
        status_and_text(&reply),
        (StatusCode::NOT_FOUND, "device not found\n".to_string())
    );
}

/// TC-074
#[tokio::test]
async fn tc_074_contract_a_database_failure_is_503() {
    let env = seeded().await;
    env.db.execute(REQUEST_FAULT).await;

    let reply = ask(&env, DEV_A).await;
    env.db.execute(REMOVE_REQUEST_FAULT).await;

    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}

/// TC-075
#[tokio::test]
async fn tc_075_contract_the_query_shows_the_example_request_and_reply() {
    let (env, _) = replied().await;

    let shown = info_reply(&env, DEV_A).await;
    let mut expected = json!({
        "request": value(
            r#"{"id":9,"status":"answered","requested_by":"panel","requested_at":1700000000000,"ended_at":1700000060000}"#
        ),
    });
    expected["reply"] = value(STORED);

    assert_eq!((shown.status, shown.json()), (StatusCode::OK, expected));
}

/// TC-075
#[tokio::test]
async fn tc_075_contract_the_list_shows_the_example_reply() {
    let (env, _) = replied().await;

    let listed = replies_reply(&env, DEV_A).await;

    assert_eq!(
        (listed.status, listed.json()),
        (StatusCode::OK, json!({ "replies": [value(STORED)] }))
    );
}

/// TC-075
#[tokio::test]
async fn tc_075_contract_unknown_devices_are_404_and_a_closed_database_503() {
    let env = seeded().await;
    let unknown = (
        info_reply(&env, DEV_GONE).await.status,
        replies_reply(&env, DEV_GONE).await.status,
    );
    env.db.pool.close().await;

    let closed = (
        info_reply(&env, DEV_A).await.status,
        replies_reply(&env, DEV_A).await.status,
    );

    assert_eq!(
        (unknown, closed),
        (
            (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                StatusCode::SERVICE_UNAVAILABLE
            )
        )
    );
}

// ---------------------------------------------------------------------------
// TC-076: ack rules
// ---------------------------------------------------------------------------

/// TC-076
#[tokio::test]
async fn tc_076_contract_an_ok_ack_leaves_the_request_pending() {
    let env = requested().await;
    deliver_infos(&env, DEV_A, FP_A).await;

    env.ack(DEV_A, FP_A, 12, "ok").await;

    assert_eq!(
        current_request(&env, DEV_A).await["status"],
        json!("pending")
    );
}

/// TC-076
#[tokio::test]
async fn tc_076_contract_an_error_ack_sets_the_request_error() {
    let env = requested().await;
    deliver_infos(&env, DEV_A, FP_A).await;

    env.ack(DEV_A, FP_A, 12, "error").await;

    assert_eq!(current_request(&env, DEV_A).await["status"], json!("error"));
}

/// TC-076
#[tokio::test]
async fn tc_076_contract_the_ack_of_a_command_voided_by_the_answer_is_404() {
    let (env, _) = replied().await;

    let acked = env.ack(DEV_A, FP_A, 12, "ok").await;

    assert_eq!(
        status_and_text(&acked),
        (StatusCode::NOT_FOUND, "command not found\n".to_string())
    );
}

/// TC-076
#[tokio::test]
async fn tc_076_contract_unknown_and_foreign_commands_are_404() {
    let env = requested().await;
    deliver_infos(&env, DEV_A, FP_A).await;

    let seen = (
        env.ack(DEV_A, FP_A, 99_999, "ok").await.status,
        env.ack(DEV_B, FP_B, 12, "ok").await.status,
    );

    assert_eq!(seen, (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND));
}

/// TC-076
#[tokio::test]
async fn tc_076_contract_a_status_conflict_is_409() {
    let env = requested().await;
    deliver_infos(&env, DEV_A, FP_A).await;
    env.ack(DEV_A, FP_A, 12, "error").await;

    let acked = env.ack(DEV_A, FP_A, 12, "ok").await;

    assert_eq!(
        (
            acked.status,
            current_request(&env, DEV_A).await["status"].clone()
        ),
        (StatusCode::CONFLICT, json!("error"))
    );
}

// ---------------------------------------------------------------------------
// TC-077: listeners
// ---------------------------------------------------------------------------

/// TC-077
#[tokio::test]
async fn tc_077_contract_each_route_exists_only_on_its_listener() {
    let env = requested().await;
    at(&env, T1);
    let before = env.db.all_rows().await;
    let json_type = ("content-type", "application/json");

    let seen = vec![
        env.panel(request(
            Method::POST,
            "/device-info/dev-a/replies",
            &[json_type, (HEADER, FP_A)],
            REPLY_BODY,
        ))
        .await
        .status,
        env.device_api(ask_request(DEV_A, &[(HEADER, FP_A)], ""))
            .await
            .status,
        env.device_api(info_request(DEV_A, &[(HEADER, FP_A)]))
            .await
            .status,
        env.device_api(replies_request(DEV_A, &[(HEADER, FP_A)]))
            .await
            .status,
    ];

    assert_eq!(
        (seen, env.db.all_rows().await),
        (vec![StatusCode::NOT_FOUND; 4], before)
    );
}

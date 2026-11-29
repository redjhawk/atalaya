//! Acks over the command connection follow the rules of
//! `POST /commands/{device}/ack`, get no response, and never close the
//! connection; other device messages are ignored. Command state is read back
//! through the HTTP ack and query.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::Value;

/// `(status, "status")` of an HTTP ack reply.
fn acked(reply: &Reply) -> (StatusCode, Value) {
    (reply.status, reply.json()["status"].clone())
}

/// TC-017
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_017_a_valid_ack_over_the_connection_sets_the_final_status() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;
    let z = setup.deliver(&mut client, EJEMPLO).await;

    client.send_text(&ack_body(x, "ok")).await;
    client.send_text(&ack_body(z, "error")).await;
    client.received_within(SECOND).await;

    let x_other = setup.ack(EJEMPLO, FP_A, x, "error").await.status;
    let z_other = setup.ack(EJEMPLO, FP_A, z, "ok").await.status;
    assert_eq!(
        (x_other, z_other),
        (StatusCode::CONFLICT, StatusCode::CONFLICT)
    );
}

/// TC-017
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_017_an_ack_over_the_connection_gets_no_response_and_keeps_it_open() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;
    let z = setup.deliver(&mut client, EJEMPLO).await;

    client.send_text(&ack_body(x, "ok")).await;
    client.send_text(&ack_body(z, "error")).await;
    let received = client.received_within(SECOND).await;
    let open = setup.still_open(&mut client, EJEMPLO).await;

    assert_eq!((received, open), (vec![], true));
}

/// TC-017
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_017_extra_fields_in_an_ack_over_the_connection_are_ignored() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;

    client
        .send_text(&format!(r#"{{"id":{x},"status":"ok","extra":1}}"#))
        .await;
    let received = client.received_within(SECOND).await;
    let other = setup.ack(EJEMPLO, FP_A, x, "error").await.status;

    assert_eq!((received, other), (vec![], StatusCode::CONFLICT));
}

/// The state of TC-018: `device-ejemplo` connected with `X` sent, `W`
/// confirmed `ok` and `P` pending (seeded after opening); `device-otro` with
/// `Y` pending. Returns the client and `(X, W, P, Y)`.
async fn tc_018_given(setup: &Setup) -> (common::ws::WsClient, [i64; 4]) {
    let y = command_id(&setup.refresh(OTRO).await);
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;
    let w = setup.deliver(&mut client, EJEMPLO).await;
    client.send_text(&ack_body(w, "ok")).await;
    client.expect_nothing(SECOND).await;
    let p = 100;
    seed_command(&setup.db.path, p, EJEMPLO, "pending", now_ms()).await;
    (client, [x, w, p, y])
}

/// Every message of TC-018, with the ids of the case.
fn invalid_acks([x, w, p, y]: [i64; 4]) -> Vec<String> {
    vec![
        "hola".into(),
        "{}".into(),
        r#"{"status":"ok"}"#.into(),
        format!(r#"{{"id":{x}}}"#),
        r#"{"id":"7","status":"ok"}"#.into(),
        r#"{"id":7.5,"status":"ok"}"#.into(),
        r#"{"id":0,"status":"ok"}"#.into(),
        format!(r#"{{"id":{x},"status":"done"}}"#),
        ack_body(999_999, "ok"),
        ack_body(y, "ok"),
        ack_body(p, "ok"),
        ack_body(w, "error"),
    ]
}

/// TC-018
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_018_rejected_acks_get_no_response() {
    let setup = Setup::with_devices().await;
    let (mut client, case) = tc_018_given(&setup).await;

    for message in invalid_acks(case) {
        client.send_text(&message).await;
    }

    assert_eq!(client.received_within(SECOND).await, []);
}

/// TC-018
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_018_rejected_acks_change_no_command_and_keep_the_connection_open() {
    let setup = Setup::with_devices().await;
    let (mut client, case) = tc_018_given(&setup).await;
    let [x, w, p, y] = case;
    for message in invalid_acks(case) {
        client.send_text(&message).await;
    }
    client.received_within(SECOND).await;

    let w_error = setup.ack(EJEMPLO, FP_A, w, "error").await.status;
    let otro = ids(&setup.query(OTRO, FP_B).await);
    let refresh = setup.refresh(EJEMPLO).await;
    let arrived = client.recv_command(SECOND).await.map(|c| c["id"].clone());
    let x_error = acked(&setup.ack(EJEMPLO, FP_A, x, "error").await);

    assert_eq!(
        (
            w_error,
            otro,
            outcome(&refresh),
            command_id(&refresh),
            arrived,
            x_error
        ),
        (
            StatusCode::CONFLICT,
            vec![y],
            (StatusCode::OK, "sent".to_string()),
            p,
            Some(Value::from(p)),
            (StatusCode::OK, Value::from("error"))
        )
    );
}

/// TC-019
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_019_a_repeated_ack_gets_no_response_and_keeps_the_connection_open() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;

    for _ in 0..3 {
        client.send_text(&ack_body(x, "ok")).await;
    }
    let received = client.received_within(SECOND).await;
    let open = setup.still_open(&mut client, EJEMPLO).await;

    assert_eq!((received, open), (vec![], true));
}

/// TC-019
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_019_a_repeated_ack_keeps_the_first_final_status() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;
    for _ in 0..3 {
        client.send_text(&ack_body(x, "ok")).await;
    }
    client.received_within(SECOND).await;

    let same = acked(&setup.ack(EJEMPLO, FP_A, x, "ok").await);
    let other = setup.ack(EJEMPLO, FP_A, x, "error").await.status;

    assert_eq!(
        (same, other),
        ((StatusCode::OK, Value::from("ok")), StatusCode::CONFLICT)
    );
}

/// TC-020
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_020_other_device_messages_are_ignored() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;

    client
        .send_text(r#"{"type":"fix","lat":10.0,"lon":20.0}"#)
        .await;
    client.send_text("").await;
    client.send_binary(&[0x01, 0x02]).await;
    client.send_binary(ack_body(x, "ok").as_bytes()).await;
    let received = client.received_within(SECOND).await;
    let open = setup.still_open(&mut client, EJEMPLO).await;
    let x_error = acked(&setup.ack(EJEMPLO, FP_A, x, "error").await);

    assert_eq!(
        (received, open, x_error),
        (vec![], true, (StatusCode::OK, Value::from("error")))
    );
}

/// TC-021
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_021_acks_work_across_channels() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let x = setup.deliver(&mut client, EJEMPLO).await;
    client.expect_nothing(SECOND).await;
    let h = 200;
    seed_command(&setup.db.path, h, EJEMPLO, "pending", now_ms()).await;
    assert_eq!(
        ids(&setup.query(EJEMPLO, FP_A).await),
        [h],
        "HTTP delivers H"
    );

    let x_http = acked(&setup.ack(EJEMPLO, FP_A, x, "ok").await);
    client.send_text(&ack_body(h, "ok")).await;
    client.received_within(SECOND).await;
    let h_other = setup.ack(EJEMPLO, FP_A, h, "error").await.status;

    assert_eq!(
        (x_http, h_other),
        ((StatusCode::OK, Value::from("ok")), StatusCode::CONFLICT)
    );
}

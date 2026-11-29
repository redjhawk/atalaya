//! Sending commands over the command connection: the pending ones on
//! opening, in order and once; a refresh with the device connected at once;
//! with the device disconnected, pending until it connects; one connection per
//! device; a database fault never leaves a command `sent` unsent.

mod common;

use std::collections::HashMap;

use axum::http::StatusCode;
use common::ws::{Event, WsClient};
use common::*;
use serde_json::Value;
use tokio::task::JoinSet;

fn sent() -> String {
    "sent".to_string()
}

fn pending() -> String {
    "pending".to_string()
}

/// The ids of the text messages among `events`.
fn ids_of(events: &[Event]) -> Vec<i64> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Text(text) => serde_json::from_str::<Value>(text).ok(),
            _ => None,
        })
        .map(|command| command["id"].as_i64().unwrap_or_default())
        .collect()
}

/// TC-006
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_006_pending_commands_are_sent_on_opening_in_order_and_only_once() {
    let setup = Setup::with_devices().await;
    let path = setup.db.path.clone();
    seed_command(&path, 5, EJEMPLO, "pending", 1_700_000_002_000).await;
    seed_command(&path, 4, EJEMPLO, "pending", 1_700_000_001_000).await;
    seed_command(&path, 3, EJEMPLO, "pending", 1_700_000_001_000).await;
    seed_command(&path, 6, EJEMPLO, "sent", 1_700_000_000_000).await;
    seed_command(&path, 7, EJEMPLO, "ok", 1_700_000_000_000).await;
    seed_command(&path, 8, EJEMPLO, "error", 1_700_000_000_000).await;

    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let received = client.received_within(SECOND).await;

    assert_eq!(
        received,
        [
            Event::Text(
                r#"{"id":3,"type":"REQUEST_LOCATION","status":"sent","created_at":1700000001000}"#
                    .into()
            ),
            Event::Text(
                r#"{"id":4,"type":"REQUEST_LOCATION","status":"sent","created_at":1700000001000}"#
                    .into()
            ),
            Event::Text(
                r#"{"id":5,"type":"REQUEST_LOCATION","status":"sent","created_at":1700000002000}"#
                    .into()
            ),
        ]
    );
}

/// TC-006
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_006_commands_sent_on_opening_are_no_longer_pending() {
    let setup = Setup::with_devices().await;
    let path = setup.db.path.clone();
    seed_command(&path, 5, EJEMPLO, "pending", 1_700_000_002_000).await;
    seed_command(&path, 4, EJEMPLO, "pending", 1_700_000_001_000).await;
    seed_command(&path, 3, EJEMPLO, "pending", 1_700_000_001_000).await;

    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.received_within(SECOND).await;

    assert_eq!(setup.query(EJEMPLO, FP_A).await.json(), json(NO_COMMANDS));
}

/// TC-007
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_007_a_connection_only_carries_its_own_devices_commands() {
    let setup = Setup::with_devices().await;
    let y = command_id(&setup.refresh(OTRO).await);

    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let again = setup.refresh(OTRO).await;
    let received = client.received_within(SECOND).await;
    let otro = setup.query(OTRO, FP_B).await;

    assert_eq!(
        (received, outcome(&again), command_id(&again), ids(&otro)),
        (vec![], (StatusCode::OK, pending()), y, vec![y])
    );
}

/// TC-008
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_008_refresh_with_the_device_connected_answers_201_sent() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;

    let reply = setup.refresh(EJEMPLO).await;

    assert_eq!(
        (outcome(&reply), reply.json()["type"].clone()),
        (
            (StatusCode::CREATED, sent()),
            Value::from("REQUEST_LOCATION")
        )
    );
}

/// TC-008
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_008_refresh_with_the_device_connected_delivers_request_location_at_once() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;

    let reply = setup.refresh(EJEMPLO).await;
    let arrived = client.recv_command(SECOND).await;

    let expected = with_status(&reply.json(), "sent");
    assert_eq!(arrived, Some(expected));
}

/// TC-008
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_008_a_command_delivered_over_the_connection_is_no_longer_pending() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;

    setup.refresh(EJEMPLO).await;
    client.recv_command(SECOND).await;

    assert_eq!(setup.query(EJEMPLO, FP_A).await.json(), json(NO_COMMANDS));
}

/// TC-009
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_009_refresh_with_an_existing_pending_command_sends_it() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;
    seed_command(&setup.db.path, 9, EJEMPLO, "pending", now_ms()).await;

    let reply = setup.refresh(EJEMPLO).await;
    let arrived = client.recv_command(SECOND).await.map(|c| c["id"].clone());
    let after = setup.query(EJEMPLO, FP_A).await;

    assert_eq!(
        (outcome(&reply), command_id(&reply), arrived, after.json()),
        (
            (StatusCode::OK, sent()),
            9,
            Some(Value::from(9)),
            json(NO_COMMANDS)
        )
    );
}

/// TC-010
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_010_refresh_with_the_device_disconnected_stays_pending_and_is_sent_on_connecting() {
    let setup = Setup::with_devices().await;

    let reply = setup.refresh(EJEMPLO).await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let arrived = client.recv_command(SECOND).await;
    let after = setup.query(EJEMPLO, FP_A).await;

    assert_eq!(
        (outcome(&reply), arrived, after.json()),
        (
            (StatusCode::CREATED, pending()),
            Some(with_status(&reply.json(), "sent")),
            json(NO_COMMANDS)
        )
    );
}

/// TC-011
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_011_a_command_delivered_by_http_is_not_sent_over_the_connection() {
    let setup = Setup::with_devices().await;
    let x = command_id(&setup.refresh(EJEMPLO).await);
    assert_eq!(
        ids(&setup.query(EJEMPLO, FP_A).await),
        [x],
        "HTTP delivers X"
    );

    let mut client = setup.connect(EJEMPLO, FP_A).await;

    assert_eq!(client.received_within(SECOND).await, []);
}

/// TC-012
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_012_opening_and_polling_at_the_same_time_deliver_each_command_once() {
    let setup = Setup::with_devices().await;

    let mut counts = Vec::new();
    for _ in 0..20 {
        let x = command_id(&setup.refresh(EJEMPLO).await);
        let (opened, polled) = tokio::join!(
            WsClient::connect(setup.device_addr, EJEMPLO, Some(FP_A)),
            setup.query(EJEMPLO, FP_A),
        );
        let mut client = opened.unwrap_or_else(|refused| panic!("opens: {refused:?}"));
        let over_connection = ids_of(&client.received_within(SECOND).await);
        let total = over_connection
            .iter()
            .chain(ids(&polled).iter())
            .filter(|id| **id == x)
            .count();
        counts.push(total);
        client.close().await;
    }

    assert_eq!(counts, vec![1; 20]);
}

/// TC-013
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_013_simultaneous_refreshes_with_the_device_connected_never_duplicate_a_delivery() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;

    let mut refreshes = JoinSet::new();
    for _ in 0..5 {
        let panel = setup.routers.panel.clone();
        refreshes.spawn(async move { refresh(&panel, EJEMPLO).await });
    }
    let replies = refreshes.join_all().await;
    let arrived = ids_of(&client.received_within(SECOND).await);

    let statuses: Vec<String> = replies.iter().map(|reply| outcome(reply).1).collect();
    let mut answered: Vec<i64> = replies.iter().map(command_id).collect();
    answered.sort_unstable();
    answered.dedup();
    let mut times: HashMap<i64, usize> = HashMap::new();
    for id in &arrived {
        *times.entry(*id).or_default() += 1;
    }
    let mut delivered: Vec<(i64, usize)> = times.into_iter().collect();
    delivered.sort_unstable();
    assert_eq!(
        (statuses, delivered),
        (
            vec![sent(); 5],
            answered.iter().map(|id| (*id, 1)).collect::<Vec<_>>()
        )
    );
}

/// TC-024
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_024_after_the_device_closes_a_refresh_stays_pending() {
    let setup = Setup::with_devices().await;
    let client = setup.connect(EJEMPLO, FP_A).await;

    client.close().await;
    let reply = setup.refresh(EJEMPLO).await;

    assert_eq!(outcome(&reply), (StatusCode::CREATED, pending()));
}

/// TC-024
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_024_a_command_left_pending_by_a_close_is_sent_on_reconnecting() {
    let setup = Setup::with_devices().await;
    let client = setup.connect(EJEMPLO, FP_A).await;
    client.close().await;
    let reply = setup.refresh(EJEMPLO).await;

    let mut again = setup.connect(EJEMPLO, FP_A).await;
    let arrived = again.recv_command(SECOND).await.map(|c| c["id"].clone());
    let after = setup.query(EJEMPLO, FP_A).await;

    assert_eq!(
        (arrived, after.json()),
        (Some(reply.json()["id"].clone()), json(NO_COMMANDS))
    );
}

/// TC-025
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_025_a_new_connection_replaces_the_previous_one() {
    let setup = Setup::with_devices().await;
    let mut first = setup.connect(EJEMPLO, FP_A).await;
    first.expect_nothing(SECOND).await;
    let mut second = setup.connect(EJEMPLO, FP_A).await;

    let one = setup.refresh(EJEMPLO).await;
    let one_arrived = second.recv_command(SECOND).await.map(|c| c["id"].clone());
    second.send_text(&ack_body(command_id(&one), "ok")).await;
    second.expect_nothing(SECOND).await;
    let two = setup.refresh(EJEMPLO).await;
    let two_arrived = second.recv_command(SECOND).await.map(|c| c["id"].clone());
    let on_first = first.received_within(SECOND).await;

    assert_eq!(
        (
            outcome(&one).1,
            one_arrived,
            outcome(&two).1,
            two_arrived,
            on_first
        ),
        (
            sent(),
            Some(one.json()["id"].clone()),
            sent(),
            Some(two.json()["id"].clone()),
            vec![Event::Closed]
        )
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_a_fault_when_sending_on_refresh_leaves_the_command_pending_and_unsent() {
    let setup = Setup::with_devices().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.expect_nothing(SECOND).await;
    setup.install_send_fault().await;

    let reply = setup.refresh(EJEMPLO).await;
    let received = client.received_within(SECOND).await;
    setup.remove_send_fault().await;
    let after = setup.query(EJEMPLO, FP_A).await;

    assert_eq!(
        (outcome(&reply), received, ids(&after)),
        (
            (StatusCode::CREATED, pending()),
            vec![],
            vec![command_id(&reply)]
        )
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_031_a_fault_when_sending_on_opening_leaves_the_commands_pending_and_unsent() {
    let setup = Setup::with_devices().await;
    let x = command_id(&setup.refresh(EJEMPLO).await);
    seed_command(&setup.db.path, 50, EJEMPLO, "pending", now_ms() + 1).await;
    setup.install_send_fault().await;

    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let received = client.received_within(SECOND).await;
    client.close().await;
    setup.remove_send_fault().await;
    let after = setup.query(EJEMPLO, FP_A).await;

    assert_eq!((received, ids(&after)), (vec![], vec![x, 50]));
}

//! Keep-alive of the command connection: the server pings at a fixed interval
//! and closes a connection it has heard nothing from for the silence limit.
//!
//! The paused Tokio clock needs tokio's `test-util` feature, which the
//! manifest does not enable, so the timing is the server's `KeepAlive`
//! parameter and these cases run in real time with every duration divided by
//! 20 (technical specification, "Keep-alive timing"). One case checks that
//! the default is the production 30 s / 60 s.

mod common;

use std::time::Duration;

use atalaya_server::KeepAlive;
use axum::http::StatusCode;
use common::ws::Event;
use common::*;
use tokio::time::Instant;

/// 30 s and 60 s divided by 20.
const SCALED: KeepAlive = KeepAlive {
    ping_every: Duration::from_millis(1500),
    silence_limit: Duration::from_secs(3),
};

async fn scaled_setup() -> Setup {
    let setup = Setup::new(SCALED).await;
    setup.db.cli().enrol(EJEMPLO, NAME, FP_A);
    setup.db.cli().enrol(OTRO, NAME, FP_B);
    setup
}

/// TC-022, TC-023
#[test]
fn tc_022_tc_023_the_default_keep_alive_is_a_ping_every_30_s_and_60_s_of_silence() {
    assert_eq!(
        KeepAlive::default(),
        KeepAlive {
            ping_every: Duration::from_secs(30),
            silence_limit: Duration::from_secs(60),
        }
    );
}

/// TC-022
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_022_the_server_pings_in_every_interval() {
    let setup = scaled_setup().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    let start = Instant::now();
    let end = start + Duration::from_millis(6500);

    let mut pings = Vec::new();
    while Instant::now() < end {
        match client.next_message(end - Instant::now()).await {
            Event::Ping => pings.push(start.elapsed()),
            Event::Closed => break,
            _ => {}
        }
    }

    // One ping per 1.5 s window, with 0.5 s of scheduling slack per gap.
    let mut marks = vec![Duration::ZERO];
    marks.extend(pings.iter().copied());
    marks.push(Duration::from_millis(6500));
    let longest = marks
        .windows(2)
        .map(|pair| pair[1].saturating_sub(pair[0]))
        .max()
        .unwrap_or_default();
    assert!(
        pings.len() >= 4 && longest <= Duration::from_secs(2),
        "pings at {pings:?}"
    );
}

/// TC-022
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_022_a_device_that_answers_pings_stays_connected() {
    let setup = scaled_setup().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;

    // 120 s scaled; the client answers every ping (auto pong).
    let events = client.received_within(Duration::from_secs(6)).await;
    let open = setup.still_open(&mut client, EJEMPLO).await;

    assert_eq!((events, open), (vec![], true));
}

/// TC-023
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_023_a_silent_device_is_still_connected_before_the_limit() {
    let setup = scaled_setup().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.set_auto_pong(false);

    // 45 s scaled.
    let events = client.received_within(Duration::from_millis(2250)).await;
    let open = setup.still_open(&mut client, EJEMPLO).await;

    assert_eq!((events, open), (vec![], true));
}

/// TC-023
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_023_a_silent_device_is_disconnected_after_the_limit() {
    let setup = scaled_setup().await;
    let mut client = setup.connect(EJEMPLO, FP_A).await;
    client.set_auto_pong(false);
    let start = Instant::now();

    // 61 s scaled, plus 1 s of scheduling slack.
    let closed = client.wait_closed(Duration::from_secs(4)).await;
    let elapsed = start.elapsed();
    let reply = setup.refresh(EJEMPLO).await;

    assert_eq!(
        (
            closed,
            elapsed >= Duration::from_millis(2250),
            outcome(&reply)
        ),
        (true, true, (StatusCode::CREATED, "pending".to_string()))
    );
}

/// TC-023
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tc_023_any_message_resets_the_silence() {
    let setup = scaled_setup().await;
    let mut client = setup.connect(OTRO, FP_B).await;
    client.set_auto_pong(false);

    // No pongs, `hola` every 20 s scaled, for 120 s scaled.
    let mut events = Vec::new();
    for _ in 0..6 {
        client.send_text("hola").await;
        events.extend(client.received_within(Duration::from_secs(1)).await);
    }
    let open = setup.still_open(&mut client, OTRO).await;

    assert_eq!((events, open), (vec![], true));
}

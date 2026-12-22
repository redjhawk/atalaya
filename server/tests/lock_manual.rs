//! Manual lock orders (#127): `POST /policies/{device}/lock` and
//! `POST /policies/{device}/unlock`. TC-024..TC-032.

mod common;

use axum::http::{Method, StatusCode};
use common::lock::*;
use common::{FP_A, FP_C, HEADER, NAME, Reply, SECOND, command_id, ids, reply, request};
use serde_json::Value;

/// Mon 5 Jan 2026, 15:00 Madrid: inside `ALLDAY` and away from its changes.
fn mon_afternoon_winter() -> i64 {
    at_utc("2026-01-05T14:00:00Z")
}

/// `(status, type, reason, status field)` of a manual order reply.
fn summary(reply: &Reply) -> (StatusCode, Value, Value, Value) {
    let body = reply.json();
    (
        reply.status,
        body["type"].clone(),
        body["reason"].clone(),
        body["status"].clone(),
    )
}

/// TC-024
#[tokio::test]
async fn tc_024_a_manual_order_ignores_the_body_and_the_header() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let variants: [(&str, &[(&str, &str)]); 4] = [
        ("", &[]),
        ("garbage {", &[]),
        ("", &[(HEADER, FP_A)]),
        ("garbage {", &[(HEADER, FP_A)]),
    ];

    let mut seen = Vec::new();
    let mut expected = Vec::new();
    for (route, type_) in [("unlock", "UNLOCK"), ("lock", "LOCK")] {
        for (body, headers) in variants {
            let path = format!("/policies/{DEV_A}/{route}");
            let reply = reply(
                &env.routers.panel,
                request(Method::POST, &path, headers, body),
            )
            .await;
            seen.push(summary(&reply));
            expected.push((
                StatusCode::CREATED,
                Value::from(type_),
                Value::from("manual"),
                Value::from("pending"),
            ));
            // Delivered and acked, so the next request creates a new one.
            env.drain(DEV_A, FP_A).await;
        }
    }

    assert_eq!(seen, expected);
}

/// TC-025
#[tokio::test]
async fn tc_025_repeating_a_pending_order_returns_the_same_command() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let first = env.unlock(DEV_A).await;

    let second = env.unlock(DEV_A).await;
    let delivered = ids(&env.commands(DEV_A, FP_A).await);

    assert_eq!(
        (second.status, command_id(&second), delivered),
        (StatusCode::OK, command_id(&first), vec![command_id(&first)])
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_a_pending_schedule_lock_becomes_manual() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.put_ok(DEV_A, &allday()).await;

    let manual = env.lock(DEV_A).await;
    let delivered = commands_of(&env.commands(DEV_A, FP_A).await);
    let lock = delivered
        .iter()
        .find(|command| command["type"] == "LOCK")
        .cloned()
        .unwrap_or_default();

    assert_eq!(
        (
            manual.status,
            manual.json()["reason"].clone(),
            lock["id"].clone(),
            lock["reason"].clone()
        ),
        (
            StatusCode::OK,
            Value::from("manual"),
            manual.json()["id"].clone(),
            Value::from("manual")
        )
    );
}

/// TC-027
#[tokio::test]
async fn tc_027_the_last_order_wins() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let lock = command_id(&env.lock(DEV_A).await);

    let unlock = env.unlock(DEV_A).await;
    let delivered = ids(&env.commands(DEV_A, FP_A).await);

    assert!(
        unlock.status == StatusCode::CREATED
            && unlock.json()["type"] == "UNLOCK"
            && command_id(&unlock) != lock
            && delivered == vec![command_id(&unlock)],
        "{unlock:?} {delivered:?}"
    );
}

/// TC-028: the created command and the pending one answered `200` are sent
/// over the open connection before the response; a failed send, or no
/// connection, answers `pending`. (A second `lock` after the first was sent
/// creates a new command, FR-LOCK-042, so the `200` path is taken with a
/// command left pending by a failed send.)
#[tokio::test]
async fn tc_028_an_order_is_sent_over_the_open_connection_before_the_response() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let mut client = env.connect(DEV_A, FP_A).await;
    client.expect_nothing(SECOND).await;

    let sent = env.lock(DEV_A).await;
    let pushed = client.recv_command(SECOND).await.unwrap_or_default();

    env.db
        .execute(
            "CREATE TRIGGER fail_send BEFORE UPDATE OF status ON commands \
             WHEN NEW.status = 'sent' BEGIN SELECT RAISE(ABORT, 'injected fault'); END;",
        )
        .await;
    let failed = env.unlock(DEV_A).await;
    let nothing = client.received_within(SECOND).await;
    env.db.execute("DROP TRIGGER fail_send;").await;

    let repeated = env.unlock(DEV_A).await;
    let pushed_again = client.recv_command(SECOND).await.unwrap_or_default();

    client.close().await;
    let unconnected = env.lock(DEV_A).await;

    assert_eq!(
        (
            (
                sent.status,
                sent.json()["status"].clone(),
                pushed["id"].clone()
            ),
            (
                failed.status,
                failed.json()["status"].clone(),
                nothing.len()
            ),
            (
                repeated.status,
                repeated.json()["status"].clone(),
                command_id(&repeated),
                pushed_again["id"].clone()
            ),
            (unconnected.status, unconnected.json()["status"].clone()),
        ),
        (
            (
                StatusCode::CREATED,
                Value::from("sent"),
                sent.json()["id"].clone()
            ),
            (StatusCode::CREATED, Value::from("pending"), 0),
            (
                StatusCode::OK,
                Value::from("sent"),
                command_id(&failed),
                Value::from(command_id(&failed))
            ),
            (StatusCode::CREATED, Value::from("pending")),
        )
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_the_desired_state_follows_the_last_order_against_the_schedules() {
    let env = LockEnv::new(mon_afternoon_winter()).await;
    env.enrol_revoked();
    env.put_ok(DEV_A, &allday()).await;
    env.put_ok(DEV_REV, &allday()).await;

    let mut seen = Vec::new();
    env.unlock(DEV_A).await;
    seen.push(env.desired(DEV_A).await);
    env.unlock(DEV_A).await;
    seen.push(env.desired(DEV_A).await);
    env.lock(DEV_A).await;
    seen.push(env.desired(DEV_A).await);
    env.unlock(DEV_REV).await;
    seen.push(env.desired(DEV_REV).await);

    assert_eq!(
        seen,
        ["NORMAL", "NORMAL", "LOCKED", "NORMAL"].map(Value::from)
    );
}

/// TC-030
#[tokio::test]
async fn tc_030_an_order_after_delivery_creates_a_new_command() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let first = command_id(&env.lock(DEV_A).await);
    env.commands(DEV_A, FP_A).await;

    let second = env.lock(DEV_A).await;

    assert!(
        second.status == StatusCode::CREATED && command_id(&second) != first,
        "{second:?}"
    );
}

/// TC-031
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_031_concurrent_orders_leave_at_most_one_pending_lock_command() {
    let env = LockEnv::new(mon_noon_winter()).await;

    for round in 0..20 {
        let tasks: Vec<_> = (0..10)
            .map(|n| {
                let panel = env.routers.panel.clone();
                tokio::spawn(async move {
                    let request = if n % 2 == 0 {
                        lock_request(DEV_A)
                    } else {
                        unlock_request(DEV_A)
                    };
                    reply(&panel, request).await
                })
            })
            .collect();
        for task in tasks {
            task.await.unwrap();
        }
        let desired = env.desired(DEV_A).await;
        let received = lock_unlock(&env.commands(DEV_A, FP_A).await);

        let expected_desired = match received.first().map(|(kind, _)| kind.as_str()) {
            Some("LOCK") => Value::from("LOCKED"),
            _ => Value::from("NORMAL"),
        };
        assert!(
            received.len() == 1 && desired == expected_desired,
            "round {round}: {received:?} with desired {desired}"
        );
    }
}

/// TC-032
#[tokio::test]
async fn tc_032_an_unknown_device_gets_404_and_nothing_is_created() {
    let env = LockEnv::new(mon_noon_winter()).await;
    // Given: the routes exist, so a 404 below is about the device.
    assert_eq!(env.lock(DEV_A).await.status, StatusCode::CREATED);

    let statuses = (
        env.lock(DEV_GONE).await.status,
        env.unlock(DEV_GONE).await.status,
    );
    env.db.cli().enrol(DEV_GONE, NAME, FP_C);
    let later = commands_of(&env.commands(DEV_GONE, FP_C).await);

    assert_eq!(
        (statuses, later),
        ((StatusCode::NOT_FOUND, StatusCode::NOT_FOUND), vec![])
    );
}

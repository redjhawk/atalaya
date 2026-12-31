//! Helpers of the `ANTI_THEFT_CHANGED` notice cases (#238, part of #146):
//! the command type, readers of the stored notices of a device, the fault
//! that breaks the `commands` table, and the device's own activation.
//!
//! The environment is `LockEnv` (both routers, manual clock, `dev-a` with
//! `FP_A`, `dev-b` with `FP_B`).

use std::time::Instant;

use axum::http::Method;
use serde_json::Value;

use super::lock::LockEnv;
use super::ws::{Event, WsClient};
use super::{CommandRow, HEADER, Reply, SECOND, request};

/// The command type of the notice.
pub const NOTICE: &str = "ANTI_THEFT_CHANGED";

/// Makes every insert into `commands` fail: a fault injected in the test
/// database only.
pub const COMMAND_FAULT: &str = "CREATE TRIGGER fail_command BEFORE INSERT ON commands \
     BEGIN SELECT RAISE(ABORT, 'command fault'); END;";
/// Removes `COMMAND_FAULT`.
pub const REMOVE_COMMAND_FAULT: &str = "DROP TRIGGER fail_command;";

/// The notices of `device`, by id, in any status, read without delivering.
pub async fn notices(env: &LockEnv, device: &str) -> Vec<CommandRow> {
    env.db
        .commands(device)
        .await
        .into_iter()
        .filter(|command| command.kind == NOTICE)
        .collect()
}

/// The notices of `device` in `status`.
pub async fn notices_in(env: &LockEnv, device: &str, status: &str) -> Vec<CommandRow> {
    env.db.commands_with(device, NOTICE, status).await
}

/// The number of notices of `device`.
pub async fn notice_count(env: &LockEnv, device: &str) -> usize {
    notices(env, device).await.len()
}

/// The ids of the notices of `device`.
pub async fn notice_ids(env: &LockEnv, device: &str) -> Vec<i64> {
    notices(env, device)
        .await
        .into_iter()
        .map(|command| command.id)
        .collect()
}

/// The id of the only notice of `device`; fails unless there is exactly one.
pub async fn only_notice(env: &LockEnv, device: &str) -> i64 {
    let ids = notice_ids(env, device).await;
    assert_eq!(ids.len(), 1, "exactly one notice is expected: {ids:?}");
    ids[0]
}

/// The id of the newest notice of `device`; fails when there is none.
pub async fn newest_notice(env: &LockEnv, device: &str) -> i64 {
    *notice_ids(env, device)
        .await
        .last()
        .expect("a notice exists")
}

/// `POST /anti-theft-status/{device}/activate` on the device API with the
/// fingerprint.
pub async fn device_activate(env: &LockEnv, device: &str, fingerprint: &str) -> Reply {
    env.device_api(request(
        Method::POST,
        &format!("/anti-theft-status/{device}/activate"),
        &[(HEADER, fingerprint)],
        "",
    ))
    .await
}

/// The notices among `commands`, in order. Since #242 every anti-theft event
/// also leaves a `RELOAD_ANTI_THEFT`, which the notice cases leave aside.
pub fn only_notices(commands: &[Value]) -> Vec<Value> {
    commands
        .iter()
        .filter(|command| command["type"] == NOTICE)
        .cloned()
        .collect()
}

/// The text of the next notice message on `client` within one second,
/// skipping the other commands; `None` when none comes.
pub async fn recv_notice_text(client: &mut WsClient) -> Option<String> {
    let deadline = Instant::now() + SECOND;
    loop {
        let wait = deadline.saturating_duration_since(Instant::now());
        match client.next_message(wait).await {
            Event::Ping => continue,
            Event::Text(text) => {
                let command: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                if command["type"] == NOTICE {
                    return Some(text);
                }
            }
            _ => return None,
        }
    }
}

/// The next notice on `client` within one second, other commands skipped.
pub async fn recv_notice(client: &mut WsClient) -> Option<Value> {
    recv_notice_text(client)
        .await
        .and_then(|text| serde_json::from_str(&text).ok())
}

/// Takes the commands of `dev-a` over HTTP and acks each `ok`; returns how
/// many there were.
pub async fn confirm_all(env: &LockEnv, device: &str, fingerprint: &str) -> usize {
    env.drain(device, fingerprint).await.len()
}

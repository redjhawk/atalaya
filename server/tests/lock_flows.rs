//! The feature paths of #127 against a running server over TCP, with the
//! system clock. The enabled schedules cover the whole week (`ALLDAY`), so
//! the paths do not depend on the hour they run at. TC-077..TC-080.

mod common;

use common::lock::*;
use common::{Cli, FP_A, HEADER, NAME, RunningServer, exchange_over_tcp, now_ms, until_past};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A server on a fresh database with `dev-a` enrolled with `FP_A`.
struct Flow {
    _dir: TempDir,
    server: RunningServer,
}

impl Flow {
    async fn start() -> Self {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("atalaya.db");
        Cli::database(&path).enrol(DEV_A, NAME, FP_A);
        let server = RunningServer::start(&path).await;
        Self { _dir: dir, server }
    }

    async fn call(
        &self,
        panel: bool,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> (u16, Value) {
        let addr = if panel {
            self.server.panel
        } else {
            self.server.device
        };
        let (status_line, body) = exchange_over_tcp(addr, method, path, headers, body).await;
        let code = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or_default();
        let value = serde_json::from_slice(&body)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
        (code, value)
    }

    async fn get_schedules(&self) -> (u16, Value) {
        self.call(true, "GET", "/policies/dev-a/lock-schedules", &[], "")
            .await
    }

    async fn put(&self, body: &str) -> (u16, Value) {
        self.call(
            true,
            "PUT",
            "/policies/dev-a/lock-schedules",
            &[("content-type", "application/json")],
            body,
        )
        .await
    }

    async fn order(&self, route: &str) -> (u16, Value) {
        self.call(true, "POST", &format!("/policies/dev-a/{route}"), &[], "")
            .await
    }

    async fn state(&self) -> Value {
        self.call(true, "GET", "/policies/dev-a/lock-state", &[], "")
            .await
            .1
    }

    async fn device_schedules(&self) -> (u16, Value) {
        self.call(false, "GET", "/lock-schedules/dev-a", &[(HEADER, FP_A)], "")
            .await
    }

    async fn commands(&self) -> Vec<Value> {
        self.call(false, "GET", "/commands/dev-a", &[(HEADER, FP_A)], "")
            .await
            .1["commands"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    async fn ack(&self, id: &Value) -> (u16, Value) {
        self.call(
            false,
            "POST",
            "/commands/dev-a/ack",
            &[(HEADER, FP_A), ("content-type", "application/json")],
            &json!({ "id": id, "status": "ok" }).to_string(),
        )
        .await
    }

    async fn stop(self) {
        self.server.stop().await;
    }
}

/// `(type, reason, status)` of each command, sorted by type; `reason` is
/// `null` when absent.
fn summary(commands: &[Value]) -> Value {
    let mut seen: Vec<Value> = commands
        .iter()
        .map(|c| {
            json!([
                c["type"],
                c.get("reason").cloned().unwrap_or(Value::Null),
                c["status"]
            ])
        })
        .collect();
    seen.sort_by_key(|entry| entry[0].to_string());
    Value::Array(seen)
}

fn disabled_pair() -> String {
    set_of(&[
        r#"{"days":["mon","tue","wed","thu","fri"],"start":"22:00","end":"07:00","enabled":false}"#,
        r#"{"days":["sat"],"start":"14:00","end":"16:00","enabled":false}"#,
    ])
}

/// Path 2: `ALLDAY` stored, its `RELOAD_LOCK_SCHEDULES` and `LOCK` acked.
async fn locked_by_schedule(flow: &Flow) {
    flow.put(&allday()).await;
    for command in flow.commands().await {
        flow.ack(&command["id"]).await;
    }
}

/// Path 3 up to the end: a manual `UNLOCK` in force and acked.
async fn unlocked_by_hand(flow: &Flow) {
    locked_by_schedule(flow).await;
    flow.order("unlock").await;
    for command in flow.commands().await {
        flow.ack(&command["id"]).await;
    }
}

/// TC-077
#[tokio::test]
async fn tc_077_store_and_read_the_schedules() {
    let flow = Flow::start().await;
    let pair = common::json(&disabled_pair());
    let mut seen = Vec::new();

    seen.push(json!(flow.get_schedules().await));
    seen.push(flow.state().await);
    seen.push(json!(flow.put(&disabled_pair()).await));
    seen.push(json!(flow.get_schedules().await));
    seen.push(json!(flow.device_schedules().await));
    let commands = flow.commands().await;
    seen.push(summary(&commands));
    let acked = flow
        .ack(commands.first().map_or(&Value::Null, |c| &c["id"]))
        .await;
    seen.push(json!([acked.0, acked.1["status"]]));
    seen.push(flow.state().await);
    let monday = set_of(&[r#"{"days":["monday"],"start":"22:00","end":"07:00","enabled":true}"#]);
    let rejected = flow.put(&monday).await;
    seen.push(json!([
        rejected.0,
        rejected.1.as_str().is_some_and(|t| t.contains("days"))
    ]));
    seen.push(json!(flow.get_schedules().await));
    seen.push(Value::Array(flow.commands().await));
    flow.stop().await;

    assert_eq!(
        seen,
        vec![
            json!([200, {"schedules": []}]),
            empty_state(),
            json!([200, pair]),
            json!([200, pair]),
            json!([200, pair]),
            json!([["RELOAD_LOCK_SCHEDULES", null, "sent"]]),
            json!([200, "ok"]),
            empty_state(),
            json!([400, true]),
            json!([200, pair]),
            json!([]),
        ]
    );
}

/// TC-078
#[tokio::test]
async fn tc_078_schedules_that_cover_now_lock_the_device() {
    let flow = Flow::start().await;
    let mut seen = Vec::new();

    seen.push(json!(flow.put(&allday()).await.0));
    let state = flow.state().await;
    seen.push(json!([state["state"], state["desired"]]));
    let commands = flow.commands().await;
    seen.push(summary(&commands));
    for command in &commands {
        flow.ack(&command["id"]).await;
    }
    let state = flow.state().await;
    let since = state["since"].as_i64().unwrap_or_default();
    let recent = (now_ms() - 30_000..=now_ms()).contains(&since);
    seen.push(json!([
        state["state"],
        state["origin"],
        recent,
        state["desired"]
    ]));
    flow.stop().await;

    assert_eq!(
        seen,
        vec![
            json!(200),
            json!(["NORMAL", "LOCKED"]),
            json!([
                ["LOCK", "schedule", "sent"],
                ["RELOAD_LOCK_SCHEDULES", null, "sent"]
            ]),
            json!(["LOCKED", "SCHEDULE", true, "LOCKED"]),
        ]
    );
}

/// TC-079
#[tokio::test]
async fn tc_079_manual_orders_override_the_schedules() {
    let flow = Flow::start().await;
    locked_by_schedule(&flow).await;
    let first_since = flow.state().await["since"].clone();
    let mut seen = Vec::new();

    let (code, unlock) = flow.order("unlock").await;
    seen.push(json!([
        code,
        unlock["type"],
        unlock["reason"],
        unlock["status"]
    ]));
    let state = flow.state().await;
    seen.push(json!([state["state"], state["origin"], state["desired"]]));
    let (code, repeated) = flow.order("unlock").await;
    seen.push(json!([code, repeated["id"] == unlock["id"]]));
    let (code, lock) = flow.order("lock").await;
    seen.push(json!([
        code,
        lock["type"],
        lock["reason"],
        lock["status"],
        lock["id"] != unlock["id"]
    ]));
    let delivered: Vec<Value> = flow
        .commands()
        .await
        .iter()
        .map(|c| c["id"].clone())
        .collect();
    seen.push(json!(delivered == vec![lock["id"].clone()]));
    seen.push(json!(flow.ack(&unlock["id"]).await.0));
    flow.ack(&lock["id"]).await;
    let state = flow.state().await;
    seen.push(json!([
        state["state"],
        state["origin"],
        state["since"] == first_since,
        state["desired"]
    ]));
    until_past(first_since.as_i64().unwrap_or_default(), 2).await;
    let (code, second_unlock) = flow.order("unlock").await;
    seen.push(json!([
        code,
        second_unlock["type"],
        second_unlock["reason"]
    ]));
    let delivered = flow.commands().await;
    for command in &delivered {
        flow.ack(&command["id"]).await;
    }
    let state = flow.state().await;
    let later =
        state["since"].as_i64().unwrap_or_default() > first_since.as_i64().unwrap_or(i64::MAX);
    seen.push(json!([
        state["state"],
        state["origin"],
        later,
        state["desired"]
    ]));
    seen.push(Value::Array(flow.commands().await));
    flow.stop().await;

    assert_eq!(
        seen,
        vec![
            json!([201, "UNLOCK", "manual", "pending"]),
            json!(["LOCKED", "SCHEDULE", "NORMAL"]),
            json!([200, true]),
            json!([201, "LOCK", "manual", "pending", true]),
            json!(true),
            json!(404),
            json!(["LOCKED", "MANUAL", true, "LOCKED"]),
            json!([201, "UNLOCK", "manual"]),
            json!(["NORMAL", "MANUAL", true, "NORMAL"]),
            json!([]),
        ]
    );
}

/// TC-080
#[tokio::test]
async fn tc_080_a_put_ends_the_manual_order() {
    let flow = Flow::start().await;
    unlocked_by_hand(&flow).await;
    let mut seen = Vec::new();

    seen.push(json!(flow.put(&allday()).await.0));
    seen.push(flow.state().await["desired"].clone());
    let commands = flow.commands().await;
    seen.push(summary(&commands));
    for command in &commands {
        flow.ack(&command["id"]).await;
    }
    seen.push(json!(flow.put(EMPTY_SET).await));
    seen.push(flow.state().await["desired"].clone());
    let commands = flow.commands().await;
    seen.push(summary(&commands));
    for command in &commands {
        flow.ack(&command["id"]).await;
    }
    seen.push(json!(flow.device_schedules().await));
    let state = flow.state().await;
    seen.push(json!([state["state"], state["origin"], state["desired"]]));
    flow.stop().await;

    assert_eq!(
        seen,
        vec![
            json!(200),
            json!("LOCKED"),
            json!([
                ["LOCK", "schedule", "sent"],
                ["RELOAD_LOCK_SCHEDULES", null, "sent"]
            ]),
            json!([200, {"schedules": []}]),
            json!("NORMAL"),
            json!([
                ["RELOAD_LOCK_SCHEDULES", null, "sent"],
                ["UNLOCK", "schedule", "sent"]
            ]),
            json!([200, {"schedules": []}]),
            json!(["NORMAL", "SCHEDULE", "NORMAL"]),
        ]
    );
}

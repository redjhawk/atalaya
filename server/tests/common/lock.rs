//! Helpers of the lock schedule cases (#127): the fixtures of the test
//! cases, request builders for the new routes, and `LockEnv`, both routers of
//! one server on a temporary database with a controlled clock.
//!
//! Instants are fixed: 5 January 2026 is a Monday in winter (Madrid is
//! UTC+1), 6 July 2026 a Monday in summer (UTC+2).

use std::net::SocketAddr;

use atalaya_server::lock::{self, TickReport};
use atalaya_server::retention::Clock;
use atalaya_server::{Config, KeepAlive, Routers, Zone, routers_with};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::Value;

use super::{
    Db, FP_A, FP_B, FP_C, HEADER, NAME, Reply, ack, commands_request, default_header, reply,
    request, ws,
};

/// The devices of the cases.
pub const DEV_A: &str = "dev-a";
pub const DEV_B: &str = "dev-b";
/// Never enrolled.
pub const DEV_GONE: &str = "dev-gone";
/// Enrolled with `FP_C`, then revoked.
pub const DEV_REV: &str = "dev-rev";

/// `NIGHT`: Monday to Friday, 22:00 to 07:00.
pub const NIGHT: &str =
    r#"{"days":["mon","tue","wed","thu","fri"],"start":"22:00","end":"07:00","enabled":true}"#;
/// `MON_NIGHT`: Monday, 22:00 to 07:00.
pub const MON_NIGHT: &str = r#"{"days":["mon"],"start":"22:00","end":"07:00","enabled":true}"#;
const ALL_DAYS: &str = r#"["mon","tue","wed","thu","fri","sat","sun"]"#;

/// `ALLDAY`: every day 00:00–12:00 and 12:00–00:00, both enabled.
pub fn allday() -> String {
    set_of(&[
        &daily("00:00", "12:00", true),
        &daily("12:00", "00:00", true),
    ])
}

/// One schedule on every day of the week.
pub fn daily(start: &str, end: &str, enabled: bool) -> String {
    format!(r#"{{"days":{ALL_DAYS},"start":"{start}","end":"{end}","enabled":{enabled}}}"#)
}

/// `{"schedules":[…]}` with the given schedules, as JSON text.
pub fn set_of(schedules: &[&str]) -> String {
    format!(r#"{{"schedules":[{}]}}"#, schedules.join(","))
}

/// The empty set.
pub const EMPTY_SET: &str = r#"{"schedules":[]}"#;

/// Unix ms of an RFC 3339 instant, e.g. `at_utc("2026-01-05T21:00:00Z")`.
pub fn at_utc(instant: &str) -> i64 {
    instant
        .parse::<jiff::Timestamp>()
        .expect("an RFC 3339 instant")
        .as_millisecond()
}

/// Mon 5 Jan 2026, 12:00 Madrid: no `NIGHT` slot covers it.
pub fn mon_noon_winter() -> i64 {
    at_utc("2026-01-05T11:00:00Z")
}

/// `{"state":…,"origin":…,"since":…,"desired":…}` as a value.
pub fn lock_state(state: &str, origin: Option<&str>, since: Option<i64>, desired: &str) -> Value {
    serde_json::json!({ "state": state, "origin": origin, "since": since, "desired": desired })
}

/// The whole lock state body of a device that has no lock command (#130
/// added `last_command`, `null` here).
pub fn empty_state() -> Value {
    let mut body = lock_state("NORMAL", None, None, "NORMAL");
    body["last_command"] = Value::Null;
    body
}

/// The four FR-LOCK-055 fields of a lock state body, without the
/// `last_command` that #130 added.
pub fn core_fields(body: &Value) -> Value {
    let mut body = body.clone();
    if let Some(object) = body.as_object_mut() {
        object.remove("last_command");
    }
    body
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

/// `{method} /policies/{device}/lock-schedules` with `body` and no header.
pub fn lock_schedules_request(device: &str, method: Method, body: &str) -> Request<Body> {
    request(
        method,
        &format!("/policies/{device}/lock-schedules"),
        &[("content-type", "application/json")],
        body,
    )
}

/// `POST /policies/{device}/lock` with no header and no body.
pub fn lock_request(device: &str) -> Request<Body> {
    request(Method::POST, &format!("/policies/{device}/lock"), &[], "")
}

/// `POST /policies/{device}/unlock` with no header and no body.
pub fn unlock_request(device: &str) -> Request<Body> {
    request(Method::POST, &format!("/policies/{device}/unlock"), &[], "")
}

/// `GET /policies/{device}/lock-state` with no header.
pub fn lock_state_request(device: &str) -> Request<Body> {
    request(
        Method::GET,
        &format!("/policies/{device}/lock-state"),
        &[],
        "",
    )
}

/// `GET /lock-schedules/{device}` with the fingerprint, when given.
pub fn device_schedules_request(device: &str, fingerprint: Option<&str>) -> Request<Body> {
    let headers: Vec<(&str, &str)> = fingerprint.map(|fp| (HEADER, fp)).into_iter().collect();
    request(
        Method::GET,
        &format!("/lock-schedules/{device}"),
        &headers,
        "",
    )
}

// ---------------------------------------------------------------------------
// Reading command lists
// ---------------------------------------------------------------------------

/// The `commands` array of a query body (empty when absent).
pub fn commands_of(reply: &Reply) -> Vec<Value> {
    reply.json()["commands"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// `(type, reason)` of each command of a query body, in body order; the
/// reason is `None` when the command has no `reason` key.
pub fn lock_commands(reply: &Reply) -> Vec<(String, Option<String>)> {
    commands_of(reply)
        .iter()
        .map(|command| {
            (
                command["type"].as_str().unwrap_or_default().to_string(),
                command
                    .get("reason")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            )
        })
        .collect()
}

/// `(type, reason)` literal for the comparisons.
pub fn kind(kind: &str, reason: Option<&str>) -> (String, Option<String>) {
    (kind.to_string(), reason.map(str::to_string))
}

/// The `LOCK`/`UNLOCK` of a query body, as `(type, reason)`.
pub fn lock_unlock(reply: &Reply) -> Vec<(String, Option<String>)> {
    lock_commands(reply)
        .into_iter()
        .filter(|(kind, _)| kind == "LOCK" || kind == "UNLOCK")
        .collect()
}

/// The sorted keys of a JSON object.
pub fn keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

/// The five keys of a `LOCK`/`UNLOCK`, sorted.
pub const FIVE_KEYS: [&str; 5] = ["created_at", "id", "reason", "status", "type"];
/// The four keys of every other command, sorted.
pub const FOUR_KEYS: [&str; 4] = ["created_at", "id", "status", "type"];

/// Whether `check` holds within `DEADLINE`, for effects that a command
/// connection applies on its own task (an ack received over it).
pub async fn eventually<F, Fut>(mut check: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let deadline = std::time::Instant::now() + super::DEADLINE;
    loop {
        if check().await {
            return true;
        }
        if std::time::Instant::now() > deadline {
            return false;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

// ---------------------------------------------------------------------------
// The environment
// ---------------------------------------------------------------------------

/// A migrated database, both routers of one server built with a manual clock
/// and a zone, and the device router served on a loopback port for the
/// command connection.
pub struct LockEnv {
    pub db: Db,
    pub routers: Routers,
    pub clock: Clock,
    pub zone: Zone,
    pub device_addr: SocketAddr,
}

impl LockEnv {
    /// `Europe/Madrid` (the default zone), clock at `now`, `dev-a` (`FP_A`)
    /// and `dev-b` (`FP_B`) enrolled.
    pub async fn new(now: i64) -> Self {
        Self::with_zone(now, Config::from_lookup(|_| None).unwrap().timezone).await
    }

    /// As `new`, with the zone that `ATALAYA_TIMEZONE=value` configures.
    pub async fn with_timezone(now: i64, value: &str) -> Self {
        let value = value.to_string();
        let config =
            Config::from_lookup(|name| (name == "ATALAYA_TIMEZONE").then(|| value.clone()))
                .expect("a valid zone");
        Self::with_zone(now, config.timezone).await
    }

    pub async fn with_zone(now: i64, zone: Zone) -> Self {
        let db = Db::migrated().await;
        let env = Self::on(db, now, zone).await;
        env.db.cli().enrol(DEV_A, NAME, FP_A);
        env.db.cli().enrol(DEV_B, NAME, FP_B);
        env
    }

    /// Both routers on an existing database, with nothing enrolled.
    pub async fn on(db: Db, now: i64, zone: Zone) -> Self {
        let clock = Clock::manual(now);
        let routers = routers_with(
            db.pool.clone(),
            default_header(),
            KeepAlive::default(),
            clock.clone(),
            zone.clone(),
        );
        let device_addr = ws::serve(routers.device.clone()).await;
        Self {
            db,
            routers,
            clock,
            zone,
            device_addr,
        }
    }

    /// Enrols `dev-rev` with `FP_C` and revokes it.
    pub fn enrol_revoked(&self) {
        self.db.cli().enrol(DEV_REV, NAME, FP_C);
        self.db.cli().revoke(DEV_REV);
    }

    pub fn revoke(&self, device: &str) {
        self.db.cli().revoke(device);
    }

    pub async fn panel(&self, request: Request<Body>) -> Reply {
        reply(&self.routers.panel, request).await
    }

    pub async fn device_api(&self, request: Request<Body>) -> Reply {
        reply(&self.routers.device, request).await
    }

    pub async fn get_schedules(&self, device: &str) -> Reply {
        self.panel(lock_schedules_request(device, Method::GET, ""))
            .await
    }

    pub async fn put_schedules(&self, device: &str, body: &str) -> Reply {
        self.panel(lock_schedules_request(device, Method::PUT, body))
            .await
    }

    /// A `PUT` that must answer `200`.
    pub async fn put_ok(&self, device: &str, body: &str) {
        let reply = self.put_schedules(device, body).await;
        assert_eq!(
            reply.status,
            StatusCode::OK,
            "PUT {body} must succeed: {}",
            reply.text()
        );
    }

    pub async fn lock(&self, device: &str) -> Reply {
        self.panel(lock_request(device)).await
    }

    pub async fn unlock(&self, device: &str) -> Reply {
        self.panel(unlock_request(device)).await
    }

    pub async fn state(&self, device: &str) -> Reply {
        self.panel(lock_state_request(device)).await
    }

    /// The `desired` field of the lock state.
    pub async fn desired(&self, device: &str) -> Value {
        self.state(device).await.json()["desired"].clone()
    }

    pub async fn device_schedules(&self, device: &str, fingerprint: Option<&str>) -> Reply {
        self.device_api(device_schedules_request(device, fingerprint))
            .await
    }

    /// `GET /commands/{device}` with `fingerprint`.
    pub async fn commands(&self, device: &str, fingerprint: &str) -> Reply {
        self.device_api(commands_request(device, Some(fingerprint)))
            .await
    }

    pub async fn ack(&self, device: &str, fingerprint: &str, id: i64, status: &str) -> Reply {
        ack(&self.routers.device, device, fingerprint, id, status).await
    }

    /// Takes the device's commands and acks each one `ok`; returns them.
    pub async fn drain(&self, device: &str, fingerprint: &str) -> Vec<Value> {
        let commands = commands_of(&self.commands(device, fingerprint).await);
        for command in &commands {
            let id = command["id"].as_i64().unwrap_or_default();
            self.ack(device, fingerprint, id, "ok").await;
        }
        commands
    }

    /// One slot-change tick at the clock's "now".
    pub async fn tick(&self) -> TickReport {
        lock::tick(
            &self.db.pool,
            &self.clock,
            &self.zone,
            &self.routers.connections,
        )
        .await
    }

    /// Sets the clock to `now` and runs one tick.
    pub async fn tick_at(&self, now: i64) -> TickReport {
        self.clock.set(now);
        self.tick().await
    }

    /// Opens the command connection of `device`; fails unless `101`.
    pub async fn connect(&self, device: &str, fingerprint: &str) -> ws::WsClient {
        match ws::WsClient::connect(self.device_addr, device, Some(fingerprint)).await {
            Ok(client) => client,
            Err(refused) => panic!("GET /ws/{device} must open, got {}", refused.status_line),
        }
    }

    /// The schedules of the panel `GET`, the lock state and the commands
    /// the device would receive next, to check that nothing changed. The
    /// commands are consumed.
    pub async fn snapshot(&self, device: &str, fingerprint: &str) -> (Value, Value, Vec<Value>) {
        (
            self.get_schedules(device).await.json(),
            self.state(device).await.json(),
            commands_of(&self.commands(device, fingerprint).await),
        )
    }
}

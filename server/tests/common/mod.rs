//! Shared helpers for the integration tests: the example values of the test
//! cases, a runner for the `atalaya-server` binary, readers of the database
//! file, and request builders for the routers and for real TCP listeners.
//!
//! Every value here is fake: fingerprints are one repeated hex digit and
//! locations are round numbers.

#![allow(dead_code)]

pub mod alerts;
pub mod anti_theft;
pub mod bursts;
pub mod device_info;
pub mod lock;
pub mod notice;
pub mod ws;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use atalaya_server::retention::Clock;
use atalaya_server::{
    Config, KeepAlive, Routers, Server, device_router, open_database, panel_router,
    panel_router_with_clock, routers,
};
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderName, Method, Request, StatusCode, header};
use serde_json::Value;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{AssertSqlSafe, Connection, Row, SqliteConnection, SqlitePool};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tower::ServiceExt;

/// 64 × `a`.
pub const FP_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
/// 64 × `b`.
pub const FP_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
/// 64 × `c`.
pub const FP_C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
/// 64 × `f`, enrolled to no device.
pub const FP_F: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
/// 64 × `A`, the uppercase form of `FP_A`.
pub const FP_A_UPPER: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

pub const NAME: &str = "Móvil de ejemplo";

/// Fix `F1` of the test cases.
pub const F1: &str =
    r#"{"id":"fix-0001","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"}"#;

/// Fix `F2` of the test cases.
pub const F2: &str =
    r#"{"id":"fix-0002","lat":10.5,"lon":20.25,"acc":3.0,"ts":1700000001000,"prov":"gps"}"#;

/// Sample `S1` of the test cases.
pub const S1: &str = r#"{"id":"s-1","ts":1700000000000,"battery":{"level":72,"charging":false},"network":{"type":"mobile","signal":-90}}"#;

/// A valid batch: `{"fixes":[F1]}`.
pub const VALID: &str = r#"{"fixes":[{"id":"fix-0001","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"}]}"#;

/// The success body of `VALID`.
pub const VALID_ACK: &str = r#"{"fixes":["fix-0001"],"samples":[]}"#;

/// A second valid batch: `{"fixes":[F2]}`.
pub const VALID_2: &str = r#"{"fixes":[{"id":"fix-0002","lat":10.5,"lon":20.25,"acc":3.0,"ts":1700000001000,"prov":"gps"}]}"#;

/// Three fixes and two samples, with ids deliberately not sorted.
pub const BATCH_3_2: &str = r#"{
  "fixes": [
    {"id":"fix-c","lat":10.5,"lon":20.25,"acc":3.0,"ts":1700000001000,"prov":"gps"},
    {"id":"fix-a","lat":-33.5,"lon":151.0,"acc":0,"ts":1700000002000,"prov":"network"},
    {"id":"fix-b","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000003000,"prov":"fused"}
  ],
  "samples": [
    {"id":"s-2","ts":1700000004000,"battery":{"level":100,"charging":true},"network":{"type":"wifi","signal":-60}},
    {"id":"s-1","ts":1700000005000,"battery":{"level":0,"charging":false},"network":{"type":"none"}}
  ]
}"#;

/// The success body of `BATCH_3_2`.
pub const R_3_2: &str = r#"{"fixes":["fix-c","fix-a","fix-b"],"samples":["s-2","s-1"]}"#;

/// The body limit, 1 MiB, in bytes.
pub const MIB: usize = 1_048_576;

/// The default fingerprint header.
pub const HEADER: &str = "x-client-cert-sha256";

/// How long a CLI call may take before the test kills it and fails.
pub const DEADLINE: Duration = Duration::from_secs(10);

/// A 64-character fingerprint made of one hex digit.
pub fn hex64(digit: char) -> String {
    digit.to_string().repeat(64)
}

pub fn default_header() -> HeaderName {
    HeaderName::from_static(HEADER)
}

/// Wall clock in Unix milliseconds, to bracket a request with `t0`/`t1`.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// Returns once the wall clock is at least `ms` milliseconds past `since`.
/// The server reads its own clock and offers no seam to set it; the cases
/// that use this only need two receptions in different milliseconds.
pub async fn until_past(since: i64, ms: i64) {
    while now_ms() < since + ms {
        tokio::task::yield_now().await;
    }
}

// ---------------------------------------------------------------------------
// Batch bodies
// ---------------------------------------------------------------------------

/// Parses a JSON literal of the test cases.
pub fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("the literal is JSON")
}

/// `F1` with another `id`.
pub fn fix(id: &str) -> Value {
    set(json(F1), "id", Value::from(id))
}

/// `S1` with another `id`.
pub fn sample(id: &str) -> Value {
    set(json(S1), "id", Value::from(id))
}

/// `item` with the field at the dotted `path` (`battery.level`) set to
/// `value`.
pub fn set(mut item: Value, path: &str, value: Value) -> Value {
    let (parent, field) = split_path(path);
    let mut target = &mut item;
    for key in parent {
        target = &mut target[key];
    }
    target[field] = value;
    item
}

/// `item` without the field at the dotted `path`.
pub fn without(mut item: Value, path: &str) -> Value {
    let (parent, field) = split_path(path);
    let mut target = &mut item;
    for key in parent {
        target = &mut target[key];
    }
    target
        .as_object_mut()
        .expect("the parent is an object")
        .remove(field);
    item
}

fn split_path(path: &str) -> (Vec<&str>, &str) {
    let mut keys: Vec<&str> = path.split('.').collect();
    let field = keys.pop().expect("a non-empty path");
    (keys, field)
}

/// `{"fixes":[…],"samples":[…]}` with both lists present.
pub fn batch(fixes: &[Value], samples: &[Value]) -> String {
    serde_json::json!({ "fixes": fixes, "samples": samples }).to_string()
}

/// `{"fixes":[…]}`.
pub fn fixes_only(fixes: &[Value]) -> String {
    serde_json::json!({ "fixes": fixes }).to_string()
}

/// `{"samples":[…]}`.
pub fn samples_only(samples: &[Value]) -> String {
    serde_json::json!({ "samples": samples }).to_string()
}

/// The item of `list` (`fixes` or `samples`) with `id` in `BATCH_3_2`.
pub fn item_of_batch_3_2(list: &str, id: &str) -> Value {
    json(BATCH_3_2)[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .cloned()
        .expect("the id is in BATCH_3_2")
}

/// `body` followed by spaces up to exactly `len` bytes.
pub fn padded(body: &str, len: usize) -> String {
    assert!(body.len() <= len, "the body is already longer than {len}");
    let mut text = String::with_capacity(len);
    text.push_str(body);
    text.extend(std::iter::repeat_n(' ', len - body.len()));
    text
}

// ---------------------------------------------------------------------------
// The CLI binary
// ---------------------------------------------------------------------------

/// What a finished CLI process left behind.
#[derive(Debug)]
pub struct Outcome {
    /// `None` when the process was killed (by a signal or on the deadline).
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    /// The process did not exit by itself within `DEADLINE`.
    pub timed_out: bool,
}

impl Outcome {
    pub fn succeeded(&self) -> bool {
        self.code == Some(0) && !self.timed_out
    }

    /// Exited by itself with a non-zero code.
    pub fn failed(&self) -> bool {
        !self.timed_out && self.code.is_some_and(|code| code != 0)
    }

    /// The only stdout line, when stdout is exactly one line.
    pub fn single_line(&self) -> Option<&str> {
        let mut lines = self.stdout.lines();
        match (lines.next(), lines.next()) {
            (Some(line), None) => Some(line),
            _ => None,
        }
    }

    /// Stdout is exactly one line and it contains `text`.
    pub fn confirms(&self, text: &str) -> bool {
        self.single_line().is_some_and(|line| line.contains(text))
    }
}

/// A way to run `atalaya-server` with a controlled environment: every
/// `ATALAYA_*` variable of the test process is removed, then the ones of the
/// case are set.
#[derive(Clone, Default)]
pub struct Cli {
    vars: Vec<(String, OsString)>,
    dir: Option<PathBuf>,
}

impl Cli {
    pub fn new() -> Self {
        Self::default()
    }

    /// A runner whose `ATALAYA_DATABASE_PATH` is `path`.
    pub fn database(path: &Path) -> Self {
        Self::new().env("ATALAYA_DATABASE_PATH", path)
    }

    pub fn env(mut self, name: &str, value: impl Into<OsString>) -> Self {
        self.vars.push((name.to_string(), value.into()));
        self
    }

    pub fn current_dir(mut self, dir: &Path) -> Self {
        self.dir = Some(dir.to_path_buf());
        self
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_atalaya-server"));
        command.args(args);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("ATALAYA_") {
                command.env_remove(name);
            }
        }
        for (name, value) in &self.vars {
            command.env(name, value);
        }
        if let Some(dir) = &self.dir {
            command.current_dir(dir);
        }
        command
    }

    /// Starts the binary without waiting for it.
    pub fn spawn(&self, args: &[&str]) -> Running {
        let child = self
            .command(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the atalaya-server binary starts");
        let pid = child.id();
        let (done, output) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(child.wait_with_output());
        });
        Running {
            pid,
            output,
            deadline: Instant::now() + DEADLINE,
        }
    }

    /// Runs the binary to completion, or kills it after `DEADLINE`.
    pub fn run(&self, args: &[&str]) -> Outcome {
        self.spawn(args).finish()
    }

    /// Runs a command that must succeed, as the "Given" of a case.
    pub fn expect_success(&self, args: &[&str]) {
        let outcome = self.run(args);
        assert!(outcome.succeeded(), "{args:?} must succeed: {outcome:?}");
    }

    pub fn enrol(&self, id: &str, name: &str, fingerprint: &str) {
        self.expect_success(&["device", "add", id, name, fingerprint]);
    }

    pub fn revoke(&self, id: &str) {
        self.expect_success(&["device", "revoke", id]);
    }

    /// Starts the server (no arguments) and returns once it has logged its
    /// start line, that is once both listeners are bound.
    pub fn start_server(&self) -> ServerProcess {
        let mut child = self
            .command(&[])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the atalaya-server binary starts");
        let stderr = child.stderr.take().unwrap();
        let (sender, lines) = mpsc::channel();
        // Keeps draining stderr so the server never writes to a closed pipe.
        std::thread::spawn(move || {
            for text in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _ = sender.send(text);
            }
        });
        let started = lines.recv_timeout(DEADLINE);
        ServerProcess {
            child: Some(child),
            start_line: started.ok(),
            lines,
        }
    }
}

/// A CLI process that has been started.
pub struct Running {
    pid: u32,
    output: mpsc::Receiver<std::io::Result<Output>>,
    deadline: Instant,
}

impl Running {
    pub fn finish(self) -> Outcome {
        let wait = self.deadline.saturating_duration_since(Instant::now());
        let (output, timed_out) = match self.output.recv_timeout(wait) {
            Ok(output) => (output, false),
            Err(_) => {
                signal(self.pid, "KILL");
                (self.output.recv().expect("the waiter reports"), true)
            }
        };
        let output = output.expect("the atalaya-server process can be waited on");
        Outcome {
            code: if timed_out {
                None
            } else {
                output.status.code()
            },
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            timed_out,
        }
    }
}

/// The binary started with no arguments.
pub struct ServerProcess {
    child: Option<Child>,
    /// The first stderr line, `None` when it did not come within `DEADLINE`.
    pub start_line: Option<String>,
    /// The stderr lines after the start line, as the server writes them.
    lines: mpsc::Receiver<String>,
}

impl Drop for ServerProcess {
    /// A failed test never leaves a server running.
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl ServerProcess {
    /// Sends `SIGTERM` and returns the exit code, or `None` when the process
    /// did not exit within `DEADLINE` (it is then killed).
    pub fn terminate(self) -> Option<i32> {
        self.stop_with("TERM")
    }

    /// Sends `SIGINT`, as Ctrl-C does; otherwise as `terminate`.
    pub fn interrupt(self) -> Option<i32> {
        self.stop_with("INT")
    }

    /// The first stderr line after the start line that contains every one of
    /// `texts`; `None` when none comes within `DEADLINE`.
    pub fn stderr_line_with(&self, texts: &[&str]) -> Option<String> {
        let deadline = Instant::now() + DEADLINE;
        loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(wait).ok()?;
            if texts.iter().all(|text| line.contains(text)) {
                return Some(line);
            }
        }
    }

    fn stop_with(mut self, name: &str) -> Option<i32> {
        let mut child = self.child.take().expect("the server is running");
        let pid = child.id();
        let (done, status) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(child.wait());
        });
        signal(pid, name);
        match status.recv_timeout(DEADLINE) {
            Ok(status) => status.expect("the server can be waited on").code(),
            Err(_) => {
                signal(pid, "KILL");
                None
            }
        }
    }
}

/// The standard library only sends `SIGKILL`, and no signal crate is a
/// dependency, so signals go through `kill`.
fn signal(pid: u32, name: &str) {
    Command::new("kill")
        .arg(format!("-{name}"))
        .arg(pid.to_string())
        .status()
        .expect("kill runs");
}

/// Two loopback ports held open by the test for as long as the value lives,
/// so that a process that tries to listen on them fails.
pub struct HeldPorts {
    device: std::net::TcpListener,
    panel: std::net::TcpListener,
}

impl HeldPorts {
    pub fn new() -> Self {
        Self {
            device: std::net::TcpListener::bind("127.0.0.1:0").unwrap(),
            panel: std::net::TcpListener::bind("127.0.0.1:0").unwrap(),
        }
    }

    /// `cli` with `ATALAYA_DEVICE_PORT` and `ATALAYA_PANEL_PORT` set to the
    /// held ports.
    pub fn apply(&self, cli: Cli) -> Cli {
        cli.env(
            "ATALAYA_DEVICE_PORT",
            self.device.local_addr().unwrap().port().to_string(),
        )
        .env(
            "ATALAYA_PANEL_PORT",
            self.panel.local_addr().unwrap().port().to_string(),
        )
    }
}

/// A loopback port that was free a moment ago.
pub fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

// ---------------------------------------------------------------------------
// The temporary database
// ---------------------------------------------------------------------------

/// A temporary database file, migrated by `open_database`, with the pool the
/// routers use.
pub struct Db {
    _dir: TempDir,
    pub path: PathBuf,
    pub pool: SqlitePool,
}

impl Db {
    pub async fn migrated() -> Self {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("atalaya.db");
        let pool = open_database(&path).await.unwrap();
        Self {
            _dir: dir,
            path,
            pool,
        }
    }

    pub fn cli(&self) -> Cli {
        Cli::database(&self.path)
    }

    pub fn device_router(&self) -> Router {
        device_router(self.pool.clone(), default_header())
    }

    pub fn panel_router(&self) -> Router {
        panel_router(self.pool.clone())
    }

    /// The panel router whose "now" is `clock`.
    pub fn panel_router_with_clock(&self, clock: Clock) -> Router {
        panel_router_with_clock(self.pool.clone(), clock)
    }

    pub async fn device(&self, id: &str) -> Option<DeviceRow> {
        read_device(&self.path, id).await
    }

    pub async fn fixes(&self, id: &str) -> Vec<FixRow> {
        read_fixes(&self.path, id).await
    }

    pub async fn samples(&self, id: &str) -> Vec<SampleRow> {
        read_samples(&self.path, id).await
    }

    /// The client ids of the fixes of `id`, sorted.
    pub async fn fix_ids(&self, id: &str) -> Vec<String> {
        self.fixes(id)
            .await
            .into_iter()
            .map(|fix| fix.client_id.unwrap_or_default())
            .collect()
    }

    /// The client ids of the samples of `id`, sorted.
    pub async fn sample_ids(&self, id: &str) -> Vec<String> {
        self.samples(id)
            .await
            .into_iter()
            .map(|sample| sample.client_id)
            .collect()
    }

    /// The fix of `device` with client id `id`.
    pub async fn fix(&self, device: &str, id: &str) -> Option<FixRow> {
        self.fixes(device)
            .await
            .into_iter()
            .find(|fix| fix.client_id.as_deref() == Some(id))
    }

    /// The sample of `device` with client id `id`.
    pub async fn sample(&self, device: &str, id: &str) -> Option<SampleRow> {
        self.samples(device)
            .await
            .into_iter()
            .find(|sample| sample.client_id == id)
    }

    pub async fn last_contact(&self, id: &str) -> Option<i64> {
        self.device(id)
            .await
            .expect("the device exists")
            .last_contact
    }

    /// Everything stored for one device, to check that nothing changed.
    pub async fn stored(&self, id: &str) -> Stored {
        Stored {
            fixes: self.fixes(id).await,
            samples: self.samples(id).await,
            last_contact: self.last_contact(id).await,
        }
    }

    /// Runs `sql` on the database file through its own connection, as a
    /// fault injected at the database boundary.
    pub async fn execute(&self, sql: &'static str) {
        let mut connection = connect(&self.path).await;
        sqlx::raw_sql(sql)
            .execute(&mut connection)
            .await
            .expect("the statement runs");
        connection.close().await.unwrap();
    }
}

/// The fixes, samples and last contact of one device.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    pub fixes: Vec<FixRow>,
    pub samples: Vec<SampleRow>,
    pub last_contact: Option<i64>,
}

/// A row of `devices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub fingerprint: Option<String>,
    pub last_contact: Option<i64>,
}

/// A row of `fixes`, without its own id and device.
#[derive(Debug, Clone, PartialEq)]
pub struct FixRow {
    /// The id the device gave the fix; `NULL` only on rows stored before #13.
    pub client_id: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub acc: f64,
    pub ts: i64,
    pub prov: String,
    pub received_at: i64,
}

async fn connect(path: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new().filename(path);
    SqliteConnection::connect_with(&options)
        .await
        .expect("the database file opens")
}

fn device_row(row: &sqlx::sqlite::SqliteRow) -> DeviceRow {
    DeviceRow {
        id: row.get("id"),
        name: row.get("name"),
        fingerprint: row.get("fingerprint"),
        last_contact: row.get("last_contact"),
    }
}

/// Every device, ordered by id.
pub async fn read_devices(path: &Path) -> Vec<DeviceRow> {
    let mut connection = connect(path).await;
    let rows = sqlx::query("SELECT id, name, fingerprint, last_contact FROM devices ORDER BY id")
        .fetch_all(&mut connection)
        .await
        .expect("the devices table can be read");
    connection.close().await.unwrap();
    rows.iter().map(device_row).collect()
}

pub async fn read_device(path: &Path, id: &str) -> Option<DeviceRow> {
    read_devices(path)
        .await
        .into_iter()
        .find(|device| device.id == id)
}

/// A row of `samples`, without its own id and device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleRow {
    pub client_id: String,
    pub ts: i64,
    pub battery_level: i64,
    pub charging: bool,
    pub network_type: String,
    /// `None` when the sample had no signal.
    pub signal: Option<i64>,
    pub received_at: i64,
}

/// The fixes of one device, sorted by client id (byte order).
pub async fn read_fixes(path: &Path, device: &str) -> Vec<FixRow> {
    let mut connection = connect(path).await;
    let rows = sqlx::query(
        "SELECT client_id, lat, lon, acc, ts, prov, received_at FROM fixes \
         WHERE device_id = ? ORDER BY client_id, id",
    )
    .bind(device)
    .fetch_all(&mut connection)
    .await
    .expect("the fixes table can be read");
    connection.close().await.unwrap();
    rows.iter()
        .map(|row| FixRow {
            client_id: row.get("client_id"),
            lat: row.get("lat"),
            lon: row.get("lon"),
            acc: row.get("acc"),
            ts: row.get("ts"),
            prov: row.get("prov"),
            received_at: row.get("received_at"),
        })
        .collect()
}

/// The samples of one device, sorted by client id (byte order).
pub async fn read_samples(path: &Path, device: &str) -> Vec<SampleRow> {
    let mut connection = connect(path).await;
    let rows = sqlx::query(
        "SELECT client_id, ts, battery_level, battery_charging, network_type, network_signal, \
         received_at FROM samples WHERE device_id = ? ORDER BY client_id, id",
    )
    .bind(device)
    .fetch_all(&mut connection)
    .await
    .expect("the samples table can be read");
    connection.close().await.unwrap();
    rows.iter()
        .map(|row| SampleRow {
            client_id: row.get("client_id"),
            ts: row.get("ts"),
            battery_level: row.get("battery_level"),
            charging: row.get::<i64, _>("battery_charging") != 0,
            network_type: row.get("network_type"),
            signal: row.get("network_signal"),
            received_at: row.get("received_at"),
        })
        .collect()
}

/// Number of fixes of every device.
pub async fn count_all_fixes(path: &Path) -> i64 {
    count_rows(path, "SELECT COUNT(*) FROM fixes").await
}

/// Number of samples of every device.
pub async fn count_all_samples(path: &Path) -> i64 {
    count_rows(path, "SELECT COUNT(*) FROM samples").await
}

async fn count_rows(path: &Path, sql: &'static str) -> i64 {
    let mut connection = connect(path).await;
    let count = sqlx::query_scalar(sql)
        .fetch_one(&mut connection)
        .await
        .expect("the table can be read");
    connection.close().await.unwrap();
    count
}

// ---------------------------------------------------------------------------
// Requests to the routers
// ---------------------------------------------------------------------------

/// A request with the given headers and body.
pub fn request(method: Method, path: &str, headers: &[(&str, &str)], body: &str) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

/// `POST /telemetry/{device}` as JSON, with the fingerprint, when given, in
/// the default header.
pub fn fix_request(device: &str, fingerprint: Option<&str>, body: &str) -> Request<Body> {
    let mut headers = vec![("content-type", "application/json")];
    headers.extend(fingerprint.map(|fp| (HEADER, fp)));
    request(
        Method::POST,
        &format!("/telemetry/{device}"),
        &headers,
        body,
    )
}

/// A response as the device sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub headers: axum::http::HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    /// The value of the response header `name`, when it is text.
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The body as JSON; a body that is not JSON comes back as a JSON string
    /// holding its text, so that a comparison shows it.
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|_| Value::String(self.text()))
    }

    /// `200` with a JSON body equal to the literal `expected`.
    pub fn is_ack(&self, expected: &str) -> bool {
        self.status == StatusCode::OK && self.json() == json(expected)
    }

    /// `400` with a message that contains `text`.
    pub fn is_rejection_naming(&self, text: &str) -> bool {
        self.status == StatusCode::BAD_REQUEST && self.text().contains(text)
    }
}

/// Sends a batch to `POST /telemetry/{device}` on a copy of `router`.
pub async fn post(router: &Router, device: &str, fingerprint: Option<&str>, body: &str) -> Reply {
    reply(router, fix_request(device, fingerprint, body)).await
}

/// A `GET` of `path` with the given headers and no body.
pub fn get(path: &str, headers: &[(&str, &str)]) -> Request<Body> {
    request(Method::GET, path, headers, "")
}

/// Sends one request to a copy of `router` and returns the whole response.
pub async fn reply(router: &Router, request: Request<Body>) -> Reply {
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().unwrap_or_default().to_string());
    let headers = response.headers().clone();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    Reply {
        status,
        content_type,
        headers,
        body: body.to_vec(),
    }
}

/// `reply` on an owned router, for requests sent from spawned tasks.
pub async fn reply_owned(router: Router, request: Request<Body>) -> Reply {
    reply(&router, request).await
}

/// Sends one request to a copy of `router`; returns the status and the body.
pub async fn send(router: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, body.to_vec())
}

/// Sends a fix and returns the status.
pub async fn post_fix(
    router: &Router,
    device: &str,
    fingerprint: Option<&str>,
    body: &str,
) -> StatusCode {
    send(router, fix_request(device, fingerprint, body)).await.0
}

// ---------------------------------------------------------------------------
// A running server and real TCP
// ---------------------------------------------------------------------------

/// A `Server` bound on two free loopback ports and running in this process.
pub struct RunningServer {
    pub device: SocketAddr,
    pub panel: SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    running: tokio::task::JoinHandle<std::io::Result<()>>,
}

impl RunningServer {
    pub async fn start(database: &Path) -> Self {
        let database = database.display().to_string();
        let config = Config::from_lookup(|name| match name {
            "ATALAYA_DEVICE_PORT" | "ATALAYA_PANEL_PORT" => Some("0".into()),
            "ATALAYA_DATABASE_PATH" => Some(database.clone()),
            _ => None,
        })
        .unwrap();
        let server = Server::bind(&config).await.unwrap();
        let (device, panel) = (server.device_addr(), server.panel_addr());
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let running = tokio::spawn(server.run(async {
            let _ = stopped.await;
        }));
        Self {
            device,
            panel,
            stop,
            running,
        }
    }

    /// A server on `database` with the extra variables `vars` and the purge
    /// clock `clock`, and the count of its finished purges.
    pub async fn start_with(
        database: &Path,
        vars: &[(&str, &str)],
        clock: Clock,
    ) -> (Self, tokio::sync::watch::Receiver<u64>) {
        let database = database.display().to_string();
        let config = Config::from_lookup(|name| match name {
            "ATALAYA_DEVICE_PORT" | "ATALAYA_PANEL_PORT" => Some("0".into()),
            "ATALAYA_DATABASE_PATH" => Some(database.clone()),
            _ => vars
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string()),
        })
        .unwrap();
        let server = Server::bind(&config).await.unwrap().with_clock(clock);
        let purges = server.purges();
        let (device, panel) = (server.device_addr(), server.panel_addr());
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let running = tokio::spawn(server.run(async {
            let _ = stopped.await;
        }));
        let server = Self {
            device,
            panel,
            stop,
            running,
        };
        (server, purges)
    }

    pub async fn stop(self) {
        self.stop.send(()).unwrap();
        self.running.await.unwrap().unwrap();
    }
}

/// Sends a plain HTTP/1.1 request over TCP and returns the status line and
/// the body (de-chunked when the response is chunked).
pub async fn exchange_over_tcp(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (String, Vec<u8>) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    split_response(&response)
}

/// The blocking form of `exchange_over_tcp`, for the synchronous tests that
/// drive a server process.
pub fn exchange_over_tcp_blocking(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (String, Vec<u8>) {
    use std::io::{Read, Write};

    let mut stream = std::net::TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(DEADLINE)).unwrap();
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    split_response(&response)
}

/// The status line and the body (de-chunked when chunked) of a raw response.
fn split_response(response: &[u8]) -> (String, Vec<u8>) {
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or(response.len());
    let head = String::from_utf8_lossy(&response[..split]).into_owned();
    let rest = response.get(split + 4..).unwrap_or_default();
    let status_line = head.lines().next().unwrap_or_default().to_string();
    let chunked = head.lines().any(|line| {
        let line = line.to_ascii_lowercase();
        line.starts_with("transfer-encoding:") && line.contains("chunked")
    });
    let body = if chunked {
        dechunk(rest)
    } else {
        rest.to_vec()
    };
    (status_line, body)
}

fn dechunk(mut data: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    loop {
        let Some(end) = data.windows(2).position(|window| window == b"\r\n") else {
            return body;
        };
        let size = String::from_utf8_lossy(&data[..end]);
        let size =
            usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        if size == 0 {
            return body;
        }
        let start = end + 2;
        let Some(chunk) = data.get(start..start + size) else {
            return body;
        };
        body.extend_from_slice(chunk);
        data = data.get(start + size + 2..).unwrap_or_default();
    }
}

/// Sends a plain HTTP/1.1 request over TCP and returns the status line.
pub async fn status_line_over_tcp(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> String {
    exchange_over_tcp(addr, method, path, headers, body).await.0
}

/// `POST /telemetry/{device}` over TCP with `body` and the fingerprint in the
/// default header; returns the status line and the body.
pub async fn post_batch_over_tcp(
    addr: SocketAddr,
    device: &str,
    fingerprint: &str,
    body: &str,
) -> (String, Vec<u8>) {
    exchange_over_tcp(
        addr,
        "POST",
        &format!("/telemetry/{device}"),
        &[(HEADER, fingerprint), ("content-type", "application/json")],
        body,
    )
    .await
}

// ---------------------------------------------------------------------------
// The command queue (#16)
// ---------------------------------------------------------------------------

/// `FP_UNKNOWN` of the command test cases: enrolled to no device.
pub const FP_UNKNOWN: &str = FP_F;

/// The body of a query that delivered nothing.
pub const NO_COMMANDS: &str = r#"{"commands":[]}"#;

/// `POST /locations/{device}/refresh` with the given headers and body.
pub fn refresh_request(device: &str, headers: &[(&str, &str)], body: &str) -> Request<Body> {
    request(
        Method::POST,
        &format!("/locations/{device}/refresh"),
        headers,
        body,
    )
}

/// `GET /commands/{device}` with the fingerprint, when given, in the default
/// header.
pub fn commands_request(device: &str, fingerprint: Option<&str>) -> Request<Body> {
    let headers: Vec<(&str, &str)> = fingerprint.map(|fp| (HEADER, fp)).into_iter().collect();
    get(&format!("/commands/{device}"), &headers)
}

/// `POST /commands/{device}/ack` as JSON, with the fingerprint, when given,
/// in the default header.
pub fn ack_request(device: &str, fingerprint: Option<&str>, body: &str) -> Request<Body> {
    let mut headers = vec![("content-type", "application/json")];
    headers.extend(fingerprint.map(|fp| (HEADER, fp)));
    request(
        Method::POST,
        &format!("/commands/{device}/ack"),
        &headers,
        body,
    )
}

/// `{"id": <id>, "status": "<status>"}`.
pub fn ack_body(id: i64, status: &str) -> String {
    serde_json::json!({ "id": id, "status": status }).to_string()
}

/// Refreshes `device` on the panel router, with no header and no body.
pub async fn refresh(panel: &Router, device: &str) -> Reply {
    reply(panel, refresh_request(device, &[], "")).await
}

/// Queries the commands of `device` on the device router with `fingerprint`.
pub async fn query(device_api: &Router, device: &str, fingerprint: &str) -> Reply {
    reply(device_api, commands_request(device, Some(fingerprint))).await
}

/// Acks command `id` of `device` with `status` on the device router.
pub async fn ack(
    device_api: &Router,
    device: &str,
    fingerprint: &str,
    id: i64,
    status: &str,
) -> Reply {
    reply(
        device_api,
        ack_request(device, Some(fingerprint), &ack_body(id, status)),
    )
    .await
}

/// The `id` of a command body, `0` when it has none.
pub fn command_id(reply: &Reply) -> i64 {
    reply.json()["id"].as_i64().unwrap_or_default()
}

/// The ids of the `commands` array of a query body, in body order; empty
/// when the body has no such array.
pub fn ids(reply: &Reply) -> Vec<i64> {
    reply.json()["commands"]
        .as_array()
        .map(|commands| {
            commands
                .iter()
                .map(|command| command["id"].as_i64().unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

/// A JSON object whose key set is exactly `{id, type, status, created_at}`.
pub fn is_command_object(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys == ["created_at", "id", "status", "type"]
}

/// `command` with `status` replaced.
pub fn with_status(command: &Value, status: &str) -> Value {
    set(command.clone(), "status", Value::from(status))
}

/// Inserts one `REQUEST_LOCATION` command directly in the database file, for
/// states the public routes never produce (several pending commands).
pub async fn seed_command(path: &Path, id: i64, device: &str, status: &str, created_at: i64) {
    let mut connection = connect(path).await;
    sqlx::query(
        "INSERT INTO commands (id, device_id, type, status, created_at) \
         VALUES (?, ?, 'REQUEST_LOCATION', ?, ?)",
    )
    .bind(id)
    .bind(device)
    .bind(status)
    .bind(created_at)
    .execute(&mut connection)
    .await
    .expect("the command row is inserted");
    connection.close().await.unwrap();
}

/// `POST /telemetry/{device}` over TCP with `VALID` and the fingerprint in
/// the default header; returns the status line.
pub async fn post_fix_over_tcp(addr: SocketAddr, device: &str, fingerprint: &str) -> String {
    post_batch_over_tcp(addr, device, fingerprint, VALID)
        .await
        .0
}

// ---------------------------------------------------------------------------
// The command connection (#17)
// ---------------------------------------------------------------------------

/// The device of the command connection cases, enrolled with `FP_A`.
pub const EJEMPLO: &str = "device-ejemplo";
/// The other device, enrolled with `FP_B`.
pub const OTRO: &str = "device-otro";

/// How long "receives nothing" and "arrives at once" wait.
pub const SECOND: Duration = Duration::from_secs(1);

/// The trigger that makes every write marking a command `sent` fail: a fault
/// injected in the test database only.
const SEND_FAULT: &str = "CREATE TRIGGER fail_send BEFORE UPDATE OF status ON commands \
     WHEN NEW.status = 'sent' BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";

/// A migrated database, both routers of one registry, and the device router
/// served on a loopback port for the WebSocket.
pub struct Setup {
    pub db: Db,
    pub routers: Routers,
    pub device_addr: SocketAddr,
}

impl Setup {
    pub async fn new(keep_alive: KeepAlive) -> Self {
        let db = Db::migrated().await;
        let routers = routers(db.pool.clone(), default_header(), keep_alive);
        let device_addr = ws::serve(routers.device.clone()).await;
        Self {
            db,
            routers,
            device_addr,
        }
    }

    /// `Setup::new` with the default keep-alive, `device-ejemplo` enrolled
    /// with `FP_A` and `device-otro` with `FP_B`.
    pub async fn with_devices() -> Self {
        let setup = Self::new(KeepAlive::default()).await;
        setup.db.cli().enrol(EJEMPLO, NAME, FP_A);
        setup.db.cli().enrol(OTRO, NAME, FP_B);
        setup
    }

    /// Opens the command connection of `device` with `fingerprint`; fails
    /// when the server does not answer `101`.
    pub async fn connect(&self, device: &str, fingerprint: &str) -> ws::WsClient {
        match ws::WsClient::connect(self.device_addr, device, Some(fingerprint)).await {
            Ok(client) => client,
            Err(refused) => panic!(
                "GET /ws/{device} must open, got {} {:?}",
                refused.status_line,
                String::from_utf8_lossy(&refused.body)
            ),
        }
    }

    /// `POST /locations/{device}/refresh` on the panel router.
    pub async fn refresh(&self, device: &str) -> Reply {
        refresh(&self.routers.panel, device).await
    }

    /// `GET /commands/{device}` on the device router.
    pub async fn query(&self, device: &str, fingerprint: &str) -> Reply {
        query(&self.routers.device, device, fingerprint).await
    }

    /// An HTTP ack on the device router.
    pub async fn ack(&self, device: &str, fingerprint: &str, id: i64, status: &str) -> Reply {
        ack(&self.routers.device, device, fingerprint, id, status).await
    }

    /// "Still open": a refresh of `device` answers `"status":"sent"` and its
    /// command arrives on `client` within one second.
    pub async fn still_open(&self, client: &mut ws::WsClient, device: &str) -> bool {
        let reply = self.refresh(device).await;
        let sent = reply.json()["status"] == "sent";
        let arrived = client.recv_command(SECOND).await;
        sent && arrived.is_some_and(|command| command["id"] == reply.json()["id"])
    }

    /// Refreshes `device` and returns the command that arrives on `client`;
    /// fails when the refresh does not answer `sent` or nothing arrives.
    pub async fn deliver(&self, client: &mut ws::WsClient, device: &str) -> i64 {
        let reply = self.refresh(device).await;
        assert_eq!(
            reply.json()["status"],
            "sent",
            "the refresh must deliver over the connection: {}",
            reply.text()
        );
        let arrived = client
            .recv_command(SECOND)
            .await
            .expect("the command arrives on the connection");
        assert_eq!(
            arrived["id"],
            reply.json()["id"],
            "the same command arrives"
        );
        command_id(&reply)
    }

    pub async fn install_send_fault(&self) {
        self.db.execute(SEND_FAULT).await;
    }

    pub async fn remove_send_fault(&self) {
        self.db.execute("DROP TRIGGER fail_send;").await;
    }
}

// ---------------------------------------------------------------------------
// Retention (#18)
// ---------------------------------------------------------------------------

/// `T` of the retention cases: 2026-01-10T12:00:00Z in Unix ms.
pub const T: i64 = 1_768_046_400_000;
/// One hour in ms.
pub const H: i64 = 3_600_000;
/// One minute in ms.
pub const M: i64 = 60_000;

/// The trigger that makes every delete of fixes fail: a fault injected in
/// the test database only. It is inert for migrations and inserts.
pub const DELETE_FAULT: &str = "CREATE TRIGGER fail_purge BEFORE DELETE ON fixes \
     BEGIN SELECT RAISE(ABORT, 'purge fault'); END;";

/// Removes `DELETE_FAULT`.
pub const REMOVE_DELETE_FAULT: &str = "DROP TRIGGER fail_purge;";

/// `F1` with another `id` and `ts`.
pub fn fix_at(id: &str, ts: i64) -> Value {
    set(fix(id), "ts", Value::from(ts))
}

/// `S1` with another `id`, `ts` and battery level.
pub fn sample_at(id: &str, ts: i64, level: i64) -> Value {
    set(
        set(sample(id), "ts", Value::from(ts)),
        "battery.level",
        Value::from(level),
    )
}

/// The path of the range query of `device` over `[from, to)`.
pub fn range_path(device: &str, from: i64, to: i64) -> String {
    format!("/locations/{device}?from={from}&to={to}")
}

/// The `ts` of every fix of a range body, in body order; empty when the
/// body has no `fixes` array.
pub fn fix_ts(body: &Value) -> Vec<i64> {
    body["fixes"]
        .as_array()
        .map(|fixes| {
            fixes
                .iter()
                .map(|fix| fix["ts"].as_i64().unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

/// The range query on a panel router; `None` unless it answers 200.
pub async fn range_ts(panel: &Router, device: &str, from: i64, to: i64) -> Option<Vec<i64>> {
    let reply = reply(panel, get(&range_path(device, from, to), &[])).await;
    (reply.status == StatusCode::OK).then(|| fix_ts(&reply.json()))
}

/// A `GET` over TCP; the status line and the body as JSON (a JSON string
/// holding the text when it is not JSON).
pub async fn get_over_tcp(
    addr: SocketAddr,
    path: &str,
    headers: &[(&str, &str)],
) -> (String, Value) {
    let (status, body) = exchange_over_tcp(addr, "GET", path, headers, "").await;
    let value = serde_json::from_slice(&body)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
    (status, value)
}

/// Returns once `purges` reports at least `count` finished purges; fails
/// the test when that does not happen within `DEADLINE`.
pub async fn until_purges(purges: &mut tokio::sync::watch::Receiver<u64>, count: u64) {
    let finished = tokio::time::timeout(DEADLINE, purges.wait_for(|n| *n >= count)).await;
    assert!(
        matches!(finished, Ok(Ok(_))),
        "purge {count} must finish within {DEADLINE:?}"
    );
}

// ---------------------------------------------------------------------------
// Device deletion (#117)
// ---------------------------------------------------------------------------

/// One day in ms (`D` of the deletion cases).
pub const D: i64 = 86_400_000;
/// The inactivity limit: exactly 7 days in ms.
pub const WEEK: i64 = 604_800_000;

/// `POST /devices/{device}/delete` with the given headers and body; `device`
/// is written into the path as is (already percent-encoded when needed).
pub fn delete_request(device: &str, headers: &[(&str, &str)], body: &str) -> Request<Body> {
    request(
        Method::POST,
        &format!("/devices/{device}/delete"),
        headers,
        body,
    )
}

/// Deletes `device` on a panel router, with no header and no body.
pub async fn delete(panel: &Router, device: &str) -> Reply {
    reply(panel, delete_request(device, &[], "")).await
}

/// The `deletable` field of `id` in a `GET /devices` body; `None` when the
/// device is not listed or the field is not a boolean.
pub fn deletable_in(list: &Value, id: &str) -> Option<bool> {
    list["devices"]
        .as_array()?
        .iter()
        .find(|device| device["id"] == id)?
        .get("deletable")?
        .as_bool()
}

/// The ids of a `GET /devices` body, in body order.
pub fn listed_ids(list: &Value) -> Vec<String> {
    list["devices"]
        .as_array()
        .map(|devices| {
            devices
                .iter()
                .filter_map(|device| device["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

impl Db {
    /// Inserts a device row with the given enrolment moment and last
    /// contact, as the deletion cases need ages the wall clock never gives.
    pub async fn insert_device(
        &self,
        id: &str,
        name: &str,
        fingerprint: Option<&str>,
        created_at: Option<i64>,
        last_contact: Option<i64>,
    ) {
        let mut connection = connect(&self.path).await;
        sqlx::query(
            "INSERT INTO devices (id, name, fingerprint, last_contact, created_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(name)
        .bind(fingerprint)
        .bind(last_contact)
        .bind(created_at)
        .execute(&mut connection)
        .await
        .expect("the device row is inserted");
        connection.close().await.unwrap();
    }

    /// Sets the last contact of `id` (the batches set it to the wall clock).
    pub async fn set_last_contact(&self, id: &str, last_contact: Option<i64>) {
        let mut connection = connect(&self.path).await;
        sqlx::query("UPDATE devices SET last_contact = ? WHERE id = ?")
            .bind(last_contact)
            .bind(id)
            .execute(&mut connection)
            .await
            .expect("the last contact is set");
        connection.close().await.unwrap();
    }

    /// Every row that belongs to `id`, per table of the schema: the `devices`
    /// row by `id` and the rows of every table with a `device_id` column.
    /// Tables are read from `sqlite_master`, not from a fixed list.
    pub async fn rows_of(&self, id: &str) -> BTreeMap<String, Vec<String>> {
        dump(&self.path, Some(id)).await
    }

    /// Every row of every table of the schema.
    pub async fn all_rows(&self) -> BTreeMap<String, Vec<String>> {
        dump(&self.path, None).await
    }

    /// The tables of `rows_of(id)` that still hold a row of `id`.
    pub async fn tables_with_rows_of(&self, id: &str) -> Vec<String> {
        self.rows_of(id)
            .await
            .into_iter()
            .filter(|(_, rows)| !rows.is_empty())
            .map(|(table, _)| table)
            .collect()
    }
}

/// `Db::rows_of` for a database file that a server process owns.
pub async fn rows_of_file(path: &Path, id: &str) -> BTreeMap<String, Vec<String>> {
    dump(path, Some(id)).await
}

/// Each row as the `quote()` of its columns joined by `|`, in rowid order.
async fn dump(path: &Path, device: Option<&str>) -> BTreeMap<String, Vec<String>> {
    let mut connection = connect(path).await;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' \
         AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '_sqlx%' ORDER BY name",
    )
    .fetch_all(&mut connection)
    .await
    .expect("the schema can be read");
    let mut dumped = BTreeMap::new();
    for table in tables {
        let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info(?)")
            .bind(&table)
            .fetch_all(&mut connection)
            .await
            .expect("the columns can be read");
        let key = if columns.iter().any(|column| column == "device_id") {
            Some("device_id")
        } else if table == "devices" {
            Some("id")
        } else {
            None
        };
        let row = columns
            .iter()
            .map(|column| format!("quote(\"{column}\")"))
            .collect::<Vec<_>>()
            .join(" || '|' || ");
        // The names come from the schema of the test database itself.
        let rows: Vec<String> = match (device, key) {
            (None, _) => sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT {row} FROM \"{table}\" ORDER BY rowid"
            )))
            .fetch_all(&mut connection)
            .await
            .expect("the table can be read"),
            (Some(id), Some(key)) => sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT {row} FROM \"{table}\" WHERE \"{key}\" = ? ORDER BY rowid"
            )))
            .bind(id)
            .fetch_all(&mut connection)
            .await
            .expect("the table can be read"),
            (Some(_), None) => continue,
        };
        dumped.insert(table, rows);
    }
    connection.close().await.unwrap();
    dumped
}

// ---------------------------------------------------------------------------
// Contact photo and call policy (#131)
// ---------------------------------------------------------------------------

/// `POST /contacts/{device}/sync` as JSON, with the fingerprint, when given,
/// in the default header.
pub fn sync_request(device: &str, fingerprint: Option<&str>, body: &str) -> Request<Body> {
    let mut headers = vec![("content-type", "application/json")];
    headers.extend(fingerprint.map(|fp| (HEADER, fp)));
    request(
        Method::POST,
        &format!("/contacts/{device}/sync"),
        &headers,
        body,
    )
}

/// Sends a contact photo on `router`.
pub async fn sync(router: &Router, device: &str, fingerprint: Option<&str>, body: &str) -> Reply {
    reply(router, sync_request(device, fingerprint, body)).await
}

/// `{"contacts":[{"name":…,"number":…},…]}` in the given order.
pub fn contacts_body(contacts: &[(&str, &str)]) -> String {
    let list: Vec<Value> = contacts
        .iter()
        .map(|(name, number)| serde_json::json!({ "name": name, "number": number }))
        .collect();
    serde_json::json!({ "contacts": list }).to_string()
}

/// `GET /policies/{device}/call` with the fingerprint, when given.
pub fn policy_get_request(device: &str, fingerprint: Option<&str>) -> Request<Body> {
    let headers: Vec<(&str, &str)> = fingerprint.map(|fp| (HEADER, fp)).into_iter().collect();
    get(&format!("/policies/{device}/call"), &headers)
}

/// `PUT /policies/{device}/call` as JSON with extra `headers`.
pub fn policy_put_request(device: &str, headers: &[(&str, &str)], body: &str) -> Request<Body> {
    let mut all = vec![("content-type", "application/json")];
    all.extend_from_slice(headers);
    request(Method::PUT, &format!("/policies/{device}/call"), &all, body)
}

/// Reads the call policy of `device` on a device router.
pub async fn get_policy(device_api: &Router, device: &str, fingerprint: &str) -> Reply {
    reply(device_api, policy_get_request(device, Some(fingerprint))).await
}

/// Changes the call policy of `device` on a panel router, with no header.
pub async fn put_policy(panel: &Router, device: &str, body: &str) -> Reply {
    reply(panel, policy_put_request(device, &[], body)).await
}

/// A policy body.
pub fn policy(mode: &str, numbers: &[&str], region: &str) -> String {
    serde_json::json!({ "mode": mode, "allowed_numbers": numbers, "default_region": region })
        .to_string()
}

/// A row of `commands`: id, type and status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRow {
    pub id: i64,
    pub kind: String,
    pub status: String,
}

impl Db {
    /// The contact photo of `device` as `(name, number)`, in stored order.
    pub async fn contacts(&self, device: &str) -> Vec<(String, String)> {
        let mut connection = connect(&self.path).await;
        let rows =
            sqlx::query("SELECT name, number FROM contacts WHERE device_id = ? ORDER BY position")
                .bind(device)
                .fetch_all(&mut connection)
                .await
                .expect("the contacts table can be read");
        connection.close().await.unwrap();
        rows.iter()
            .map(|row| (row.get("name"), row.get("number")))
            .collect()
    }

    /// The commands of `device`, by id, read without delivering them.
    pub async fn commands(&self, device: &str) -> Vec<CommandRow> {
        let mut connection = connect(&self.path).await;
        let rows =
            sqlx::query("SELECT id, type, status FROM commands WHERE device_id = ? ORDER BY id")
                .bind(device)
                .fetch_all(&mut connection)
                .await
                .expect("the commands table can be read");
        connection.close().await.unwrap();
        rows.iter()
            .map(|row| CommandRow {
                id: row.get("id"),
                kind: row.get("type"),
                status: row.get("status"),
            })
            .collect()
    }

    /// The commands of `device` with `kind` and `status`.
    pub async fn commands_with(&self, device: &str, kind: &str, status: &str) -> Vec<CommandRow> {
        self.commands(device)
            .await
            .into_iter()
            .filter(|command| command.kind == kind && command.status == status)
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Call policy in the panel (#135)
// ---------------------------------------------------------------------------

/// `GET /policies/{device}/call-state` with the given headers.
pub fn call_state_request(device: &str, headers: &[(&str, &str)]) -> Request<Body> {
    get(&format!("/policies/{device}/call-state"), headers)
}

/// `GET /contacts/{device}` with the given headers.
pub fn photo_request(device: &str, headers: &[(&str, &str)]) -> Request<Body> {
    get(&format!("/contacts/{device}"), headers)
}

/// The application state of `device` on a panel router, with no header.
pub async fn call_state(panel: &Router, device: &str) -> Reply {
    reply(panel, call_state_request(device, &[])).await
}

/// The contact photo of `device` on a panel router, with no header.
pub async fn photo(panel: &Router, device: &str) -> Reply {
    reply(panel, photo_request(device, &[])).await
}

/// The call policy of `device` on a panel router, with no header.
pub async fn panel_policy(panel: &Router, device: &str) -> Reply {
    reply(panel, policy_get_request(device, None)).await
}

/// The `last_contact` of `id` as the panel lists it in `GET /devices`;
/// `None` when the device is not listed or the value is not a number.
pub async fn listed_last_contact(panel: &Router, id: &str) -> Option<i64> {
    let list = reply(panel, get("/devices", &[])).await.json();
    list["devices"]
        .as_array()?
        .iter()
        .find(|device| device["id"] == id)?
        .get("last_contact")?
        .as_i64()
}

/// Inserts one command of `kind` directly in the database file, with no ack
/// time, as rows stored before #135 or states the routes never produce.
pub async fn seed_typed_command(
    path: &Path,
    id: i64,
    device: &str,
    kind: &str,
    status: &str,
    created_at: i64,
) {
    let mut connection = connect(path).await;
    sqlx::query(
        "INSERT INTO commands (id, device_id, type, status, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(device)
    .bind(kind)
    .bind(status)
    .bind(created_at)
    .execute(&mut connection)
    .await
    .expect("the command row is inserted");
    connection.close().await.unwrap();
}

/// Sets `devices.contacts_synced_at` of `device` (a time the wall clock
/// never gives).
pub async fn seed_synced_at(path: &Path, device: &str, at: i64) {
    let mut connection = connect(path).await;
    sqlx::query("UPDATE devices SET contacts_synced_at = ? WHERE id = ?")
        .bind(at)
        .bind(device)
        .execute(&mut connection)
        .await
        .expect("the sync time is set");
    connection.close().await.unwrap();
}

/// Sets `commands.acked_at` of command `id`.
pub async fn seed_acked_at(path: &Path, id: i64, at: i64) {
    let mut connection = connect(path).await;
    sqlx::query("UPDATE commands SET acked_at = ? WHERE id = ?")
        .bind(at)
        .bind(id)
        .execute(&mut connection)
        .await
        .expect("the ack time is set");
    connection.close().await.unwrap();
}

/// Sets `devices.last_contact` of `device` on a database file a server
/// process owns.
pub async fn seed_last_contact(path: &Path, device: &str, at: i64) {
    let mut connection = connect(path).await;
    sqlx::query("UPDATE devices SET last_contact = ? WHERE id = ?")
        .bind(at)
        .bind(device)
        .execute(&mut connection)
        .await
        .expect("the last contact is set");
    connection.close().await.unwrap();
}

/// The status and `status` field of a refresh, e.g. `(201, "sent")`.
pub fn outcome(reply: &Reply) -> (StatusCode, String) {
    (
        reply.status,
        reply.json()["status"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

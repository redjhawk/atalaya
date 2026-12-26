//! Helpers of the burst intake cases (#155): request builders for
//! `POST /bursts/{device}` and `PUT /bursts/{device}/{burst}/{file}`, a
//! fixture with two enrolled devices, and readers of the burst tables.
//!
//! Every value is fake: the fix is a round number and the files are a few
//! filler bytes, never a real photo or audio.

use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use sqlx::{Connection, Row};

use super::{
    Db, FP_A, FP_B, HEADER, NAME, Reply, VALID, connect, fix_request, reply, seed_last_contact,
};

/// The burst id of the cases.
pub const BURST: &str = "burst-demo-0001";
/// The `ts` of the burst and of its fix.
pub const TS: i64 = 1_700_000_000_000;
/// The registration body of `BURST`.
pub const REGISTER: &str = r#"{"id":"burst-demo-0001","ts":1700000000000,"fix":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"gps"}}"#;
/// The success body of `BURST` with no file.
pub const NO_FILES: &str = r#"{"id":"burst-demo-0001","files":[]}"#;
/// The file limit, 10 MiB, in bytes.
pub const TEN_MIB: usize = 10_485_760;
/// The registration body limit, 64 KiB, in bytes.
pub const KIB_64: usize = 65_536;

/// The three file names in their fixed order.
pub const FILES: [&str; 3] = ["front_photo", "back_photo", "audio"];

/// The content type the server accepts for `file`.
pub fn type_of(file: &str) -> &'static str {
    if file == "audio" {
        "audio/mp4"
    } else {
        "image/jpeg"
    }
}

/// The fix of `REGISTER`.
pub fn burst_fix() -> Value {
    json!({"lat":40.0,"lon":-3.0,"acc":12.5,"ts":TS,"prov":"gps"})
}

/// A registration body with the given id, `ts` and fix latitude.
pub fn burst_body(id: &str, ts: i64, lat: f64) -> String {
    let mut fix = burst_fix();
    fix["lat"] = json!(lat);
    json!({ "id": id, "ts": ts, "fix": fix }).to_string()
}

/// A registration body of `BURST` with `fix` replaced.
pub fn body_with_fix(fix: Value) -> String {
    json!({ "id": BURST, "ts": TS, "fix": fix }).to_string()
}

/// `REGISTER` with an unknown string field, padded to exactly `len` bytes.
pub fn padded_register(len: usize) -> String {
    let empty = json!({"id":BURST,"ts":TS,"fix":burst_fix(),"pad":""}).to_string();
    assert!(empty.len() <= len, "the body is already longer than {len}");
    let body = json!({"id":BURST,"ts":TS,"fix":burst_fix(),"pad":"x".repeat(len - empty.len())})
        .to_string();
    assert_eq!(body.len(), len);
    body
}

/// `POST /bursts/{device}` as JSON with the fingerprint, when given.
pub fn register_request(device: &str, fingerprint: Option<&str>, body: &str) -> Request<Body> {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri(format!("/bursts/{device}"))
        .header("content-type", "application/json");
    if let Some(fp) = fingerprint {
        builder = builder.header(HEADER, fp);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

/// `PUT /bursts/{device}/{burst}/{file}` with the fingerprint and content
/// type, when given, and `bytes` as the body.
pub fn upload_request(
    device: &str,
    burst: &str,
    file: &str,
    fingerprint: Option<&str>,
    content_type: Option<&str>,
    bytes: &[u8],
) -> Request<Body> {
    let mut builder = Request::builder()
        .method(Method::PUT)
        .uri(format!("/bursts/{device}/{burst}/{file}"));
    if let Some(fp) = fingerprint {
        builder = builder.header(HEADER, fp);
    }
    if let Some(kind) = content_type {
        builder = builder.header("content-type", kind);
    }
    builder.body(Body::from(bytes.to_vec())).unwrap()
}

pub async fn register(
    router: &Router,
    device: &str,
    fingerprint: Option<&str>,
    body: &str,
) -> Reply {
    reply(router, register_request(device, fingerprint, body)).await
}

pub async fn upload(
    router: &Router,
    device: &str,
    burst: &str,
    file: &str,
    fingerprint: Option<&str>,
    content_type: Option<&str>,
    bytes: &[u8],
) -> Reply {
    reply(
        router,
        upload_request(device, burst, file, fingerprint, content_type, bytes),
    )
    .await
}

/// The `POST /telemetry/{device}` answer for the same identity, `VALID` body.
pub async fn telemetry_answer(router: &Router, device: &str, fingerprint: Option<&str>) -> Answer {
    Answer::of(&reply(router, fix_request(device, fingerprint, VALID)).await)
}

/// Status, content type and body: what "identical" compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub body: String,
}

impl Answer {
    pub fn of(reply: &Reply) -> Self {
        Self {
            status: reply.status,
            content_type: reply.content_type.clone(),
            body: reply.text(),
        }
    }
}

/// The `files` of a success body; `None` unless it answers `200` with a
/// `files` array.
pub fn files_of(reply: &Reply) -> Option<Vec<String>> {
    if reply.status != StatusCode::OK {
        return None;
    }
    reply.json()["files"].as_array().map(|files| {
        files
            .iter()
            .map(|file| file.as_str().unwrap_or_default().to_string())
            .collect()
    })
}

/// `200` with exactly `{"id": id, "files": files}`.
pub fn is_status(reply: &Reply, id: &str, files: &[&str]) -> bool {
    reply.status == StatusCode::OK && reply.json() == json!({ "id": id, "files": files })
}

/// `400` with a message in which `field` appears as a word of its own
/// (`id`, `ts`, `fix`, `fix.lat`...), so `invalid` never counts as `id`.
pub fn names(reply: &Reply, field: &str) -> bool {
    reply.status == StatusCode::BAD_REQUEST
        && reply.text().split_whitespace().any(|word| {
            word.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_'))
                == field
        })
}

/// A row of `bursts`, without its device.
#[derive(Debug, Clone, PartialEq)]
pub struct BurstRow {
    pub id: String,
    pub ts: i64,
    pub lat: f64,
    pub lon: f64,
    pub acc: f64,
    pub fix_ts: i64,
    pub prov: String,
    pub received_at: i64,
}

/// The bursts of `device`, sorted by id (byte order).
pub async fn read_bursts(path: &Path, device: &str) -> Vec<BurstRow> {
    let mut connection = connect(path).await;
    let rows = sqlx::query(
        "SELECT id, ts, lat, lon, acc, fix_ts, prov, received_at FROM bursts \
         WHERE device_id = ? ORDER BY id",
    )
    .bind(device)
    .fetch_all(&mut connection)
    .await
    .expect("the bursts table can be read");
    connection.close().await.unwrap();
    rows.iter()
        .map(|row| BurstRow {
            id: row.get("id"),
            ts: row.get("ts"),
            lat: row.get("lat"),
            lon: row.get("lon"),
            acc: row.get("acc"),
            fix_ts: row.get("fix_ts"),
            prov: row.get("prov"),
            received_at: row.get("received_at"),
        })
        .collect()
}

/// The stored files of one burst as `(name, bytes)`, sorted by name.
pub async fn read_files(path: &Path, device: &str, burst: &str) -> Vec<(String, Vec<u8>)> {
    let mut connection = connect(path).await;
    let rows = sqlx::query(
        "SELECT name, content FROM burst_files WHERE device_id = ? AND burst_id = ? ORDER BY name",
    )
    .bind(device)
    .bind(burst)
    .fetch_all(&mut connection)
    .await
    .expect("the burst_files table can be read");
    connection.close().await.unwrap();
    rows.iter()
        .map(|row| (row.get("name"), row.get("content")))
        .collect()
}

/// The bytes of one stored file.
pub async fn read_file(path: &Path, device: &str, burst: &str, name: &str) -> Option<Vec<u8>> {
    read_files(path, device, burst)
        .await
        .into_iter()
        .find(|(stored, _)| stored == name)
        .map(|(_, bytes)| bytes)
}

/// Every row of `bursts` and `burst_files`, each as the `quote()` of its
/// columns, in a stable order.
pub async fn burst_snapshot(path: &Path) -> (Vec<String>, Vec<String>) {
    let mut connection = connect(path).await;
    let bursts: Vec<String> = sqlx::query_scalar(
        "SELECT quote(device_id) || '|' || quote(id) || '|' || quote(ts) || '|' || quote(lat) \
         || '|' || quote(lon) || '|' || quote(acc) || '|' || quote(fix_ts) || '|' || quote(prov) \
         || '|' || quote(received_at) FROM bursts ORDER BY device_id, id",
    )
    .fetch_all(&mut connection)
    .await
    .expect("the bursts table can be read");
    let files: Vec<String> = sqlx::query_scalar(
        "SELECT quote(device_id) || '|' || quote(burst_id) || '|' || quote(name) || '|' \
         || quote(content) FROM burst_files ORDER BY device_id, burst_id, name",
    )
    .fetch_all(&mut connection)
    .await
    .expect("the burst_files table can be read");
    connection.close().await.unwrap();
    (bursts, files)
}

/// Number of bursts of every device.
pub async fn count_bursts(path: &Path) -> usize {
    burst_snapshot(path).await.0.len()
}

/// Number of stored files of every burst.
pub async fn count_files(path: &Path) -> usize {
    burst_snapshot(path).await.1.len()
}

/// Makes every insert into `bursts` fail.
pub const BURST_FAULT: &str = "CREATE TRIGGER fail_burst BEFORE INSERT ON bursts \
     BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";
pub const REMOVE_BURST_FAULT: &str = "DROP TRIGGER fail_burst;";

/// Makes every insert into `burst_files` fail.
pub const FILE_FAULT: &str = "CREATE TRIGGER fail_burst_file BEFORE INSERT ON burst_files \
     BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";
pub const REMOVE_FILE_FAULT: &str = "DROP TRIGGER fail_burst_file;";

/// Makes every change of a device's last contact fail.
pub const CONTACT_FAULT: &str = "CREATE TRIGGER fail_last_contact BEFORE UPDATE OF last_contact \
     ON devices BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";
pub const REMOVE_CONTACT_FAULT: &str = "DROP TRIGGER fail_last_contact;";

/// A migrated database with `phone-1` (`FP_A`) and `phone-2` (`FP_B`)
/// enrolled, and both routers over it.
pub struct BurstFx {
    pub db: Db,
    pub device: Router,
    pub panel: Router,
}

impl BurstFx {
    pub async fn new() -> Self {
        let db = Db::migrated().await;
        db.cli().enrol("phone-1", NAME, FP_A);
        db.cli().enrol("phone-2", NAME, FP_B);
        let device = db.device_router();
        let panel = db.panel_router();
        Self { db, device, panel }
    }

    /// Registers `body` for `phone-1` with `FP_A`.
    pub async fn register_1(&self, body: &str) -> Reply {
        register(&self.device, "phone-1", Some(FP_A), body).await
    }

    /// Registers `body` for `phone-2` with `FP_B`.
    pub async fn register_2(&self, body: &str) -> Reply {
        register(&self.device, "phone-2", Some(FP_B), body).await
    }

    /// Registers `REGISTER` for `phone-1` and fails unless it is accepted.
    pub async fn with_burst(&self) {
        let reply = self.register_1(REGISTER).await;
        assert_eq!(
            reply.status,
            StatusCode::OK,
            "the burst is registered: {reply:?}"
        );
    }

    /// Uploads `file` of `burst` for `phone-1`, with `FP_A` and its type.
    pub async fn upload_1(&self, burst: &str, file: &str, bytes: &[u8]) -> Reply {
        upload(
            &self.device,
            "phone-1",
            burst,
            file,
            Some(FP_A),
            Some(type_of(file)),
            bytes,
        )
        .await
    }

    /// Uploads `file` of `burst` for `phone-2`, with `FP_B` and its type.
    pub async fn upload_2(&self, burst: &str, file: &str, bytes: &[u8]) -> Reply {
        upload(
            &self.device,
            "phone-2",
            burst,
            file,
            Some(FP_B),
            Some(type_of(file)),
            bytes,
        )
        .await
    }

    /// Uploads `file` of `burst` for `phone-1` with a chosen content type.
    pub async fn upload_typed(
        &self,
        burst: &str,
        file: &str,
        content_type: Option<&str>,
        bytes: &[u8],
    ) -> Reply {
        upload(
            &self.device,
            "phone-1",
            burst,
            file,
            Some(FP_A),
            content_type,
            bytes,
        )
        .await
    }

    pub async fn bursts(&self, device: &str) -> Vec<BurstRow> {
        read_bursts(&self.db.path, device).await
    }

    pub async fn files(&self, device: &str, burst: &str) -> Vec<(String, Vec<u8>)> {
        read_files(&self.db.path, device, burst).await
    }

    pub async fn file(&self, device: &str, burst: &str, name: &str) -> Option<Vec<u8>> {
        read_file(&self.db.path, device, burst, name).await
    }

    pub async fn snapshot(&self) -> (Vec<String>, Vec<String>) {
        burst_snapshot(&self.db.path).await
    }

    pub async fn last_contact(&self, device: &str) -> Option<i64> {
        self.db.last_contact(device).await
    }

    pub async fn set_last_contact(&self, device: &str, at: i64) {
        seed_last_contact(&self.db.path, device, at).await;
    }
}

//! Helpers of the burst panel cases (#156, #267): two enrolled devices
//! (`dev-example`, `dev-other`), bursts registered and files uploaded
//! through the real device API of #155, and the two panel reads
//! `GET /anti-theft/{device}/bursts` and `…/bursts/{burst}/{file}`.
//!
//! The server stamps `received_at` with its own clock and offers no seam to
//! set it, so the cases that need a given reception time set it in the
//! database after registering (time is a boundary). Every value is fake:
//! the fix is a round number and the files are filler bytes.

use std::path::Path;

use atalaya_server::retention::Clock;
use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::Connection;

use super::bursts::{register, type_of, upload};
use super::{Db, FP_A, FP_B, NAME, Reply, connect, get, reply};

pub const DEV: &str = "dev-example";
pub const OTHER: &str = "dev-other";

pub const B1: &str = "burst-0001";
pub const B2: &str = "burst-0002";
pub const B3: &str = "burst-0003";
pub const B4: &str = "burst-0004";

pub const FRONT: &[u8] = b"FRONT-FILLER";
pub const BACK: &[u8] = b"BACK-FILLER";
pub const AUDIO: &[u8] = b"AUDIO-FILLER";

/// The fingerprint each fake device is enrolled with.
pub fn fingerprint_of(device: &str) -> &'static str {
    if device == OTHER { FP_B } else { FP_A }
}

/// The fix of the cases, with `ts` as its time.
pub fn fix_at(ts: i64) -> Value {
    json!({"lat":40.0,"lon":-3.0,"acc":12.5,"ts":ts,"prov":"gps"})
}

/// `GET /anti-theft/{device}/bursts` with the given headers.
pub fn list_path(device: &str) -> String {
    format!("/anti-theft/{device}/bursts")
}

/// `GET /anti-theft/{device}/bursts/{burst}/{file}`.
pub fn file_path(device: &str, burst: &str, file: &str) -> String {
    format!("/anti-theft/{device}/bursts/{burst}/{file}")
}

/// The `id` of every burst of a list body, in body order.
pub fn burst_ids(reply: &Reply) -> Vec<String> {
    reply.json()["bursts"]
        .as_array()
        .map(|bursts| {
            bursts
                .iter()
                .map(|burst| burst["id"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The `files` of burst `id` in a list body; `None` when it is not listed.
pub fn files_in(reply: &Reply, id: &str) -> Option<Vec<String>> {
    reply.json()["bursts"]
        .as_array()?
        .iter()
        .find(|burst| burst["id"] == id)?
        .get("files")?
        .as_array()
        .map(|files| {
            files
                .iter()
                .map(|file| file.as_str().unwrap_or_default().to_string())
                .collect()
        })
}

/// Sets `bursts.received_at` of one burst.
pub async fn set_received_at(path: &Path, device: &str, burst: &str, at: i64) {
    let mut connection = connect(path).await;
    sqlx::query("UPDATE bursts SET received_at = ? WHERE device_id = ? AND id = ?")
        .bind(at)
        .bind(device)
        .bind(burst)
        .execute(&mut connection)
        .await
        .expect("the reception time is set");
    connection.close().await.unwrap();
}

/// A migrated database with `dev-example` (`FP_A`) and `dev-other` (`FP_B`)
/// enrolled, and both routers over it. The panel's "now" is the given
/// clock (the system clock for `new`).
pub struct PanelFx {
    pub db: Db,
    pub device: Router,
    pub panel: Router,
}

impl PanelFx {
    pub async fn new() -> Self {
        Self::at(Clock::system()).await
    }

    pub async fn at(clock: Clock) -> Self {
        Self::on(Db::migrated().await, clock).await
    }

    /// The fixture on an existing migrated database.
    pub async fn on(db: Db, clock: Clock) -> Self {
        db.cli().enrol(DEV, NAME, FP_A);
        db.cli().enrol(OTHER, NAME, FP_B);
        let device = db.device_router();
        let panel = db.panel_router_with_clock(clock);
        Self { db, device, panel }
    }

    /// Registers `burst` for `device` with `ts` and the fix of the cases
    /// at `ts`; fails unless the device API accepts it.
    pub async fn register(&self, device: &str, burst: &str, ts: i64) {
        self.register_with_fix(device, burst, ts, fix_at(ts)).await;
    }

    pub async fn register_with_fix(&self, device: &str, burst: &str, ts: i64, fix: Value) {
        let body = json!({ "id": burst, "ts": ts, "fix": fix }).to_string();
        let answer = register(&self.device, device, Some(fingerprint_of(device)), &body).await;
        assert_eq!(answer.status, StatusCode::OK, "registered: {answer:?}");
    }

    /// Registers `burst` and sets its reception time to `received_at`.
    pub async fn register_at(&self, device: &str, burst: &str, ts: i64, received_at: i64) {
        self.register(device, burst, ts).await;
        self.received_at(device, burst, received_at).await;
    }

    pub async fn received_at(&self, device: &str, burst: &str, at: i64) {
        set_received_at(&self.db.path, device, burst, at).await;
    }

    /// Uploads `file` of `burst` through the device API; returns the answer.
    pub async fn try_upload(&self, device: &str, burst: &str, file: &str, bytes: &[u8]) -> Reply {
        upload(
            &self.device,
            device,
            burst,
            file,
            Some(fingerprint_of(device)),
            Some(type_of(file)),
            bytes,
        )
        .await
    }

    /// Uploads `file` and fails unless the device API accepts it.
    pub async fn upload(&self, device: &str, burst: &str, file: &str, bytes: &[u8]) {
        let answer = self.try_upload(device, burst, file, bytes).await;
        assert_eq!(answer.status, StatusCode::OK, "uploaded: {answer:?}");
    }

    /// Uploads the three filler files of `burst`.
    pub async fn upload_all(&self, device: &str, burst: &str) {
        self.upload(device, burst, "front_photo", FRONT).await;
        self.upload(device, burst, "back_photo", BACK).await;
        self.upload(device, burst, "audio", AUDIO).await;
    }

    /// B1 of the cases: `burst-0001`, ts 1700000000000, received
    /// 1700000001000, all three files.
    pub async fn b1(&self) {
        self.register_at(DEV, B1, 1_700_000_000_000, 1_700_000_001_000)
            .await;
        self.upload_all(DEV, B1).await;
    }

    /// B1..B4 of the cases, registered in the order B3, B1, B4, B2.
    pub async fn b1_to_b4(&self) {
        self.register_at(DEV, B3, 1_700_000_200_000, 1_700_000_201_000)
            .await;
        self.b1().await;
        self.register_at(DEV, B4, 1_700_000_100_000, 1_700_000_105_000)
            .await;
        self.register_at(DEV, B2, 1_700_000_100_000, 1_700_000_101_000)
            .await;
        self.upload(DEV, B2, "back_photo", BACK).await;
    }

    pub async fn list(&self, device: &str) -> Reply {
        reply(&self.panel, get(&list_path(device), &[])).await
    }

    pub async fn list_with(&self, device: &str, headers: &[(&str, &str)]) -> Reply {
        reply(&self.panel, get(&list_path(device), headers)).await
    }

    pub async fn file(&self, device: &str, burst: &str, file: &str) -> Reply {
        reply(&self.panel, get(&file_path(device, burst, file), &[])).await
    }

    pub async fn file_with(
        &self,
        device: &str,
        burst: &str,
        file: &str,
        headers: &[(&str, &str)],
    ) -> Reply {
        reply(&self.panel, get(&file_path(device, burst, file), headers)).await
    }
}

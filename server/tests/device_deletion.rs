//! Deleting a device from the panel (#117): `POST /devices/{device}/delete`
//! and the `deletable` field of `GET /devices`, run in process against one
//! temporary database. The panel's "now" is a manual clock; ages are seeded
//! relative to it.

mod common;

use std::path::{Path, PathBuf};

use atalaya_server::open_database;
use atalaya_server::retention::Clock;
use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

/// A migrated database and a manual panel clock at `now` (the wall clock
/// when the case starts, so that batches and commands look ordinary).
struct Fx {
    db: Db,
    clock: Clock,
    now: i64,
}

impl Fx {
    async fn new() -> Self {
        let now = now_ms();
        Self {
            db: Db::migrated().await,
            clock: Clock::manual(now),
            now,
        }
    }

    fn panel(&self) -> Router {
        self.db.panel_router_with_clock(self.clock.clone())
    }

    fn device_api(&self) -> Router {
        self.db.device_router()
    }

    async fn list(&self) -> Reply {
        reply(&self.panel(), get("/devices", &[])).await
    }

    async fn deletable(&self, id: &str) -> Option<bool> {
        deletable_in(&self.list().await.json(), id)
    }

    async fn delete(&self, id: &str) -> Reply {
        delete(&self.panel(), id).await
    }

    /// A device last seen `ago` ms before `now`, enrolled 30 days before.
    async fn seen(&self, id: &str, fingerprint: Option<&str>, ago: i64) {
        self.db
            .insert_device(
                id,
                NAME,
                fingerprint,
                Some(self.now - 30 * D),
                Some(self.now - ago),
            )
            .await;
    }

    /// A device that never contacted, enrolled `ago` ms before `now`.
    async fn never(&self, id: &str, fingerprint: Option<&str>, ago: i64) {
        self.db
            .insert_device(id, NAME, fingerprint, Some(self.now - ago), None)
            .await;
    }

    /// `fixes` fixes and `samples` samples through the device API, then the
    /// last contact put back `ago` ms before `now`.
    async fn with_data(&self, id: &str, fingerprint: &str, fixes: usize, samples: usize, ago: i64) {
        let fixes: Vec<Value> = (1..=fixes)
            .map(|n| fix_at(&format!("{id}-fix-{n}"), self.now - n as i64 * 1000))
            .collect();
        let samples: Vec<Value> = (1..=samples)
            .map(|n| sample_at(&format!("{id}-s-{n}"), self.now - n as i64 * 1000, 50))
            .collect();
        let sent = post(
            &self.device_api(),
            id,
            Some(fingerprint),
            &batch(&fixes, &samples),
        )
        .await;
        assert_eq!(sent.status, StatusCode::OK, "the data is stored: {sent:?}");
        self.db.set_last_contact(id, Some(self.now - ago)).await;
    }

    /// A device seen `ago` ms ago with fixes, samples, a pending and an
    /// acknowledged command (ids `base` and `base + 1`).
    async fn full(&self, id: &str, fingerprint: &str, ago: i64, base: i64) {
        self.seen(id, Some(fingerprint), ago).await;
        self.with_data(id, fingerprint, 2, 2, ago).await;
        seed_command(&self.db.path, base, id, "pending", self.now - 2 * D).await;
        seed_command(&self.db.path, base + 1, id, "ok", self.now - 3 * D).await;
    }

    async fn status_of(&self, id: &str) -> Reply {
        reply(&self.panel(), get(&format!("/status/{id}"), &[])).await
    }

    async fn locations_of(&self, id: &str) -> Reply {
        reply(
            &self.panel(),
            get(&range_path(id, 0, 4_000_000_000_000), &[]),
        )
        .await
    }

    async fn stops_of(&self, id: &str) -> Reply {
        let path = format!("/locations/{id}/stops?from=0&to=4000000000000");
        reply(&self.panel(), get(&path, &[])).await
    }
}

/// Status and body of a reply.
fn answer(reply: &Reply) -> (StatusCode, String) {
    (reply.status, reply.text())
}

// ---------------------------------------------------------------------------
// TC-001, TC-002: the enrolment moment
// ---------------------------------------------------------------------------

/// TC-001
#[tokio::test]
async fn tc_001_device_add_stores_a_moment_not_after_the_call() {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);
    let t1 = now_ms();
    let panel = db.panel_router_with_clock(Clock::manual(t1 + WEEK + 1));

    let list = reply(&panel, get("/devices", &[])).await.json();

    assert_eq!(deletable_in(&list, "dev-a"), Some(true), "{list}");
}

/// TC-001
#[tokio::test]
async fn tc_001_device_add_stores_a_moment_not_before_the_call() {
    let db = Db::migrated().await;
    let t0 = now_ms();
    db.cli().enrol("dev-a", NAME, FP_A);
    let panel = db.panel_router_with_clock(Clock::manual(t0 + WEEK));

    let list = reply(&panel, get("/devices", &[])).await.json();

    assert_eq!(deletable_in(&list, "dev-a"), Some(false), "{list}");
}

/// TC-001
#[tokio::test]
async fn tc_001_a_new_device_is_not_deletable() {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);

    let list = reply(&db.panel_router(), get("/devices", &[])).await.json();

    assert_eq!(deletable_in(&list, "dev-a"), Some(false), "{list}");
}

/// TC-001
#[tokio::test]
async fn tc_001_two_devices_added_in_sequence_get_their_own_moment() {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);
    let t1 = now_ms();
    until_past(t1, 2).await;
    db.cli().enrol("dev-b", NAME, FP_B);
    let panel = db.panel_router_with_clock(Clock::manual(t1 + WEEK + 1));

    let list = reply(&panel, get("/devices", &[])).await.json();

    assert_eq!(
        (deletable_in(&list, "dev-a"), deletable_in(&list, "dev-b")),
        (Some(true), Some(false)),
        "{list}"
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_set_fingerprint_and_revoke_keep_the_enrolment_moment() {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);
    let t1 = now_ms();
    until_past(t1, 2).await;
    db.cli()
        .expect_success(&["device", "set-fingerprint", "dev-a", FP_B]);
    until_past(t1, 4).await;
    db.cli().revoke("dev-a");
    let panel = db.panel_router_with_clock(Clock::manual(t1 + WEEK + 1));

    let list = reply(&panel, get("/devices", &[])).await.json();

    assert_eq!(deletable_in(&list, "dev-a"), Some(true), "{list}");
}

// ---------------------------------------------------------------------------
// TC-003: devices enrolled before this version
// ---------------------------------------------------------------------------

/// A database file in the schema before #117 (the migrations up to
/// 2026-12-03), with `dev-a` never seen and `dev-b` seen 30 days before the
/// wall clock.
async fn legacy_database() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let migrations = dir.path().join("migrations");
    std::fs::create_dir(&migrations).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for entry in std::fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".sql") && name.as_str() < "20261204" {
            std::fs::copy(entry.path(), migrations.join(&name)).unwrap();
        }
    }
    let path = dir.path().join("atalaya.db");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    sqlx::migrate::Migrator::new(migrations.as_path())
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO devices (id, name, fingerprint, last_contact) VALUES \
         ('dev-a', 'Legacy A', ?, NULL), ('dev-b', 'Legacy B', ?, ?)",
    )
    .bind(FP_A)
    .bind(FP_B)
    .bind(now_ms() - 30 * D)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
    (dir, path)
}

/// TC-003
#[tokio::test]
async fn tc_003_a_legacy_device_without_contact_is_not_deletable() {
    let (_dir, path) = legacy_database().await;
    let t0 = now_ms();
    let pool = open_database(&path).await.unwrap();
    let panel = atalaya_server::panel_router_with_clock(pool, Clock::manual(t0 - 50 + WEEK));

    let list = reply(&panel, get("/devices", &[])).await.json();

    assert_eq!(deletable_in(&list, "dev-a"), Some(false), "{list}");
}

/// TC-003
#[tokio::test]
async fn tc_003_a_legacy_device_without_contact_cannot_be_deleted() {
    let (_dir, path) = legacy_database().await;
    let pool = open_database(&path).await.unwrap();
    let panel = atalaya_server::panel_router_with_clock(pool, Clock::manual(now_ms()));

    let deleted = delete(&panel, "dev-a").await;

    assert_eq!(deleted.status, StatusCode::CONFLICT);
}

/// TC-003
#[tokio::test]
async fn tc_003_a_legacy_device_seen_30_days_ago_is_deletable_and_deleted() {
    let (_dir, path) = legacy_database().await;
    let pool = open_database(&path).await.unwrap();
    let panel = atalaya_server::panel_router_with_clock(pool, Clock::manual(now_ms()));

    let listed = deletable_in(&reply(&panel, get("/devices", &[])).await.json(), "dev-b");
    let deleted = delete(&panel, "dev-b").await.status;

    assert_eq!((listed, deleted), (Some(true), StatusCode::NO_CONTENT));
}

/// TC-003
#[tokio::test]
async fn tc_003_opening_again_does_not_move_the_legacy_moment() {
    let (_dir, path) = legacy_database().await;
    let first = open_database(&path).await.unwrap();
    let t1 = now_ms();
    first.close().await;
    until_past(t1, 120).await;
    let pool = open_database(&path).await.unwrap();
    let panel = atalaya_server::panel_router_with_clock(pool, Clock::manual(t1 + 50 + WEEK));

    let list = reply(&panel, get("/devices", &[])).await.json();

    assert_eq!(deletable_in(&list, "dev-a"), Some(true), "{list}");
}

// ---------------------------------------------------------------------------
// TC-004 … TC-006: the 7-day rule
// ---------------------------------------------------------------------------

/// TC-004
#[tokio::test]
async fn tc_004_devices_seen_more_than_7_days_ago_are_deletable() {
    let fx = Fx::new().await;
    fx.seen("seen-8d", Some(FP_A), 8 * D).await;
    fx.seen("seen-7d-1ms", Some(FP_B), WEEK + 1).await;
    fx.db
        .insert_device(
            "seen-8d-new",
            NAME,
            Some(FP_C),
            Some(fx.now - D),
            Some(fx.now - 8 * D),
        )
        .await;
    fx.seen("revoked-8d", None, 8 * D).await;

    let list = fx.list().await.json();

    let deletable: Vec<Option<bool>> = ["seen-8d", "seen-7d-1ms", "seen-8d-new", "revoked-8d"]
        .iter()
        .map(|id| deletable_in(&list, id))
        .collect();
    assert_eq!(deletable, [Some(true); 4], "{list}");
}

/// TC-005
#[tokio::test]
async fn tc_005_never_contacted_devices_are_measured_from_enrolment() {
    let fx = Fx::new().await;
    fx.never("new-10d", Some(FP_A), 10 * D).await;
    fx.never("new-6d", Some(FP_B), 6 * D).await;
    fx.never("revoked-10d", None, 10 * D).await;
    fx.never("revoked-6d", None, 6 * D).await;

    let list = fx.list().await.json();

    let deletable: Vec<Option<bool>> = ["new-10d", "new-6d", "revoked-10d", "revoked-6d"]
        .iter()
        .map(|id| deletable_in(&list, id))
        .collect();
    assert_eq!(
        deletable,
        [Some(true), Some(false), Some(true), Some(false)],
        "{list}"
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_never_contacted_devices_are_deleted_only_after_7_days() {
    let fx = Fx::new().await;
    fx.never("new-10d", Some(FP_A), 10 * D).await;
    fx.never("new-6d", Some(FP_B), 6 * D).await;
    fx.never("revoked-10d", None, 10 * D).await;
    fx.never("revoked-6d", None, 6 * D).await;

    let mut statuses = Vec::new();
    for id in ["new-10d", "new-6d", "revoked-10d", "revoked-6d"] {
        statuses.push(fx.delete(id).await.status);
    }

    assert_eq!(
        statuses,
        [
            StatusCode::NO_CONTENT,
            StatusCode::CONFLICT,
            StatusCode::NO_CONTENT,
            StatusCode::CONFLICT
        ]
    );
}

/// The devices of TC-006: none is deletable at `now`.
async fn given_recent(fx: &Fx) {
    fx.seen("seen-6d", Some(FP_A), 6 * D).await;
    fx.seen("seen-7d", Some(FP_B), WEEK).await;
    fx.never("new-7d", Some(FP_C), WEEK).await;
    fx.seen("seen-6d-old", None, 6 * D).await;
}

const RECENT: [&str; 4] = ["seen-6d", "seen-7d", "new-7d", "seen-6d-old"];

/// TC-006
#[tokio::test]
async fn tc_006_recent_or_exactly_7_days_devices_are_not_deletable() {
    let fx = Fx::new().await;
    given_recent(&fx).await;

    let list = fx.list().await.json();

    let deletable: Vec<Option<bool>> = RECENT.iter().map(|id| deletable_in(&list, id)).collect();
    assert_eq!(deletable, [Some(false); 4], "{list}");
}

/// TC-006
#[tokio::test]
async fn tc_006_recent_or_exactly_7_days_devices_are_not_deleted() {
    let fx = Fx::new().await;
    given_recent(&fx).await;

    let mut statuses = Vec::new();
    for id in RECENT {
        statuses.push(fx.delete(id).await.status);
    }

    assert_eq!(statuses, [StatusCode::CONFLICT; 4]);
}

/// TC-006
#[tokio::test]
async fn tc_006_one_millisecond_later_the_exactly_7_days_devices_become_deletable() {
    let fx = Fx::new().await;
    given_recent(&fx).await;
    fx.clock.set(fx.now + 1);

    let list = fx.list().await.json();

    let deletable: Vec<Option<bool>> = RECENT.iter().map(|id| deletable_in(&list, id)).collect();
    assert_eq!(
        deletable,
        [Some(false), Some(true), Some(true), Some(false)],
        "{list}"
    );
}

// ---------------------------------------------------------------------------
// TC-007 … TC-012: the route
// ---------------------------------------------------------------------------

/// TC-007
#[tokio::test]
async fn tc_007_deleting_a_deletable_device_answers_204_with_an_empty_body() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;

    let deleted = fx.delete("dev-a").await;

    assert_eq!(answer(&deleted), (StatusCode::NO_CONTENT, String::new()));
}

/// TC-007
#[tokio::test]
async fn tc_007_a_deleted_device_is_no_longer_listed() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.seen("dev-b", Some(FP_B), D).await;

    fx.delete("dev-a").await;

    assert_eq!(listed_ids(&fx.list().await.json()), ["dev-b"]);
}

/// TC-007
#[tokio::test]
async fn tc_007_a_body_is_ignored() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;

    let deleted = reply(
        &fx.panel(),
        delete_request(
            "dev-a",
            &[("content-type", "application/json")],
            r#"{"x":1}"#,
        ),
    )
    .await;

    assert_eq!(answer(&deleted), (StatusCode::NO_CONTENT, String::new()));
}

/// TC-007
#[tokio::test]
async fn tc_007_a_fingerprint_header_is_ignored() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;

    let deleted = reply(&fx.panel(), delete_request("dev-a", &[(HEADER, FP_A)], "")).await;

    assert_eq!(answer(&deleted), (StatusCode::NO_CONTENT, String::new()));
}

/// TC-008
#[tokio::test]
async fn tc_008_a_recent_device_answers_409() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 6 * D, 1).await;

    let refused = fx.delete("dev-a").await;

    assert_eq!(refused.status, StatusCode::CONFLICT);
}

/// TC-008
#[tokio::test]
async fn tc_008_a_refused_deletion_changes_nothing_the_panel_shows() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 6 * D, 1).await;
    let before = (
        fx.list().await.body,
        fx.status_of("dev-a").await.body,
        fx.locations_of("dev-a").await.body,
    );

    fx.delete("dev-a").await;

    let after = (
        fx.list().await.body,
        fx.status_of("dev-a").await.body,
        fx.locations_of("dev-a").await.body,
    );
    assert_eq!(after, before);
}

/// TC-008
#[tokio::test]
async fn tc_008_a_refused_deletion_keeps_the_fingerprint_working() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 6 * D, 1).await;

    fx.delete("dev-a").await;

    assert_eq!(
        post_fix(&fx.device_api(), "dev-a", Some(FP_A), VALID_2).await,
        StatusCode::OK
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_a_second_refused_deletion_is_409_again() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 6 * D, 1).await;

    let first = fx.delete("dev-a").await.status;
    let second = fx.delete("dev-a").await.status;

    assert_eq!([first, second], [StatusCode::CONFLICT; 2]);
}

/// TC-009
#[tokio::test]
async fn tc_009_an_unknown_device_answers_404_and_deletes_nothing() {
    let fx = Fx::new().await;
    fx.full("dev-b", FP_B, 8 * D, 1).await;
    let before = fx.db.all_rows().await;

    let missing = fx.delete("nobody").await.status;

    assert_eq!(
        (missing, fx.db.all_rows().await == before),
        (StatusCode::NOT_FOUND, true)
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_a_deleted_device_answers_404_the_second_time() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;

    let first = fx.delete("dev-a").await.status;
    let second = fx.delete("dev-a").await.status;

    assert_eq!(
        [first, second],
        [StatusCode::NO_CONTENT, StatusCode::NOT_FOUND]
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_odd_ids_answer_404_and_delete_nothing() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    let before = fx.db.all_rows().await;
    let long = "x".repeat(5000);

    let mut statuses = Vec::new();
    for id in ["../x", "%zz", long.as_str()] {
        statuses.push(fx.delete(id).await.status);
    }

    assert_eq!(
        (statuses, fx.db.all_rows().await == before),
        (vec![StatusCode::NOT_FOUND; 3], true)
    );
}

/// TC-010
#[tokio::test]
async fn tc_010_a_closed_database_answers_503() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    let panel = fx.panel();
    fx.db.pool.close().await;

    let failed = delete(&panel, "dev-a").await;

    assert_eq!(failed.status, StatusCode::SERVICE_UNAVAILABLE);
}

/// A fault injected in the test database: deleting the `devices` row
/// fails, after the rows of the other tables were deleted.
const DEVICE_DELETE_FAULT: &str = "CREATE TRIGGER fail_device_delete BEFORE DELETE ON devices \
     BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";

/// TC-010
#[tokio::test]
async fn tc_010_a_fault_while_deleting_answers_503_and_keeps_the_device() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.db.execute(DEVICE_DELETE_FAULT).await;

    let failed = fx.delete("dev-a").await.status;

    assert_eq!(
        (failed, listed_ids(&fx.list().await.json())),
        (StatusCode::SERVICE_UNAVAILABLE, vec!["dev-a".to_string()])
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_delete_is_answered_on_the_panel_without_a_fingerprint_like_refresh() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.seen("dev-r", Some(FP_B), D).await;

    let refreshed = send(&fx.panel(), refresh_request("dev-r", &[], "")).await.0;
    let deleted = send(&fx.panel(), delete_request("dev-a", &[], "")).await.0;

    assert_eq!((refreshed.is_success(), deleted.is_success()), (true, true));
}

/// TC-011
#[tokio::test]
async fn tc_011_delete_is_not_answered_on_the_device_api_like_refresh() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    let device = fx.device_api();

    let refreshed = send(&device, refresh_request("dev-a", &[(HEADER, FP_A)], ""))
        .await
        .0;
    let deleted = send(&device, delete_request("dev-a", &[(HEADER, FP_A)], ""))
        .await
        .0;

    assert_eq!([refreshed, deleted], [StatusCode::NOT_FOUND; 2]);
}

/// TC-012
#[tokio::test]
async fn tc_012_the_route_is_404_on_the_device_api_with_any_fingerprint() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.seen("dev-b", Some(FP_B), D).await;
    let device = fx.device_api();

    let mut statuses = Vec::new();
    for headers in [
        vec![(HEADER, FP_A)],
        vec![(HEADER, FP_B)],
        vec![(HEADER, FP_UNKNOWN)],
        vec![],
    ] {
        statuses.push(send(&device, delete_request("dev-a", &headers, "")).await.0);
    }

    assert_eq!(statuses, [StatusCode::NOT_FOUND; 4]);
}

/// TC-012
#[tokio::test]
async fn tc_012_the_device_api_attempts_leave_the_device_and_its_data() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    let before = fx.db.all_rows().await;
    let device = fx.device_api();

    for headers in [vec![(HEADER, FP_A)], vec![(HEADER, FP_B)], vec![]] {
        for method in [Method::POST, Method::GET, Method::DELETE] {
            let path = "/devices/dev-a/delete";
            send(&device, request(method, path, &headers, "")).await;
        }
    }

    assert_eq!(fx.db.all_rows().await, before);
}

/// TC-012
#[tokio::test]
async fn tc_012_other_methods_on_the_device_api_are_refused() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    let device = fx.device_api();

    let mut answered = Vec::new();
    for method in [Method::GET, Method::DELETE] {
        let status = send(
            &device,
            request(
                method.clone(),
                "/devices/dev-a/delete",
                &[(HEADER, FP_A)],
                "",
            ),
        )
        .await
        .0;
        if status != StatusCode::NOT_FOUND && status != StatusCode::METHOD_NOT_ALLOWED {
            answered.push((method, status));
        }
    }

    assert_eq!(answered, []);
}

/// TC-012
#[tokio::test]
async fn tc_012_no_device_api_route_creates_or_changes_a_device() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    let device = fx.device_api();
    let headers = [(HEADER, FP_A), ("content-type", "application/json")];
    let body = r#"{"id":"dev-z","name":"Z","fingerprint":"eeee"}"#;

    let statuses = [
        send(&device, request(Method::POST, "/devices", &headers, body))
            .await
            .0,
        send(
            &device,
            request(Method::PUT, "/devices/dev-a", &headers, body),
        )
        .await
        .0,
        send(
            &device,
            request(Method::POST, "/devices/dev-a/fingerprint", &headers, body),
        )
        .await
        .0,
    ];

    assert_eq!(statuses, [StatusCode::NOT_FOUND; 3]);
}

// ---------------------------------------------------------------------------
// TC-013, TC-014: what a deletion removes
// ---------------------------------------------------------------------------

/// `dev-a` and `dev-b`, both seen 8 days ago, each with 3 fixes, 3 samples
/// and 2 commands with acks.
async fn given_two_full(fx: &Fx) {
    for (id, fingerprint, base) in [("dev-a", FP_A, 10), ("dev-b", FP_B, 20)] {
        fx.seen(id, Some(fingerprint), 8 * D).await;
        fx.with_data(id, fingerprint, 3, 3, 8 * D).await;
        seed_command(&fx.db.path, base, id, "ok", fx.now - 2 * D).await;
        seed_command(&fx.db.path, base + 1, id, "error", fx.now - 3 * D).await;
    }
}

/// TC-013
#[tokio::test]
async fn tc_013_no_table_keeps_a_row_of_the_deleted_device() {
    let fx = Fx::new().await;
    given_two_full(&fx).await;

    fx.delete("dev-a").await;

    assert_eq!(
        fx.db.tables_with_rows_of("dev-a").await,
        Vec::<String>::new()
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_the_rows_of_another_device_are_untouched() {
    let fx = Fx::new().await;
    given_two_full(&fx).await;
    let before = fx.db.rows_of("dev-b").await;

    fx.delete("dev-a").await;

    assert_eq!(fx.db.rows_of("dev-b").await, before);
}

/// TC-013
#[tokio::test]
async fn tc_013_the_panel_shows_the_other_device_as_before() {
    let fx = Fx::new().await;
    given_two_full(&fx).await;
    let before = (
        fx.status_of("dev-b").await.body,
        fx.locations_of("dev-b").await.body,
    );

    fx.delete("dev-a").await;

    let after = (
        fx.status_of("dev-b").await.body,
        fx.locations_of("dev-b").await.body,
    );
    assert_eq!(after, before);
}

/// TC-014
#[tokio::test]
async fn tc_014_a_fault_late_in_the_deletion_rolls_everything_back() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.db.execute(DEVICE_DELETE_FAULT).await;
    let before = fx.db.rows_of("dev-a").await;

    fx.delete("dev-a").await;

    assert_eq!(fx.db.rows_of("dev-a").await, before);
}

/// TC-014
#[tokio::test]
async fn tc_014_after_a_failed_deletion_the_list_shows_the_same_contact() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.db.execute(DEVICE_DELETE_FAULT).await;
    let before = fx.list().await.json();

    fx.delete("dev-a").await;

    assert_eq!(fx.list().await.json(), before);
}

// ---------------------------------------------------------------------------
// TC-015: check and delete are one operation
// ---------------------------------------------------------------------------

/// TC-015
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_015_a_concurrent_batch_and_deletion_never_leave_orphan_rows() {
    let fx = Fx::new().await;
    let mut wrong = Vec::new();
    for round in 0..50 {
        let id = format!("dev-r{round}");
        let fingerprint = format!("{:0>64}", round + 1);
        fx.seen(&id, Some(&fingerprint), 8 * D).await;
        let body = batch(
            &[fix(&format!("fix-{round}"))],
            &[sample(&format!("s-{round}"))],
        );
        let (panel, device) = (fx.panel(), fx.device_api());
        let deleting = {
            let id = id.clone();
            tokio::spawn(async move { delete(&panel, &id).await.status })
        };
        let sending = {
            let (id, fingerprint) = (id.clone(), fingerprint.clone());
            tokio::spawn(async move { post(&device, &id, Some(&fingerprint), &body).await.status })
        };
        let (deleted, sent) = (deleting.await.unwrap(), sending.await.unwrap());
        let tables = fx.db.tables_with_rows_of(&id).await;
        let stored = (
            fx.db.fix_ids(&id).await.len(),
            fx.db.sample_ids(&id).await.len(),
        );
        let kept = deleted == StatusCode::CONFLICT && sent == StatusCode::OK && stored == (1, 1);
        let gone = deleted == StatusCode::NO_CONTENT
            && sent == StatusCode::UNAUTHORIZED
            && tables.is_empty();
        if !(kept || gone) {
            wrong.push((round, deleted, sent, tables));
        }
    }

    assert_eq!(wrong, []);
}

// ---------------------------------------------------------------------------
// TC-017, TC-018: after the deletion
// ---------------------------------------------------------------------------

/// `dev-a` (`FP_A`, with data) deleted; `dev-b` (`FP_B`) enrolled.
async fn given_deleted() -> Fx {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.seen("dev-b", Some(FP_B), D).await;
    let deleted = fx.delete("dev-a").await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "dev-a is deleted");
    fx
}

/// What a device sees, for byte comparison.
fn seen_by_device(reply: &Reply) -> (StatusCode, Option<String>, Vec<u8>) {
    (reply.status, reply.content_type.clone(), reply.body.clone())
}

/// TC-017
#[tokio::test]
async fn tc_017_telemetry_of_a_deleted_device_is_rejected_like_an_unenrolled_one() {
    let fx = given_deleted().await;
    let device = fx.device_api();

    let mut different = Vec::new();
    for fingerprint in [Some(FP_A), Some(FP_UNKNOWN), Some(FP_B), None] {
        let deleted = post(&device, "dev-a", fingerprint, VALID).await;
        let nobody = post(&device, "nobody", fingerprint, VALID).await;
        if seen_by_device(&deleted) != seen_by_device(&nobody) {
            different.push((fingerprint, deleted, nobody));
        }
    }

    assert_eq!(different, []);
}

/// TC-017
#[tokio::test]
async fn tc_017_commands_of_a_deleted_device_are_rejected_like_an_unenrolled_one() {
    let fx = given_deleted().await;
    let device = fx.device_api();

    let mut different = Vec::new();
    for fingerprint in [Some(FP_A), Some(FP_UNKNOWN), Some(FP_B), None] {
        let pairs = [
            (
                reply(&device, commands_request("dev-a", fingerprint)).await,
                reply(&device, commands_request("nobody", fingerprint)).await,
            ),
            (
                reply(
                    &device,
                    ack_request("dev-a", fingerprint, &ack_body(1, "ok")),
                )
                .await,
                reply(
                    &device,
                    ack_request("nobody", fingerprint, &ack_body(1, "ok")),
                )
                .await,
            ),
        ];
        for (deleted, nobody) in pairs {
            if seen_by_device(&deleted) != seen_by_device(&nobody) {
                different.push((fingerprint, deleted, nobody));
            }
        }
    }

    assert_eq!(different, []);
}

/// TC-017
#[tokio::test]
async fn tc_017_the_command_connection_of_a_deleted_device_is_refused_like_an_unenrolled_one() {
    let fx = given_deleted().await;
    let addr = ws::serve(fx.device_api()).await;

    let mut different = Vec::new();
    for fingerprint in [Some(FP_A), Some(FP_UNKNOWN), Some(FP_B), None] {
        let deleted = ws::WsClient::connect(addr, "dev-a", fingerprint)
            .await
            .err();
        let nobody = ws::WsClient::connect(addr, "nobody", fingerprint)
            .await
            .err();
        let refused = deleted.is_some() && nobody.is_some();
        if !refused || deleted != nobody {
            different.push((fingerprint, deleted, nobody));
        }
    }

    assert_eq!(different, []);
}

/// TC-017
#[tokio::test]
async fn tc_017_requests_of_a_deleted_device_store_nothing() {
    let fx = given_deleted().await;
    let device = fx.device_api();

    post(&device, "dev-a", Some(FP_A), VALID).await;
    reply(&device, commands_request("dev-a", Some(FP_A))).await;
    reply(
        &device,
        ack_request("dev-a", Some(FP_A), &ack_body(1, "ok")),
    )
    .await;

    assert_eq!(
        fx.db.tables_with_rows_of("dev-a").await,
        Vec::<String>::new()
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_the_other_device_is_accepted_and_the_old_fingerprint_is_not_its_own() {
    let fx = given_deleted().await;
    let device = fx.device_api();

    let statuses = [
        post_fix(&device, "dev-b", Some(FP_B), VALID).await,
        post_fix(&device, "dev-b", Some(FP_A), VALID_2).await,
    ];

    assert_eq!(statuses, [StatusCode::OK, StatusCode::UNAUTHORIZED]);
}

/// TC-018
#[tokio::test]
async fn tc_018_the_deleted_device_is_not_in_the_list() {
    let fx = given_deleted().await;

    assert_eq!(listed_ids(&fx.list().await.json()), ["dev-b"]);
}

/// TC-018
#[tokio::test]
async fn tc_018_the_panel_routes_of_the_deleted_device_answer_404() {
    let fx = given_deleted().await;

    let statuses = [
        fx.status_of("dev-a").await.status,
        fx.locations_of("dev-a").await.status,
        fx.stops_of("dev-a").await.status,
        refresh(&fx.panel(), "dev-a").await.status,
    ];

    assert_eq!(statuses, [StatusCode::NOT_FOUND; 4]);
}

/// TC-018
#[tokio::test]
async fn tc_018_a_refresh_of_the_deleted_device_creates_no_command() {
    let fx = given_deleted().await;

    refresh(&fx.panel(), "dev-a").await;

    assert_eq!(
        fx.db.tables_with_rows_of("dev-a").await,
        Vec::<String>::new()
    );
}

// ---------------------------------------------------------------------------
// TC-020: the `deletable` field
// ---------------------------------------------------------------------------

/// TC-020
#[tokio::test]
async fn tc_020_each_listed_device_has_exactly_the_five_fields() {
    let fx = Fx::new().await;
    fx.seen("seen-8d", Some(FP_A), 8 * D).await;
    fx.never("new-1d", None, D).await;

    let list = fx.list().await.json();

    let keys: Vec<Vec<String>> = list["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|device| {
            let mut keys: Vec<String> = device.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        })
        .collect();
    let expected: Vec<String> = ["deletable", "id", "last_contact", "name", "revoked"]
        .map(String::from)
        .to_vec();
    assert_eq!(keys, vec![expected.clone(), expected], "{list}");
}

/// TC-020
#[tokio::test]
async fn tc_020_deletable_follows_the_aging_table() {
    let fx = Fx::new().await;
    fx.seen("seen-8d", Some(FP_A), 8 * D).await;
    fx.seen("seen-6d", Some(FP_B), 6 * D).await;
    fx.seen("seen-7d", Some(FP_C), WEEK).await;
    fx.never("new-10d", None, 10 * D).await;
    fx.never("new-6d", None, 6 * D).await;

    let list = fx.list().await.json();

    let deletable: Vec<Option<bool>> = ["seen-8d", "seen-6d", "seen-7d", "new-10d", "new-6d"]
        .iter()
        .map(|id| deletable_in(&list, id))
        .collect();
    assert_eq!(
        deletable,
        [
            Some(true),
            Some(false),
            Some(false),
            Some(true),
            Some(false)
        ],
        "{list}"
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_the_list_never_carries_a_fingerprint() {
    let fx = Fx::new().await;
    fx.seen("seen-8d", Some(FP_A), 8 * D).await;
    fx.seen("seen-6d", Some(FP_B), 6 * D).await;

    let text = fx.list().await.text();

    assert!(
        !text.contains(FP_A) && !text.contains(FP_B) && !text.contains("fingerprint"),
        "{text}"
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_crossing_the_limit_between_two_requests_turns_false_into_true() {
    let fx = Fx::new().await;
    fx.seen("dev-a", Some(FP_A), WEEK - 10).await;
    let before = fx.deletable("dev-a").await;
    fx.clock.set(fx.now + 11);

    let after = fx.deletable("dev-a").await;

    assert_eq!((before, after), (Some(false), Some(true)));
}

// ---------------------------------------------------------------------------
// TC-032 … TC-038: the contract
// ---------------------------------------------------------------------------

/// `last_contact` of the contract example.
const EXAMPLE_CONTACT: i64 = 1_700_000_000_000;

/// The contract example: `dev-a` «Phone A», not revoked, seen at
/// 1700000000000, and the panel clock 8 days later.
async fn given_example() -> (Db, Router) {
    let db = Db::migrated().await;
    db.insert_device(
        "dev-a",
        "Phone A",
        Some(FP_A),
        Some(EXAMPLE_CONTACT - 30 * D),
        Some(EXAMPLE_CONTACT),
    )
    .await;
    let panel = db.panel_router_with_clock(Clock::manual(EXAMPLE_CONTACT + 8 * D));
    (db, panel)
}

/// TC-032
#[tokio::test]
async fn tc_032_the_list_body_is_the_contract_example() {
    let (_db, panel) = given_example().await;

    let list = reply(&panel, get("/devices", &[])).await;

    assert_eq!(
        list.json(),
        json!({"devices":[{"id":"dev-a","name":"Phone A","revoked":false,"last_contact":1700000000000_i64,"deletable":true}]})
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_the_list_is_200_json_and_not_cached() {
    let (_db, panel) = given_example().await;

    let list = reply(&panel, get("/devices", &[])).await;

    assert_eq!(
        (
            list.status,
            list.content_type.as_deref(),
            list.header("cache-control").as_deref()
        ),
        (StatusCode::OK, Some("application/json"), Some("no-store"))
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_the_list_is_ordered_by_name_ignoring_case_then_id() {
    let fx = Fx::new().await;
    fx.db
        .insert_device("dev-z", "beta", None, Some(fx.now), None)
        .await;
    fx.db
        .insert_device("dev-y", "Alfa", None, Some(fx.now), None)
        .await;
    fx.db
        .insert_device("dev-x", "alfa", None, Some(fx.now), None)
        .await;

    let list = fx.list().await.json();

    assert_eq!(listed_ids(&list), ["dev-x", "dev-y", "dev-z"]);
}

/// TC-032
#[tokio::test]
async fn tc_032_a_never_seen_device_has_a_null_last_contact() {
    let fx = Fx::new().await;
    fx.never("dev-a", Some(FP_A), D).await;

    let list = fx.list().await.json();

    assert_eq!(list["devices"][0]["last_contact"], Value::Null, "{list}");
}

/// TC-032
#[tokio::test]
async fn tc_032_a_closed_database_lists_503_database_unavailable() {
    let (db, panel) = given_example().await;
    db.pool.close().await;

    let list = reply(&panel, get("/devices", &[])).await;

    assert_eq!(
        answer(&list),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database unavailable\n".to_string()
        )
    );
}

/// TC-033
#[tokio::test]
async fn tc_033_a_deletion_is_204_with_zero_bytes() {
    let (_db, panel) = given_example().await;

    let deleted = delete(&panel, "dev-a").await;

    assert_eq!(
        (deleted.status, deleted.body.len()),
        (StatusCode::NO_CONTENT, 0)
    );
}

/// TC-033
#[tokio::test]
async fn tc_033_a_repeated_deletion_is_404() {
    let (_db, panel) = given_example().await;
    delete(&panel, "dev-a").await;

    let repeated = delete(&panel, "dev-a").await;

    assert_eq!(repeated.status, StatusCode::NOT_FOUND);
}

/// TC-033
#[tokio::test]
async fn tc_033_a_percent_encoded_id_deletes_the_decoded_device() {
    let (_db, panel) = given_example().await;

    let deleted = delete(&panel, "dev%2Da").await.status;
    let listed = listed_ids(&reply(&panel, get("/devices", &[])).await.json());

    assert_eq!((deleted, listed), (StatusCode::NO_CONTENT, vec![]));
}

/// TC-033
#[tokio::test]
async fn tc_033_an_id_with_a_space_is_deleted() {
    let (db, panel) = given_example().await;
    db.insert_device(
        "dev x",
        "Phone X",
        None,
        Some(EXAMPLE_CONTACT - 30 * D),
        None,
    )
    .await;

    let deleted = delete(&panel, "dev%20x").await.status;
    let listed = listed_ids(&reply(&panel, get("/devices", &[])).await.json());

    assert_eq!(
        (deleted, listed),
        (StatusCode::NO_CONTENT, vec!["dev-a".to_string()])
    );
}

const NOT_FOUND_BODY: &str = "device not found\n";

/// TC-034
#[tokio::test]
async fn tc_034_an_unknown_device_is_404_device_not_found() {
    let (_db, panel) = given_example().await;

    let missing = delete(&panel, "ghost").await;

    assert_eq!(
        answer(&missing),
        (StatusCode::NOT_FOUND, NOT_FOUND_BODY.to_string())
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_an_already_deleted_device_is_404_device_not_found() {
    let (_db, panel) = given_example().await;
    delete(&panel, "dev-a").await;

    let again = delete(&panel, "dev-a").await;

    assert_eq!(
        answer(&again),
        (StatusCode::NOT_FOUND, NOT_FOUND_BODY.to_string())
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_an_undecodable_id_is_404_device_not_found() {
    let (_db, panel) = given_example().await;

    let odd = delete(&panel, "%ff%fe").await;

    assert_eq!(
        answer(&odd),
        (StatusCode::NOT_FOUND, NOT_FOUND_BODY.to_string())
    );
}

/// TC-035
#[tokio::test]
async fn tc_035_a_recent_device_is_409_device_not_deletable() {
    let fx = Fx::new().await;
    fx.seen("dev-recent", Some(FP_A), D).await;

    let refused = fx.delete("dev-recent").await;

    assert_eq!(
        answer(&refused),
        (StatusCode::CONFLICT, "device not deletable\n".to_string())
    );
}

/// TC-035
#[tokio::test]
async fn tc_035_a_refused_deletion_writes_nothing() {
    let fx = Fx::new().await;
    fx.full("dev-recent", FP_A, D, 1).await;
    let before = fx.db.all_rows().await;

    fx.delete("dev-recent").await;

    assert_eq!(fx.db.all_rows().await, before);
}

/// TC-035
#[tokio::test]
async fn tc_035_a_never_seen_device_created_exactly_7_days_ago_is_409() {
    let fx = Fx::new().await;
    fx.never("dev-new", Some(FP_A), WEEK).await;

    let refused = fx.delete("dev-new").await;

    assert_eq!(refused.status, StatusCode::CONFLICT);
}

const UNAVAILABLE: &str = "database unavailable\n";

/// TC-036
#[tokio::test]
async fn tc_036_a_closed_database_is_503_database_unavailable() {
    let (db, panel) = given_example().await;
    db.pool.close().await;

    let failed = delete(&panel, "dev-a").await;

    assert_eq!(
        answer(&failed),
        (StatusCode::SERVICE_UNAVAILABLE, UNAVAILABLE.to_string())
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_a_fault_mid_transaction_is_503_database_unavailable() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.db.execute(DEVICE_DELETE_FAULT).await;

    let failed = fx.delete("dev-a").await;

    assert_eq!(
        answer(&failed),
        (StatusCode::SERVICE_UNAVAILABLE, UNAVAILABLE.to_string())
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_after_a_fault_every_row_of_the_device_is_intact() {
    let fx = Fx::new().await;
    fx.full("dev-a", FP_A, 8 * D, 1).await;
    fx.db.execute(DEVICE_DELETE_FAULT).await;
    let before = fx.db.all_rows().await;

    fx.delete("dev-a").await;

    assert_eq!(fx.db.all_rows().await, before);
}

/// TC-037
#[tokio::test]
async fn tc_037_the_device_router_answers_404_and_leaves_the_device() {
    let (db, _panel) = given_example().await;
    let before = db.all_rows().await;

    let status = send(&db.device_router(), delete_request("dev-a", &[], ""))
        .await
        .0;

    assert_eq!(
        (status, db.all_rows().await == before),
        (StatusCode::NOT_FOUND, true)
    );
}

/// TC-037
#[tokio::test]
async fn tc_037_headers_and_body_on_the_panel_request_are_ignored() {
    let (_db, panel) = given_example().await;

    let deleted = reply(
        &panel,
        delete_request(
            "dev-a",
            &[(HEADER, FP_B), ("content-type", "text/plain")],
            "anything",
        ),
    )
    .await;

    assert_eq!(answer(&deleted), (StatusCode::NO_CONTENT, String::new()));
}

/// TC-038
#[tokio::test]
async fn tc_038_deletable_is_strictly_more_than_604800000_ms() {
    let fx = Fx::new().await;
    fx.seen("exact", None, 604_800_000).await;
    fx.seen("over", None, 604_800_001).await;
    fx.seen("under", None, 604_799_999).await;

    let list = fx.list().await.json();

    let deletable: Vec<Option<bool>> = ["exact", "over", "under"]
        .iter()
        .map(|id| deletable_in(&list, id))
        .collect();
    assert_eq!(deletable, [Some(false), Some(true), Some(false)], "{list}");
}

/// TC-038
#[tokio::test]
async fn tc_038_the_contact_wins_over_an_older_enrolment() {
    let fx = Fx::new().await;
    fx.db
        .insert_device(
            "dev-a",
            NAME,
            None,
            Some(fx.now - 30 * D),
            Some(fx.now - 604_799_999),
        )
        .await;

    assert_eq!(fx.deletable("dev-a").await, Some(false));
}

/// TC-038
#[tokio::test]
async fn tc_038_without_contact_the_enrolment_is_measured() {
    let fx = Fx::new().await;
    fx.never("dev-a", None, 604_800_001).await;

    assert_eq!(fx.deletable("dev-a").await, Some(true));
}

/// TC-038
#[tokio::test]
async fn tc_038_devices_of_identical_age_get_the_same_value_in_one_response() {
    let fx = Fx::new().await;
    fx.seen("dev-a", None, 604_800_001).await;
    fx.seen("dev-b", None, 604_800_001).await;

    let list = fx.list().await.json();

    assert_eq!(
        (deletable_in(&list, "dev-a"), deletable_in(&list, "dev-b")),
        (Some(true), Some(true)),
        "{list}"
    );
}

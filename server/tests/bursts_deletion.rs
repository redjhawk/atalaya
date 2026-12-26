//! Deleting a device deletes its bursts (#155): TC-036 and TC-037. The
//! panel's "now" is a manual clock; ages are seeded relative to it.

mod common;

use atalaya_server::retention::Clock;
use axum::Router;
use axum::http::StatusCode;
use common::bursts::*;
use common::*;

const DEVICE_DELETE_FAULT: &str = "CREATE TRIGGER fail_device_delete BEFORE DELETE ON devices \
     BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";

struct Fx {
    db: Db,
    device: Router,
    panel: Router,
    now: i64,
}

impl Fx {
    async fn new() -> Self {
        let now = now_ms();
        let db = Db::migrated().await;
        let device = db.device_router();
        let panel = db.panel_router_with_clock(Clock::manual(now));
        Self {
            db,
            device,
            panel,
            now,
        }
    }

    /// A device enrolled 30 days ago, with its last contact put back `ago`
    /// ms before `now` once its bursts are stored.
    async fn device_seen(&self, id: &str, fingerprint: &str, ago: i64) {
        self.db
            .insert_device(
                id,
                NAME,
                Some(fingerprint),
                Some(self.now - 30 * D),
                Some(self.now - ago),
            )
            .await;
    }

    /// Registers `burst` for `id` and uploads `files` to it.
    async fn burst(&self, id: &str, fingerprint: &str, burst: &str, files: &[&str]) {
        let registered = register(
            &self.device,
            id,
            Some(fingerprint),
            &burst_body(burst, TS, 40.0),
        )
        .await;
        assert_eq!(registered.status, StatusCode::OK, "{registered:?}");
        for file in files {
            let uploaded = upload(
                &self.device,
                id,
                burst,
                file,
                Some(fingerprint),
                Some(type_of(file)),
                format!("{id}-{burst}-{file}").as_bytes(),
            )
            .await;
            assert_eq!(uploaded.status, StatusCode::OK, "{uploaded:?}");
        }
    }

    async fn age(&self, id: &str, ago: i64) {
        self.db.set_last_contact(id, Some(self.now - ago)).await;
    }

    /// `phone-1` with two bursts (three files, none) and `phone-2` with one
    /// burst and one file; `phone-1` last seen `ago` ms ago.
    async fn given(&self, ago: i64) {
        self.device_seen("phone-1", FP_A, ago).await;
        self.device_seen("phone-2", FP_B, D).await;
        self.burst("phone-1", FP_A, "burst-a", &FILES).await;
        self.burst("phone-1", FP_A, "burst-b", &[]).await;
        self.burst("phone-2", FP_B, "burst-a", &["audio"]).await;
        self.age("phone-1", ago).await;
        self.age("phone-2", D).await;
    }

    async fn delete(&self, id: &str) -> Reply {
        delete(&self.panel, id).await
    }
}

/// TC-036
#[tokio::test]
async fn tc_036_deleting_a_device_with_bursts_answers_as_before() {
    let fx = Fx::new().await;
    fx.given(8 * D).await;

    let deleted = fx.delete("phone-1").await;

    assert_eq!(
        (deleted.status, deleted.text()),
        (StatusCode::NO_CONTENT, String::new())
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_no_burst_or_file_of_the_deleted_device_remains() {
    let fx = Fx::new().await;
    fx.given(8 * D).await;

    fx.delete("phone-1").await;

    assert_eq!(
        (
            read_bursts(&fx.db.path, "phone-1").await,
            read_files(&fx.db.path, "phone-1", "burst-a").await,
            fx.db.tables_with_rows_of("phone-1").await
        ),
        (vec![], vec![], Vec::<String>::new())
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_the_bursts_of_another_device_are_untouched() {
    let fx = Fx::new().await;
    fx.given(8 * D).await;
    let before = (
        read_bursts(&fx.db.path, "phone-2").await,
        fx.db.rows_of("phone-2").await,
    );

    fx.delete("phone-1").await;

    assert_eq!(
        (
            read_bursts(&fx.db.path, "phone-2").await,
            fx.db.rows_of("phone-2").await
        ),
        before
    );
    assert_eq!(
        read_file(&fx.db.path, "phone-2", "burst-a", "audio").await,
        Some(b"phone-2-burst-a-audio".to_vec())
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_a_device_without_bursts_is_deleted_as_before() {
    let fx = Fx::new().await;
    fx.device_seen("phone-1", FP_A, 8 * D).await;

    let deleted = fx.delete("phone-1").await;

    assert_eq!(
        (deleted.status, fx.db.tables_with_rows_of("phone-1").await),
        (StatusCode::NO_CONTENT, Vec::<String>::new())
    );
}

/// TC-037
#[tokio::test]
async fn tc_037_a_refused_deletion_keeps_the_bursts_and_files() {
    let fx = Fx::new().await;
    fx.given(6 * D).await;
    let before = burst_snapshot(&fx.db.path).await;

    let refused = fx.delete("phone-1").await;

    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(burst_snapshot(&fx.db.path).await, before);
}

/// TC-037
#[tokio::test]
async fn tc_037_a_fault_late_in_the_deletion_rolls_everything_back() {
    let fx = Fx::new().await;
    fx.given(8 * D).await;
    fx.db.execute(DEVICE_DELETE_FAULT).await;
    let before = (
        fx.db.rows_of("phone-1").await,
        burst_snapshot(&fx.db.path).await,
    );

    let failed = fx.delete("phone-1").await;

    assert_eq!(failed.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        (
            fx.db.rows_of("phone-1").await,
            burst_snapshot(&fx.db.path).await
        ),
        before
    );
}

/// TC-037
#[tokio::test]
async fn tc_037_a_device_enrolled_again_under_the_same_name_starts_with_no_bursts() {
    let fx = Fx::new().await;
    fx.given(8 * D).await;
    let deleted = fx.delete("phone-1").await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    fx.db.cli().enrol("phone-1", NAME, FP_A);

    let again = register(
        &fx.device,
        "phone-1",
        Some(FP_A),
        &burst_body("burst-a", 1_700_000_555_555, 41.0),
    )
    .await;

    assert!(is_status(&again, "burst-a", &[]), "{again:?}");
    let stored: Vec<(String, i64, f64)> = read_bursts(&fx.db.path, "phone-1")
        .await
        .into_iter()
        .map(|b| (b.id, b.ts, b.lat))
        .collect();
    assert_eq!(
        stored,
        vec![("burst-a".to_string(), 1_700_000_555_555, 41.0)]
    );
}

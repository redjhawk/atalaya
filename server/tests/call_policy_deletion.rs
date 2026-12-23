//! Deleting a device (#131 with #117) removes its call policy, its contact
//! photo and its `UPDATE_CALL_POLICY` commands, and nothing of another
//! device.

mod common;

use atalaya_server::retention::Clock;
use axum::Router;
use axum::http::StatusCode;
use common::*;

const DEFAULT: &str = r#"{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}"#;

/// `dev-a` (`FP_A`) and `dev-b` (`FP_B`), enrolled 30 days ago and seen 8
/// days ago, each with a photo, a policy and a pending
/// `UPDATE_CALL_POLICY`.
struct Fx {
    db: Db,
    now: i64,
}

impl Fx {
    async fn new() -> Self {
        let db = Db::migrated().await;
        let now = now_ms();
        let fx = Self { db, now };
        for (id, fingerprint, number) in [
            ("dev-a", FP_A, "+15555550101"),
            ("dev-b", FP_B, "+15555550102"),
        ] {
            fx.db
                .insert_device(id, NAME, Some(fingerprint), Some(now - 30 * D), None)
                .await;
            let synced = sync(
                &fx.device_api(),
                id,
                Some(fingerprint),
                &contacts_body(&[("Contacto Ejemplo", number)]),
            )
            .await;
            let changed =
                put_policy(&fx.panel(), id, &policy("EXPLICIT_LIST", &[number], "ES")).await;
            assert_eq!(
                (synced.status, changed.status),
                (StatusCode::OK, StatusCode::OK),
                "the photo and the policy are set"
            );
            fx.db.set_last_contact(id, Some(now - 8 * D)).await;
        }
        fx
    }

    fn device_api(&self) -> Router {
        self.db.device_router()
    }

    fn panel(&self) -> Router {
        self.db.panel_router_with_clock(Clock::manual(self.now))
    }
}

/// TC-034
#[tokio::test]
async fn tc_034_deleting_a_device_leaves_no_row_of_it() {
    let fx = Fx::new().await;

    let deleted = delete(&fx.panel(), "dev-a").await.status;

    assert_eq!(
        (deleted, fx.db.tables_with_rows_of("dev-a").await),
        (StatusCode::NO_CONTENT, Vec::<String>::new())
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_deleting_a_device_removes_its_policy_photo_and_commands() {
    let fx = Fx::new().await;

    delete(&fx.panel(), "dev-a").await;

    assert_eq!(
        (fx.db.contacts("dev-a").await, fx.db.commands("dev-a").await),
        (vec![], vec![])
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_the_other_device_keeps_its_policy_photo_and_commands() {
    let fx = Fx::new().await;
    let before = fx.db.rows_of("dev-b").await;

    delete(&fx.panel(), "dev-a").await;

    let policy_b = get_policy(&fx.device_api(), "dev-b", FP_B).await.json();
    assert_eq!(
        (fx.db.rows_of("dev-b").await == before, policy_b),
        (
            true,
            json(&policy("EXPLICIT_LIST", &["+15555550102"], "ES"))
        )
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_a_device_enrolled_again_starts_with_the_default_policy() {
    let fx = Fx::new().await;
    delete(&fx.panel(), "dev-a").await;

    fx.db
        .insert_device("dev-a2", NAME, Some(FP_A), Some(fx.now), None)
        .await;

    let read = get_policy(&fx.device_api(), "dev-a2", FP_A).await;
    assert_eq!((read.status, read.json()), (StatusCode::OK, json(DEFAULT)));
}

/// A fault injected in the test database: deleting the `devices` row
/// fails, after the rows of the other tables were deleted.
const DEVICE_DELETE_FAULT: &str = "CREATE TRIGGER fail_device_delete BEFORE DELETE ON devices \
     BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";

/// TC-034
#[tokio::test]
async fn tc_034_a_failed_deletion_keeps_the_policy_photo_and_commands() {
    let fx = Fx::new().await;
    fx.db.execute(DEVICE_DELETE_FAULT).await;
    let before = fx.db.rows_of("dev-a").await;

    delete(&fx.panel(), "dev-a").await;

    let tables: Vec<&str> = ["call_policies", "commands", "contacts"]
        .into_iter()
        .filter(|table| before.get(*table).is_none_or(Vec::is_empty))
        .collect();
    assert_eq!(
        (tables, fx.db.rows_of("dev-a").await == before),
        (vec![], true)
    );
}

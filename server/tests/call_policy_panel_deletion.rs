//! Deleting a device (#117) also removes the sync time and the ack times the
//! panel shows for the call policy (#135), and nothing of another device.

mod common;

use atalaya_server::retention::Clock;
use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const UPDATE: &str = "UPDATE_CALL_POLICY";

/// `dev-a` (`FP_A`) and `dev-b` (`FP_B`), enrolled 30 days ago, each with a
/// synced photo and an `UPDATE_CALL_POLICY` acked `ok`. `dev-a` was last
/// seen `seen_ago` before now.
struct Fx {
    db: Db,
    now: i64,
}

impl Fx {
    async fn new(seen_ago: i64) -> Self {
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
            let device = fx.device_api();
            let synced = sync(
                &device,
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
            for command in ids(&query(&device, id, fingerprint).await) {
                ack(&device, id, fingerprint, command, "ok").await;
            }
            assert_eq!(fx.db.commands_with(id, UPDATE, "ok").await.len(), 1);
        }
        fx.db.set_last_contact("dev-a", Some(now - seen_ago)).await;
        fx.db.set_last_contact("dev-b", Some(now - 8 * D)).await;
        fx
    }

    fn device_api(&self) -> Router {
        self.db.device_router()
    }

    fn panel(&self) -> Router {
        self.db.panel_router_with_clock(Clock::manual(self.now))
    }

    /// `(photo, call-state)` of `id` on the panel.
    async fn shown(&self, id: &str) -> (Value, Value) {
        (
            photo(&self.panel(), id).await.json(),
            call_state(&self.panel(), id).await.json(),
        )
    }
}

/// TC-032
#[tokio::test]
async fn tc_032_a_device_added_again_has_no_sync_time_and_no_ack() {
    let fx = Fx::new(8 * D).await;
    let deleted = delete(&fx.panel(), "dev-a").await.status;

    fx.db.cli().enrol("dev-a", NAME, FP_C);

    assert_eq!(
        (deleted, fx.shown("dev-a").await),
        (
            StatusCode::NO_CONTENT,
            (
                json(r#"{"synced_at":null,"contacts":[]}"#),
                json(r#"{"state":"NONE","last_ack":null}"#)
            )
        )
    );
}

/// TC-032
#[tokio::test]
async fn tc_032_another_device_keeps_its_sync_time_and_ack() {
    let fx = Fx::new(8 * D).await;
    let before = fx.shown("dev-b").await;

    delete(&fx.panel(), "dev-a").await;

    let after = fx.shown("dev-b").await;
    assert!(
        after == before && after.0["synced_at"].is_i64() && after.1["last_ack"]["at"].is_i64(),
        "{before:?} {after:?}"
    );
}

/// TC-033
#[tokio::test]
async fn tc_033_a_refused_deletion_keeps_the_sync_time_and_ack() {
    let fx = Fx::new(D).await;
    let before = fx.shown("dev-a").await;

    let refused = delete(&fx.panel(), "dev-a").await.status;

    let after = fx.shown("dev-a").await;
    assert_eq!(
        (
            refused,
            after.clone(),
            after.0["synced_at"].is_i64(),
            after.1["last_ack"]["status"].clone()
        ),
        (StatusCode::CONFLICT, before, true, json!("ok"))
    );
}

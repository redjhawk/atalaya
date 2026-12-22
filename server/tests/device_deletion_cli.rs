//! Deletion together with enrolment by the CLI and the running server
//! (#117): TC-011 over real listeners, TC-019, TC-030 and TC-031.

mod common;

use atalaya_server::retention::Clock;
use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::Value;

/// A migrated database whose devices are enrolled by the CLI.
struct Fx {
    db: Db,
}

impl Fx {
    async fn new() -> Self {
        Self {
            db: Db::migrated().await,
        }
    }

    fn panel(&self) -> Router {
        self.db.panel_router()
    }

    fn device_api(&self) -> Router {
        self.db.device_router()
    }

    async fn list(&self) -> Value {
        reply(&self.panel(), get("/devices", &[])).await.json()
    }

    /// Sends one fix and one sample, then moves the last contact 8 days
    /// back so that the device is deletable.
    async fn used_and_old(&self, id: &str, fingerprint: &str) {
        let body = batch(&[fix(&format!("{id}-fix"))], &[sample(&format!("{id}-s"))]);
        let sent = post(&self.device_api(), id, Some(fingerprint), &body).await;
        assert_eq!(sent.status, StatusCode::OK, "the batch is stored");
        seed_command(&self.db.path, 1, id, "ok", now_ms() - 2 * D).await;
        self.db.set_last_contact(id, Some(now_ms() - 8 * D)).await;
    }

    async fn delete(&self, id: &str) -> StatusCode {
        delete(&self.panel(), id).await.status
    }

    /// `dev-a` enrolled with `FP_A`, used, aged and deleted.
    async fn deleted_dev_a() -> Self {
        let fx = Self::new().await;
        fx.db.cli().enrol("dev-a", "Móvil A", FP_A);
        fx.used_and_old("dev-a", FP_A).await;
        assert_eq!(
            fx.delete("dev-a").await,
            StatusCode::NO_CONTENT,
            "dev-a is deleted"
        );
        fx
    }
}

/// The entry of `id` in a `GET /devices` body.
fn entry<'a>(list: &'a Value, id: &str) -> Option<&'a Value> {
    list["devices"]
        .as_array()?
        .iter()
        .find(|device| device["id"] == id)
}

// ---------------------------------------------------------------------------
// TC-011 over the real listeners
// ---------------------------------------------------------------------------

/// TC-011
#[tokio::test]
async fn tc_011_the_running_server_answers_delete_on_the_panel_port_only() {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);
    db.set_last_contact("dev-a", Some(now_ms() - 8 * D)).await;
    let server = RunningServer::start(&db.path).await;

    let on_device = status_line_over_tcp(
        server.device,
        "POST",
        "/devices/dev-a/delete",
        &[(HEADER, FP_A)],
        "",
    )
    .await;
    let on_panel =
        status_line_over_tcp(server.panel, "POST", "/devices/dev-a/delete", &[], "").await;
    server.stop().await;

    assert_eq!(
        (
            on_device.split_whitespace().nth(1),
            on_panel.split_whitespace().nth(1)
        ),
        (Some("404"), Some("204"))
    );
}

// ---------------------------------------------------------------------------
// TC-019: enrolling again after deleting
// ---------------------------------------------------------------------------

/// TC-019
#[tokio::test]
async fn tc_019_the_same_id_and_fingerprint_can_be_enrolled_again() {
    let fx = Fx::deleted_dev_a().await;

    let again = fx
        .db
        .cli()
        .run(&["device", "add", "dev-a", "Móvil A2", FP_A]);

    assert!(again.succeeded(), "{again:?}");
}

/// TC-019
#[tokio::test]
async fn tc_019_the_new_device_starts_without_contact_and_not_deletable() {
    let fx = Fx::deleted_dev_a().await;
    fx.db.cli().enrol("dev-a", "Móvil A2", FP_A);

    let list = fx.list().await;

    let shown = entry(&list, "dev-a").map(|device| {
        (
            device["name"].clone(),
            device["last_contact"].clone(),
            device["deletable"].clone(),
        )
    });
    assert_eq!(
        shown,
        Some((Value::from("Móvil A2"), Value::Null, Value::Bool(false))),
        "{list}"
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_the_new_device_has_no_fixes_sample_or_commands() {
    let fx = Fx::deleted_dev_a().await;
    fx.db.cli().enrol("dev-a", "Móvil A2", FP_A);
    let panel = fx.panel();

    let fixes = reply(&panel, get(&range_path("dev-a", 0, 4_000_000_000_000), &[]))
        .await
        .json();
    let sample = reply(&panel, get("/status/dev-a", &[])).await.json()["sample"].clone();
    let commands = query(&fx.device_api(), "dev-a", FP_A).await.json();

    assert_eq!(
        (fixes, sample, commands),
        (
            serde_json::json!({"fixes": []}),
            Value::Null,
            json(NO_COMMANDS)
        )
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_the_new_device_gets_the_moment_of_the_new_add() {
    let fx = Fx::deleted_dev_a().await;
    let t0 = now_ms();
    fx.db.cli().enrol("dev-a", "Móvil A2", FP_A);
    let t1 = now_ms();

    let at = |now: i64| {
        let panel = fx.db.panel_router_with_clock(Clock::manual(now));
        async move { deletable_in(&reply(&panel, get("/devices", &[])).await.json(), "dev-a") }
    };
    let (early, late) = (at(t0 + WEEK).await, at(t1 + WEEK + 1).await);

    assert_eq!((early, late), (Some(false), Some(true)));
}

/// TC-019
#[tokio::test]
async fn tc_019_the_old_fingerprint_is_accepted_for_the_new_device() {
    let fx = Fx::deleted_dev_a().await;
    fx.db.cli().enrol("dev-a", "Móvil A2", FP_A);

    let status = post_fix(&fx.device_api(), "dev-a", Some(FP_A), VALID).await;

    assert_eq!(status, StatusCode::OK);
}

/// TC-019
#[tokio::test]
async fn tc_019_after_a_second_deletion_the_id_takes_another_fingerprint() {
    let fx = Fx::deleted_dev_a().await;
    fx.db.cli().enrol("dev-a", "Móvil A2", FP_A);
    fx.db
        .set_last_contact("dev-a", Some(now_ms() - 8 * D))
        .await;
    assert_eq!(fx.delete("dev-a").await, StatusCode::NO_CONTENT);

    let again = fx
        .db
        .cli()
        .run(&["device", "add", "dev-a", "Móvil A3", FP_C]);

    assert!(again.succeeded(), "{again:?}");
}

/// TC-019
#[tokio::test]
async fn tc_019_the_fingerprint_of_a_deleted_device_can_enrol_another_id() {
    let fx = Fx::deleted_dev_a().await;

    let added = fx
        .db
        .cli()
        .run(&["device", "add", "dev-new", "Móvil nuevo", FP_A]);

    assert!(added.succeeded(), "{added:?}");
}

/// TC-019
#[tokio::test]
async fn tc_019_adding_an_existing_id_still_fails() {
    let fx = Fx::deleted_dev_a().await;
    fx.db.cli().enrol("dev-a", "Móvil A2", FP_A);

    let duplicate = fx
        .db
        .cli()
        .run(&["device", "add", "dev-a", "Móvil A3", FP_C]);

    assert!(duplicate.failed(), "{duplicate:?}");
}

// ---------------------------------------------------------------------------
// TC-030: feature path, a recent device is not deletable
// ---------------------------------------------------------------------------

/// TC-030
#[tokio::test]
async fn tc_030_a_recent_device_is_listed_and_kept_and_keeps_working() {
    let fx = Fx::new().await;
    fx.db.cli().enrol("dev-test", NAME, FP_A);
    let device = fx.device_api();

    let first_listing = deletable_in(&fx.list().await, "dev-test");
    let first_batch = post(
        &device,
        "dev-test",
        Some(FP_A),
        &batch(&[fix("fix-t1")], &[sample("s-t1")]),
    )
    .await
    .status;
    let deletion = fx.delete("dev-test").await;
    let list = fx.list().await;
    let second_listing = entry(&list, "dev-test")
        .map(|device| (device["deletable"].clone(), device["last_contact"].is_i64()));
    let status = reply(&fx.panel(), get("/status/dev-test", &[]))
        .await
        .json();
    let status_shown = (
        status["last_contact"].is_i64(),
        status["sample"]["ts"].is_i64(),
    );
    let second_batch = post(
        &device,
        "dev-test",
        Some(FP_A),
        &batch(&[fix("fix-t2")], &[]),
    )
    .await
    .status;

    assert_eq!(
        (
            first_listing,
            first_batch,
            deletion,
            second_listing,
            status_shown,
            second_batch
        ),
        (
            Some(false),
            StatusCode::OK,
            StatusCode::CONFLICT,
            Some((Value::Bool(false), true)),
            (true, true),
            StatusCode::OK
        )
    );
}

// ---------------------------------------------------------------------------
// TC-031: enrolment rules intact
// ---------------------------------------------------------------------------

/// TC-031
#[tokio::test]
async fn tc_031_no_device_api_route_enrols_or_changes_after_a_deletion() {
    let fx = Fx::new().await;
    fx.db.cli().enrol("dev-a", NAME, FP_A);
    fx.db.cli().enrol("dev-b", NAME, FP_B);
    fx.db
        .set_last_contact("dev-a", Some(now_ms() - 8 * D))
        .await;
    assert_eq!(fx.delete("dev-a").await, StatusCode::NO_CONTENT);
    let device = fx.device_api();
    let headers = [(HEADER, FP_B), ("content-type", "application/json")];
    let body = r#"{"id":"dev-a","name":"A","fingerprint":"dddd"}"#;

    let mut statuses = Vec::new();
    for (method, path) in [
        (Method::POST, "/devices"),
        (Method::PUT, "/devices/dev-a"),
        (Method::POST, "/devices/dev-a/fingerprint"),
        (Method::POST, "/devices/dev-b/fingerprint"),
        (Method::POST, "/enrol"),
        (Method::POST, "/devices/dev-b/delete"),
    ] {
        statuses.push(send(&device, request(method, path, &headers, body)).await.0);
    }

    assert_eq!(statuses, [StatusCode::NOT_FOUND; 6]);
}

/// TC-031
#[tokio::test]
async fn tc_031_the_other_device_keeps_its_fingerprint_and_add_is_the_way_back() {
    let fx = Fx::new().await;
    fx.db.cli().enrol("dev-a", NAME, FP_A);
    fx.db.cli().enrol("dev-b", NAME, FP_B);
    fx.db
        .set_last_contact("dev-a", Some(now_ms() - 8 * D))
        .await;
    fx.delete("dev-a").await;
    let device = fx.device_api();

    let before_add = post_fix(&device, "dev-a", Some(FP_A), VALID).await;
    fx.db.cli().enrol("dev-a", NAME, FP_A);
    let after_add = post_fix(&device, "dev-a", Some(FP_A), VALID).await;
    let other = post_fix(&device, "dev-b", Some(FP_B), VALID).await;

    assert_eq!(
        [before_add, after_add, other],
        [StatusCode::UNAUTHORIZED, StatusCode::OK, StatusCode::OK]
    );
}

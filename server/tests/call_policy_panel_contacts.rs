//! The contact photo on the panel (#135): `GET /contacts/{device}`, run in
//! process against one temporary database. The photo is sent through
//! `POST /contacts/{device}/sync` on the device API.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const ANA: (&str, &str) = ("Ana Ejemplo", "+15555550101");
const LUIS: (&str, &str) = ("Luis Ejemplo", "+15555550102");
const EVA: (&str, &str) = ("Eva Ejemplo", "+15555550103");
const NEVER: &str = r#"{"synced_at":null,"contacts":[]}"#;

/// `dev-a` (`FP_A`), `dev-b` (`FP_B`) and the revoked `dev-r`.
struct Fx {
    db: Db,
}

impl Fx {
    async fn new() -> Self {
        let db = Db::migrated().await;
        let now = now_ms();
        for (id, fingerprint) in [
            ("dev-a", Some(FP_A)),
            ("dev-b", Some(FP_B)),
            ("dev-r", None),
        ] {
            db.insert_device(id, NAME, fingerprint, Some(now), None)
                .await;
        }
        Self { db }
    }

    fn panel(&self) -> Router {
        self.db.panel_router()
    }

    async fn photo(&self, id: &str) -> Reply {
        photo(&self.panel(), id).await
    }

    /// Syncs `body` for `id` with `fingerprint`; returns the clock window.
    async fn sync(&self, id: &str, fingerprint: &str, body: &str) -> (i64, i64) {
        let t0 = now_ms();
        let stored = sync(&self.db.device_router(), id, Some(fingerprint), body).await;
        let t1 = now_ms();
        assert_eq!(stored.status, StatusCode::OK, "the photo is stored");
        (t0, t1)
    }
}

fn synced_at(body: &Value) -> i64 {
    body["synced_at"].as_i64().unwrap_or(-1)
}

/// TC-021
#[tokio::test]
async fn tc_021_a_device_that_never_synced_has_no_time_and_no_contacts() {
    let fx = Fx::new().await;

    let read = fx.photo("dev-a").await;

    assert_eq!((read.status, read.json()), (StatusCode::OK, json(NEVER)));
}

/// TC-021
#[tokio::test]
async fn tc_021_the_fingerprint_header_does_not_change_the_answer() {
    let fx = Fx::new().await;

    let read = reply(&fx.panel(), photo_request("dev-a", &[(HEADER, FP_A)])).await;

    assert_eq!((read.status, read.json()), (StatusCode::OK, json(NEVER)));
}

/// TC-021
#[tokio::test]
async fn tc_021_a_revoked_device_answers_200() {
    let fx = Fx::new().await;

    let read = fx.photo("dev-r").await;

    assert_eq!((read.status, read.json()), (StatusCode::OK, json(NEVER)));
}

/// TC-022
#[tokio::test]
async fn tc_022_the_photo_is_the_contacts_sent_in_order() {
    let fx = Fx::new().await;
    fx.sync("dev-a", FP_A, &contacts_body(&[ANA, LUIS])).await;

    let read = fx.photo("dev-a").await;

    assert_eq!(
        read.json()["contacts"],
        json!([
            {"name":"Ana Ejemplo","number":"+15555550101"},
            {"name":"Luis Ejemplo","number":"+15555550102"}
        ])
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_synced_at_is_the_time_of_the_sync() {
    let fx = Fx::new().await;
    let (t0, t1) = fx.sync("dev-a", FP_A, &contacts_body(&[ANA, LUIS])).await;

    let at = synced_at(&fx.photo("dev-a").await.json());

    assert!(t0 <= at && at <= t1, "{t0} <= {at} <= {t1}");
}

/// TC-022
#[tokio::test]
async fn tc_022_repeated_names_and_numbers_are_returned_as_sent() {
    let fx = Fx::new().await;
    let sent = [
        ANA,
        ("Ana Ejemplo", "+15555550102"),
        ("Otra", "+15555550101"),
        ANA,
    ];
    fx.sync("dev-a", FP_A, &contacts_body(&sent)).await;

    let read = fx.photo("dev-a").await;

    assert_eq!(
        read.json()["contacts"],
        json!([
            {"name":"Ana Ejemplo","number":"+15555550101"},
            {"name":"Ana Ejemplo","number":"+15555550102"},
            {"name":"Otra","number":"+15555550101"},
            {"name":"Ana Ejemplo","number":"+15555550101"}
        ])
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_a_later_sync_replaces_the_photo_and_its_time() {
    let fx = Fx::new().await;
    fx.sync("dev-a", FP_A, &contacts_body(&[ANA, LUIS])).await;
    let first = synced_at(&fx.photo("dev-a").await.json());
    until_past(first, 2).await;

    fx.sync("dev-a", FP_A, &contacts_body(&[EVA])).await;

    let read = fx.photo("dev-a").await.json();
    assert_eq!(
        (synced_at(&read) > first, read["contacts"].clone()),
        (
            true,
            json!([{"name":"Eva Ejemplo","number":"+15555550103"}])
        )
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_an_empty_first_sync_has_a_time_and_no_contacts() {
    let fx = Fx::new().await;
    let (t0, t1) = fx.sync("dev-a", FP_A, r#"{"contacts":[]}"#).await;

    let read = fx.photo("dev-a").await.json();

    let at = synced_at(&read);
    assert_eq!(
        (t0 <= at && at <= t1, read["contacts"].clone()),
        (true, json!([]))
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_an_empty_sync_after_a_photo_empties_it_and_moves_the_time() {
    let fx = Fx::new().await;
    fx.sync("dev-a", FP_A, &contacts_body(&[ANA, LUIS])).await;
    let first = synced_at(&fx.photo("dev-a").await.json());
    until_past(first, 2).await;

    fx.sync("dev-a", FP_A, r#"{"contacts":[]}"#).await;

    let read = fx.photo("dev-a").await.json();
    assert_eq!(
        (synced_at(&read) > first, read["contacts"].clone()),
        (true, json!([]))
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_rejected_syncs_leave_the_photo_and_its_time() {
    let fx = Fx::new().await;
    fx.sync("dev-a", FP_A, &contacts_body(&[ANA, LUIS])).await;
    let before = fx.photo("dev-a").await.json();
    until_past(synced_at(&before), 2).await;
    let device = fx.db.device_router();
    let many: Vec<(String, String)> = (0..5001)
        .map(|n| (format!("C{n}"), format!("+1555{n:07}")))
        .collect();
    let many: Vec<(&str, &str)> = many.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();

    let statuses = vec![
        sync(
            &device,
            "dev-a",
            Some(FP_A),
            &contacts_body(&[("Ana", "600 000 000")]),
        )
        .await
        .status,
        sync(
            &device,
            "dev-a",
            Some(FP_A),
            &contacts_body(&[(" ", "+15555550101")]),
        )
        .await
        .status,
        sync(&device, "dev-a", Some(FP_A), &contacts_body(&many))
            .await
            .status,
        sync(&device, "dev-a", Some(FP_A), "not json").await.status,
        sync(&device, "dev-a", None, &contacts_body(&[EVA]))
            .await
            .status,
    ];

    assert_eq!(
        (statuses, fx.photo("dev-a").await.json()),
        (
            vec![
                StatusCode::BAD_REQUEST,
                StatusCode::BAD_REQUEST,
                StatusCode::BAD_REQUEST,
                StatusCode::BAD_REQUEST,
                StatusCode::UNAUTHORIZED,
            ],
            before
        )
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_each_device_reads_only_its_own_photo() {
    let fx = Fx::new().await;
    fx.sync("dev-a", FP_A, &contacts_body(&[ANA])).await;
    fx.sync("dev-b", FP_B, &contacts_body(&[EVA])).await;

    let (a, b) = (
        fx.photo("dev-a").await.json(),
        fx.photo("dev-b").await.json(),
    );

    assert_eq!(
        (a["contacts"].clone(), b["contacts"].clone()),
        (
            json!([{"name":"Ana Ejemplo","number":"+15555550101"}]),
            json!([{"name":"Eva Ejemplo","number":"+15555550103"}])
        )
    );
}

/// TC-027
#[tokio::test]
async fn tc_027_an_unknown_device_answers_404() {
    let fx = Fx::new().await;

    assert_eq!(fx.photo("nope").await.status, StatusCode::NOT_FOUND);
}

/// TC-027
#[tokio::test]
async fn tc_027_a_closed_database_answers_503() {
    let fx = Fx::new().await;
    let panel = fx.panel();
    fx.db.pool.close().await;

    assert_eq!(
        photo(&panel, "dev-a").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

/// TC-028
#[tokio::test]
async fn tc_028_panel_reads_never_move_last_contact() {
    let fx = Fx::new().await;
    fx.sync("dev-a", FP_A, &contacts_body(&[ANA])).await;
    fx.db
        .set_last_contact("dev-a", Some(1_600_000_000_000))
        .await;
    let panel = fx.panel();

    for _ in 0..3 {
        photo(&panel, "dev-a").await;
        call_state(&panel, "dev-a").await;
        panel_policy(&panel, "dev-a").await;
    }

    assert_eq!(
        listed_last_contact(&panel, "dev-a").await,
        Some(1_600_000_000_000)
    );
}

/// TC-028
#[tokio::test]
async fn tc_028_a_rejected_sync_does_not_move_last_contact() {
    let fx = Fx::new().await;
    fx.db
        .set_last_contact("dev-a", Some(1_600_000_000_000))
        .await;
    let panel = fx.panel();

    let rejected = sync(
        &fx.db.device_router(),
        "dev-a",
        Some(FP_A),
        &contacts_body(&[("Ana", "600")]),
    )
    .await
    .status;

    assert_eq!(
        (rejected, listed_last_contact(&panel, "dev-a").await),
        (StatusCode::BAD_REQUEST, Some(1_600_000_000_000))
    );
}

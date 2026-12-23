//! Which listener answers the call policy panel routes (#135), and that the
//! panel never changes the contact photo. In process against one temporary
//! database.

mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;

const ANA: (&str, &str) = ("Ana Ejemplo", "+15555550101");
const LUIS: (&str, &str) = ("Luis Ejemplo", "+15555550102");

struct Fx {
    db: Db,
}

impl Fx {
    /// `dev-a` (`FP_A`) with a synced photo of Ana and Luis and a saved
    /// policy.
    async fn new() -> Self {
        let db = Db::migrated().await;
        db.insert_device("dev-a", NAME, Some(FP_A), Some(now_ms()), None)
            .await;
        let fx = Self { db };
        let stored = sync(
            &fx.device_api(),
            "dev-a",
            Some(FP_A),
            &contacts_body(&[ANA, LUIS]),
        )
        .await;
        assert_eq!(stored.status, StatusCode::OK, "the photo is stored");
        put_policy(
            &fx.panel(),
            "dev-a",
            &policy("EXPLICIT_LIST", &["+15555550101"], "ES"),
        )
        .await;
        fx
    }

    fn panel(&self) -> Router {
        self.db.panel_router()
    }

    fn device_api(&self) -> Router {
        self.db.device_router()
    }

    async fn photo(&self) -> Reply {
        photo(&self.panel(), "dev-a").await
    }
}

/// TC-029
#[tokio::test]
async fn tc_029_the_panel_routes_do_not_exist_on_the_device_api() {
    let fx = Fx::new().await;
    let device = fx.device_api();

    let mut leaked = Vec::new();
    for path in [
        "/call-policy/dev-a",
        "/policies/dev-a/call-state",
        "/contacts/dev-a",
    ] {
        for headers in [vec![], vec![(HEADER, FP_A)]] {
            let answered = reply(&device, get(path, &headers)).await;
            let text = answered.text();
            if answered.status != StatusCode::NOT_FOUND
                || text.contains("Ana Ejemplo")
                || text.contains("state")
                || text.contains("EXPLICIT_LIST")
            {
                leaked.push((path, answered.status, text));
            }
        }
    }

    assert_eq!(leaked, vec![]);
}

/// TC-030
#[tokio::test]
async fn tc_030_the_sync_route_does_not_exist_on_the_panel() {
    let fx = Fx::new().await;
    let before = fx.photo().await.body;

    let mut statuses = Vec::new();
    for fingerprint in [None, Some(FP_A)] {
        statuses.push(
            sync(
                &fx.panel(),
                "dev-a",
                fingerprint,
                &contacts_body(&[("Eva Ejemplo", "+15555550103")]),
            )
            .await
            .status,
        );
    }

    assert_eq!(
        (statuses, fx.photo().await.body),
        (vec![StatusCode::NOT_FOUND; 2], before)
    );
}

/// TC-030
#[tokio::test]
async fn tc_030_other_methods_on_the_photo_route_change_nothing() {
    let fx = Fx::new().await;
    let before = fx.photo().await.body;
    let body = contacts_body(&[("Eva Ejemplo", "+15555550103")]);

    let mut answered = Vec::new();
    for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        let status = send(
            &fx.panel(),
            request(
                method.clone(),
                "/contacts/dev-a",
                &[("content-type", "application/json")],
                &body,
            ),
        )
        .await
        .0;
        if status != StatusCode::NOT_FOUND && status != StatusCode::METHOD_NOT_ALLOWED {
            answered.push((method, status));
        }
    }

    assert_eq!((answered, fx.photo().await.body), (vec![], before));
}

/// TC-031
#[tokio::test]
async fn tc_031_saving_a_policy_leaves_the_photo_byte_identical() {
    let fx = Fx::new().await;
    let before = fx.photo().await;

    put_policy(
        &fx.panel(),
        "dev-a",
        &policy("EXPLICIT_LIST", &["+15555550102", "+15555550199"], "PT"),
    )
    .await;
    put_policy(&fx.panel(), "dev-a", &policy("ALL_CONTACTS", &[], "ES")).await;

    let after = fx.photo().await;
    assert_eq!((after.status, after.body), (StatusCode::OK, before.body));
}

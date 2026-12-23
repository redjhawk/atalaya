//! The call policy read on the panel (#135): `GET /policies/{device}/call` on
//! the panel listener, run in process against one temporary database.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::json;

const DEFAULT: &str = r#"{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}"#;
const N1: &str = "+15555550101";
const N2: &str = "+15555550102";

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

    async fn read(&self, id: &str) -> Reply {
        panel_policy(&self.panel(), id).await
    }

    async fn given(&self, id: &str, body: &str) {
        let changed = put_policy(&self.panel(), id, body).await;
        assert_eq!(changed.status, StatusCode::OK, "the policy is set");
    }
}

/// TC-001
#[tokio::test]
async fn tc_001_a_device_without_policy_reads_the_default() {
    let fx = Fx::new().await;

    let read = fx.read("dev-a").await;

    assert_eq!((read.status, read.json()), (StatusCode::OK, json(DEFAULT)));
}

/// TC-001
#[tokio::test]
async fn tc_001_the_fingerprint_header_does_not_change_the_answer() {
    let fx = Fx::new().await;

    let without = fx.read("dev-a").await;
    let with = reply(&fx.panel(), policy_get_request("dev-a", Some(FP_A))).await;

    assert_eq!(
        (with.status, with.body),
        (StatusCode::OK, without.body.clone())
    );
}

/// TC-001
#[tokio::test]
async fn tc_001_the_read_writes_nothing() {
    let fx = Fx::new().await;
    let before = fx.db.all_rows().await;

    let read = fx.read("dev-a").await.status;

    assert_eq!(
        (read, fx.db.all_rows().await == before),
        (StatusCode::OK, true)
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_a_saved_policy_is_read_back_exactly_in_order() {
    let fx = Fx::new().await;
    fx.given("dev-a", &policy("EXPLICIT_LIST", &[N2, N1], "PT"))
        .await;

    let read = fx.read("dev-a").await;

    assert_eq!(
        (read.status, read.json()),
        (
            StatusCode::OK,
            json!({"mode":"EXPLICIT_LIST","allowed_numbers":[N2, N1],"default_region":"PT"})
        )
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_repeated_reads_are_identical() {
    let fx = Fx::new().await;
    fx.given("dev-a", &policy("EXPLICIT_LIST", &[N2, N1], "PT"))
        .await;

    let first = fx.read("dev-a").await;
    let second = fx.read("dev-a").await;

    assert_eq!(first.body, second.body);
}

/// TC-003
#[tokio::test]
async fn tc_003_a_revoked_device_reads_its_stored_policy() {
    let fx = Fx::new().await;
    fx.given("dev-r", &policy("ALL_CONTACTS", &[N1], "FR"))
        .await;

    let read = fx.read("dev-r").await;

    assert_eq!(
        (read.status, read.json()),
        (
            StatusCode::OK,
            json!({"mode":"ALL_CONTACTS","allowed_numbers":[N1],"default_region":"FR"})
        )
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_each_device_reads_only_its_own_policy() {
    let fx = Fx::new().await;
    fx.given("dev-a", &policy("EXPLICIT_LIST", &[N1], "ES"))
        .await;
    fx.given("dev-b", &policy("ALL_CONTACTS", &[], "FR")).await;

    let (a, b) = (fx.read("dev-a").await, fx.read("dev-b").await);

    assert_eq!(
        (a.json(), b.json(), b.text().contains(N1)),
        (
            json!({"mode":"EXPLICIT_LIST","allowed_numbers":[N1],"default_region":"ES"}),
            json!({"mode":"ALL_CONTACTS","allowed_numbers":[],"default_region":"FR"}),
            false
        )
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_an_unknown_device_answers_404() {
    let fx = Fx::new().await;

    assert_eq!(fx.read("nope").await.status, StatusCode::NOT_FOUND);
}

/// TC-005
#[tokio::test]
async fn tc_005_a_closed_database_answers_503() {
    let fx = Fx::new().await;
    let panel = fx.panel();
    fx.db.pool.close().await;

    let read = panel_policy(&panel, "dev-a").await.status;

    assert_eq!(read, StatusCode::SERVICE_UNAVAILABLE);
}

/// TC-006
#[tokio::test]
async fn tc_006_put_on_the_device_api_is_refused_and_changes_nothing() {
    let fx = Fx::new().await;
    fx.given("dev-a", &policy("EXPLICIT_LIST", &[N1], "ES"))
        .await;
    let commands = fx.db.commands("dev-a").await;
    let device = fx.db.device_router();

    let mut statuses = Vec::new();
    for headers in [vec![], vec![(HEADER, FP_A)]] {
        let answered = reply(
            &device,
            policy_put_request("dev-a", &headers, &policy("OFF", &[], "PT")),
        )
        .await;
        statuses.push(matches!(
            answered.status,
            StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
        ));
    }

    assert_eq!(
        (
            statuses,
            fx.read("dev-a").await.json(),
            fx.db.commands("dev-a").await
        ),
        (
            vec![true, true],
            json!({"mode":"EXPLICIT_LIST","allowed_numbers":[N1],"default_region":"ES"}),
            commands
        )
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_get_on_the_device_api_keeps_working_for_the_owner() {
    let fx = Fx::new().await;

    let read = get_policy(&fx.db.device_router(), "dev-a", FP_A).await;

    assert_eq!((read.status, read.json()), (StatusCode::OK, json(DEFAULT)));
}

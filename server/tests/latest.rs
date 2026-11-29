//! `GET /locations/{device}/latest` on the panel: the fix the server received
//! last for the device, which the map page checks while it waits for the new
//! fix (TC-046 to TC-050 exercise it through the page).

mod common;

use axum::http::{StatusCode, header};
use common::*;

const LATEST: &str = "/locations/dev-a/latest";

async fn with_dev_a() -> Db {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);
    db
}

/// TC-046
#[tokio::test]
async fn tc_046_latest_returns_the_fix_received_last_with_its_reception_time() {
    let db = with_dev_a().await;
    let device = db.device_router();
    assert_eq!(
        post_fix(&device, "dev-a", Some(FP_A), VALID_2).await,
        StatusCode::OK
    );
    let t0 = now_ms();
    assert_eq!(
        post_fix(&device, "dev-a", Some(FP_A), VALID).await,
        StatusCode::OK
    );
    let t1 = now_ms();

    let reply = reply(&db.panel_router(), get(LATEST, &[])).await;

    let mut body = reply.json();
    let received_at = body
        .get_mut("fix")
        .and_then(|fix| fix.get_mut("received_at"))
        .map(serde_json::Value::take);
    let in_window = received_at
        .and_then(|at| at.as_i64())
        .is_some_and(|at| (t0..=t1).contains(&at));
    assert_eq!(
        (reply.status, body, in_window),
        (
            StatusCode::OK,
            json(
                r#"{"fix":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused","received_at":null}}"#
            ),
            true
        )
    );
}

/// TC-046
#[tokio::test]
async fn tc_046_latest_is_null_for_a_device_without_fixes() {
    let db = with_dev_a().await;

    let reply = reply(&db.panel_router(), get(LATEST, &[])).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json(r#"{"fix":null}"#))
    );
}

/// TC-046
#[tokio::test]
async fn tc_046_latest_is_never_cached() {
    let db = with_dev_a().await;

    let response = tower::ServiceExt::oneshot(db.panel_router(), get(LATEST, &[]))
        .await
        .unwrap();

    assert_eq!(
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .map(|value| value.to_str().unwrap_or_default().to_string()),
        Some("no-store".to_string())
    );
}

/// TC-046
#[tokio::test]
async fn tc_046_latest_of_an_unknown_device_is_404() {
    let db = with_dev_a().await;

    let reply = reply(&db.panel_router(), get("/locations/nobody/latest", &[])).await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

/// TC-050
#[tokio::test]
async fn tc_050_latest_answers_503_when_the_database_is_unavailable() {
    let db = with_dev_a().await;
    db.pool.close().await;

    let reply = reply(&db.panel_router(), get(LATEST, &[])).await;

    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}

/// TC-046
#[tokio::test]
async fn tc_046_latest_does_not_exist_on_the_device_api() {
    let db = with_dev_a().await;
    let device = db.device_router();
    assert_eq!(
        post_fix(&device, "dev-a", Some(FP_A), VALID).await,
        StatusCode::OK
    );

    let reply = reply(&device, get(LATEST, &[(HEADER, FP_A)])).await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

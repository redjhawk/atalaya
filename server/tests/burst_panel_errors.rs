//! Devices and errors of the burst panel routes (#267, server part of
//! #156): unknown device, revoked device, database failure, deletion and
//! enrolment again. TC-018 to TC-021, and the contract examples TC-041 and
//! TC-042.

mod common;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::burst_panel::*;
use common::*;

/// TC-018
#[tokio::test]
async fn tc_018_an_unknown_device_is_404_on_the_list_and_on_a_file() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let list = fx.list("dev-unknown").await.status;
    let file = fx.file("dev-unknown", B1, "front_photo").await.status;

    assert_eq!((list, file), (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND));
}

/// TC-019
#[tokio::test]
async fn tc_019_a_revoked_device_lists_the_same_bursts_as_before() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    let before = fx.list(DEV).await;
    fx.db.cli().revoke(DEV);

    let after = fx.list(DEV).await;

    assert_eq!(
        (after.status, after.json()),
        (StatusCode::OK, before.json())
    );
}

/// TC-019
#[tokio::test]
async fn tc_019_a_revoked_device_serves_the_same_bytes_as_before() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    fx.db.cli().revoke(DEV);

    let answer = fx.file(DEV, B1, "front_photo").await;

    assert_eq!(
        (answer.status, answer.body),
        (StatusCode::OK, FRONT.to_vec())
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_the_list_is_503_when_the_database_fails() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    fx.db.pool.close().await;

    let answer = fx.list(DEV).await;

    assert_eq!(
        (answer.status, answer.text()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database unavailable\n".to_string()
        )
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_a_file_is_503_when_the_database_fails() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    fx.db.pool.close().await;

    let answer = fx.file(DEV, B1, "front_photo").await;

    assert_eq!(
        (answer.status, answer.text()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database unavailable\n".to_string()
        )
    );
}

/// `dev-example` with B1 and its files, deleted through the panel 8 days
/// after its last contact and enrolled again; also `dev-other` with a burst.
async fn deleted_and_enrolled_again() -> PanelFx {
    let fx = PanelFx::at(Clock::manual(now_ms() + 8 * D)).await;
    fx.b1().await;
    fx.register(OTHER, B1, 1_700_000_000_000).await;
    fx.upload(OTHER, B1, "front_photo", b"OTHER-FRONT").await;
    let deleted = delete(&fx.panel, DEV).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{deleted:?}");
    fx.db.cli().enrol(DEV, NAME, FP_A);
    fx
}

/// TC-021
#[tokio::test]
async fn tc_021_a_device_deleted_and_added_again_lists_no_burst() {
    let fx = deleted_and_enrolled_again().await;

    let listed = fx.list(DEV).await;

    assert_eq!(
        (listed.status, listed.text()),
        (StatusCode::OK, r#"{"bursts":[]}"#.to_string())
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_a_device_deleted_and_added_again_serves_no_old_file() {
    let fx = deleted_and_enrolled_again().await;

    let answer = fx.file(DEV, B1, "front_photo").await;

    assert_eq!(answer.status, StatusCode::NOT_FOUND);
}

/// TC-021
#[tokio::test]
async fn tc_021_the_other_device_keeps_its_bursts_and_files() {
    let fx = deleted_and_enrolled_again().await;

    let listed = burst_ids(&fx.list(OTHER).await);
    let file = fx.file(OTHER, B1, "front_photo").await;

    assert_eq!(
        (listed, file.status, file.text()),
        (
            vec![B1.to_string()],
            StatusCode::OK,
            "OTHER-FRONT".to_string()
        )
    );
}

// ---------------------------------------------------------------------------
// Contract examples
// ---------------------------------------------------------------------------

/// TC-041
#[tokio::test]
async fn tc_041_an_unknown_device_list_is_the_standard_device_not_found_text() {
    let fx = PanelFx::new().await;

    let answer = fx.list("dev-unknown").await;

    assert_eq!(
        (answer.status, answer.text()),
        (StatusCode::NOT_FOUND, "device not found\n".to_string())
    );
}

/// TC-041
#[tokio::test]
async fn tc_041_the_list_404_is_the_message_of_the_other_panel_routes() {
    let fx = PanelFx::new().await;
    let other_route = reply(&fx.panel, get("/anti-theft/dev-unknown", &[])).await;

    let answer = fx.list("dev-unknown").await;

    assert_eq!(
        (answer.status, answer.text()),
        (other_route.status, other_route.text())
    );
}

/// TC-041
#[tokio::test]
async fn tc_041_a_malformed_path_device_is_404_with_a_text_body() {
    let fx = PanelFx::new().await;

    let answer = reply(&fx.panel, get("/anti-theft/%FF/bursts", &[])).await;

    assert_eq!(
        (answer.status, answer.text().ends_with('\n')),
        (StatusCode::NOT_FOUND, true)
    );
}

/// TC-042
#[tokio::test]
async fn tc_042_both_routes_answer_the_standard_database_unavailable_text() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    fx.db.pool.close().await;

    let list = fx.list(DEV).await;
    let file = fx.file(DEV, B1, "audio").await;

    assert_eq!(
        vec![(list.status, list.text()), (file.status, file.text())],
        vec![
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "database unavailable\n".to_string()
            );
            2
        ]
    );
}

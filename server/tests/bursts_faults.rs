//! Storage failures on the burst routes (#155): TC-038 to TC-040. Faults are
//! SQLite triggers injected in the test database and dropped before the
//! repeat.

mod common;

use axum::http::StatusCode;
use common::bursts::*;

/// TC-038
#[tokio::test]
async fn tc_038_a_failed_burst_insert_answers_503_and_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.set_last_contact("phone-1", 1_000).await;
    fx.db.execute(BURST_FAULT).await;

    let failed = fx.register_1(REGISTER).await;

    assert_eq!(failed.status, StatusCode::SERVICE_UNAVAILABLE, "{failed:?}");
    assert_eq!(
        (
            count_bursts(&fx.db.path).await,
            fx.last_contact("phone-1").await
        ),
        (0, Some(1_000))
    );
}

/// TC-038
#[tokio::test]
async fn tc_038_the_registration_repeated_after_the_fault_succeeds() {
    let fx = BurstFx::new().await;
    fx.db.execute(BURST_FAULT).await;
    fx.register_1(REGISTER).await;
    fx.db.execute(REMOVE_BURST_FAULT).await;

    let repeated = fx.register_1(REGISTER).await;

    assert!(is_status(&repeated, BURST, &[]), "{repeated:?}");
    assert_eq!(fx.bursts("phone-1").await.len(), 1);
}

/// TC-039
#[tokio::test]
async fn tc_039_a_failed_file_insert_answers_503_and_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.set_last_contact("phone-1", 1_000).await;
    fx.db.execute(FILE_FAULT).await;

    let failed = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    assert_eq!(failed.status, StatusCode::SERVICE_UNAVAILABLE, "{failed:?}");
    assert_eq!(
        (
            fx.files("phone-1", BURST).await,
            fx.last_contact("phone-1").await
        ),
        (vec![], Some(1_000))
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_the_upload_repeated_after_the_fault_stores_the_bytes() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.db.execute(FILE_FAULT).await;
    fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    fx.db.execute(REMOVE_FILE_FAULT).await;

    let repeated = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    assert!(
        is_status(&repeated, BURST, &["front_photo"]),
        "{repeated:?}"
    );
    assert_eq!(
        fx.files("phone-1", BURST).await,
        vec![("front_photo".to_string(), b"front-bytes-1".to_vec())]
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_a_fault_on_a_second_file_leaves_the_first_intact() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    let first = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    assert_eq!(first.status, StatusCode::OK, "{first:?}");
    fx.db.execute(FILE_FAULT).await;

    let failed = fx.upload_1(BURST, "back_photo", b"back-bytes-2").await;

    assert_eq!(failed.status, StatusCode::SERVICE_UNAVAILABLE, "{failed:?}");
    assert_eq!(
        fx.files("phone-1", BURST).await,
        vec![("front_photo".to_string(), b"front-bytes-1".to_vec())]
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_a_failure_after_the_insert_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.db.execute(CONTACT_FAULT).await;

    let failed = fx.register_1(REGISTER).await;

    assert_eq!(
        (failed.status, count_bursts(&fx.db.path).await),
        (StatusCode::SERVICE_UNAVAILABLE, 0)
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_the_registration_repeated_after_the_fault_succeeds() {
    let fx = BurstFx::new().await;
    fx.db.execute(CONTACT_FAULT).await;
    fx.register_1(REGISTER).await;
    fx.db.execute(REMOVE_CONTACT_FAULT).await;

    let repeated = fx.register_1(REGISTER).await;

    assert!(is_status(&repeated, BURST, &[]), "{repeated:?}");
    assert_eq!(count_bursts(&fx.db.path).await, 1);
}

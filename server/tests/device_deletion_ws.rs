//! TC-016 (#117): deleting a device closes its open command connection, and
//! only its own. Both routers share one registry (`routers`), as in
//! `Server::run`; the panel reads the system clock, so the ages are seeded
//! from the wall clock.

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::*;

/// `device-ejemplo` (`FP_A`) seen 8 days ago, `device-otro` (`FP_B`) seen
/// 1 day ago.
async fn given() -> Setup {
    let setup = Setup::with_devices().await;
    let now = now_ms();
    setup.db.set_last_contact(EJEMPLO, Some(now - 8 * D)).await;
    setup.db.set_last_contact(OTRO, Some(now - D)).await;
    setup
}

/// TC-016
#[tokio::test]
async fn tc_016_the_connection_of_the_deleted_device_is_closed_within_2_s() {
    let setup = given().await;
    let mut deleted = setup.connect(EJEMPLO, FP_A).await;

    let status = delete(&setup.routers.panel, EJEMPLO).await.status;

    assert_eq!(
        (status, deleted.wait_closed(Duration::from_secs(2)).await),
        (StatusCode::NO_CONTENT, true)
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_the_connection_of_another_device_stays_open() {
    let setup = given().await;
    let _deleted = setup.connect(EJEMPLO, FP_A).await;
    let mut other = setup.connect(OTRO, FP_B).await;

    delete(&setup.routers.panel, EJEMPLO).await;

    assert!(setup.still_open(&mut other, OTRO).await);
}

/// TC-016
#[tokio::test]
async fn tc_016_without_an_open_connection_the_deletion_is_204() {
    let setup = given().await;

    let status = delete(&setup.routers.panel, EJEMPLO).await.status;

    assert_eq!(status, StatusCode::NO_CONTENT);
}

/// TC-016
#[tokio::test]
async fn tc_016_a_refused_deletion_leaves_the_connection_open() {
    let setup = given().await;
    let mut other = setup.connect(OTRO, FP_B).await;

    let status = delete(&setup.routers.panel, OTRO).await.status;

    assert_eq!(
        (status, setup.still_open(&mut other, OTRO).await),
        (StatusCode::CONFLICT, true)
    );
}

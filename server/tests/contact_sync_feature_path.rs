//! TC-035 (#131): the feature path "El device envía su agenda", in process.

mod common;

use axum::http::StatusCode;
use common::*;

/// TC-035
#[tokio::test]
async fn tc_035_the_device_sends_its_contacts() {
    let db = Db::migrated().await;
    db.insert_device("dev-a", NAME, Some(FP_A), Some(now_ms()), None)
        .await;
    let device = db.device_router();

    let two = sync(
        &device,
        "dev-a",
        Some(FP_A),
        &contacts_body(&[
            ("Ana Ejemplo", "+15555550101"),
            ("Luis Ejemplo", "+15555550102"),
        ]),
    )
    .await;
    let one = sync(
        &device,
        "dev-a",
        Some(FP_A),
        &contacts_body(&[("Eva Ejemplo", "+15555550103")]),
    )
    .await;
    let bad = sync(
        &device,
        "dev-a",
        Some(FP_A),
        &contacts_body(&[("Eva Ejemplo", "600 000 000")]),
    )
    .await;

    assert_eq!(
        (
            two.is_ack(r#"{"contacts":2}"#),
            one.is_ack(r#"{"contacts":1}"#),
            bad.status
        ),
        (true, true, StatusCode::BAD_REQUEST)
    );
}

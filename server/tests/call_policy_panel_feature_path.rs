//! TC-066 (#135): the feature path over HTTP, from the defaults to an
//! applied policy and a new pending change, through both routers.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const UPDATE: &str = "UPDATE_CALL_POLICY";

/// TC-066
#[tokio::test]
async fn tc_066_the_operator_sees_policy_photo_and_state_along_the_path() {
    let db = Db::migrated().await;
    db.insert_device("dev-a", NAME, Some(FP_A), Some(now_ms()), None)
        .await;
    let (device, panel) = (db.device_router(), db.panel_router());
    let mut steps: Vec<(u8, bool)> = Vec::new();

    steps.push((
        1,
        panel_policy(&panel, "dev-a").await.json()
            == json(r#"{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}"#)
            && call_state(&panel, "dev-a").await.json()
                == json(r#"{"state":"NONE","last_ack":null}"#)
            && photo(&panel, "dev-a").await.json() == json(r#"{"synced_at":null,"contacts":[]}"#),
    ));

    let synced = sync(
        &device,
        "dev-a",
        Some(FP_A),
        &contacts_body(&[
            ("Ana Ejemplo", "+15555550101"),
            ("Luis Ejemplo", "+15555550102"),
        ]),
    )
    .await;
    let photo_after_sync = photo(&panel, "dev-a").await;
    steps.push((
        2,
        synced.is_ack(r#"{"contacts":2}"#)
            && photo_after_sync.json()["synced_at"].is_i64()
            && photo_after_sync.json()["contacts"]
                == json!([
                    {"name":"Ana Ejemplo","number":"+15555550101"},
                    {"name":"Luis Ejemplo","number":"+15555550102"}
                ]),
    ));

    let explicit = policy("EXPLICIT_LIST", &["+15555550101", "+15555550199"], "ES");
    let saved = put_policy(&panel, "dev-a", &explicit).await;
    steps.push((
        3,
        saved.status == StatusCode::OK
            && panel_policy(&panel, "dev-a").await.json() == json(&explicit),
    ));

    steps.push((
        4,
        call_state(&panel, "dev-a").await.json() == json(r#"{"state":"PENDING","last_ack":null}"#),
    ));

    let delivered = query(&device, "dev-a", FP_A).await.json();
    let command: Value = delivered["commands"][0].clone();
    steps.push((5, command["type"] == UPDATE && command["status"] == "sent"));

    steps.push((
        6,
        call_state(&panel, "dev-a").await.json() == json(r#"{"state":"PENDING","last_ack":null}"#),
    ));

    let t0 = now_ms();
    let acked = ack(
        &device,
        "dev-a",
        FP_A,
        command["id"].as_i64().unwrap_or_default(),
        "ok",
    )
    .await;
    let t1 = now_ms();
    let applied = call_state(&panel, "dev-a").await.json();
    let at = applied["last_ack"]["at"].as_i64().unwrap_or(-1);
    steps.push((
        7,
        acked.status == StatusCode::OK
            && applied["state"] == "APPLIED"
            && applied["last_ack"]["status"] == "ok"
            && t0 <= at
            && at <= t1,
    ));

    steps.push((
        8,
        photo(&panel, "dev-a").await.body == photo_after_sync.body,
    ));

    let saved = put_policy(&panel, "dev-a", &policy("ALL_CONTACTS", &[], "ES")).await;
    let pending = call_state(&panel, "dev-a").await.json();
    steps.push((
        9,
        saved.status == StatusCode::OK
            && pending["state"] == "PENDING"
            && pending["last_ack"] == applied["last_ack"],
    ));

    let failed: Vec<u8> = steps
        .into_iter()
        .filter(|(_, ok)| !ok)
        .map(|(step, _)| step)
        .collect();
    assert_eq!(failed, Vec::<u8>::new());
}

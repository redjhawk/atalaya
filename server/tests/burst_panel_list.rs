//! `GET /anti-theft/{device}/bursts` on the panel (#267, server part of
//! #156): fields, file order, burst order, empty list, partial bursts, one
//! device only, no caching, headers and the fingerprint header ignored.
//! TC-001 to TC-010, and the contract examples TC-039, TC-040 and TC-046.

mod common;

use axum::http::{Method, StatusCode};
use common::burst_panel::*;
use common::*;
use serde_json::{Value, json};

/// The sorted keys of a JSON object; empty when it is not one.
fn keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

/// TC-001
#[tokio::test]
async fn tc_001_a_burst_lists_exactly_its_id_times_fix_and_files() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let listed = fx.list(DEV).await;

    assert_eq!(
        (listed.status, listed.json()),
        (
            StatusCode::OK,
            json!({"bursts":[{
                "id":"burst-0001","ts":1700000000000_i64,"received_at":1700000001000_i64,
                "fix":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000_i64,"prov":"gps"},
                "files":["front_photo","back_photo","audio"]
            }]})
        )
    );
}

/// TC-001
#[tokio::test]
async fn tc_001_a_burst_and_its_fix_have_no_other_key() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let body = fx.list(DEV).await.json();

    assert_eq!(
        (
            keys(&body),
            keys(&body["bursts"][0]),
            keys(&body["bursts"][0]["fix"])
        ),
        (
            vec!["bursts".to_string()],
            ["files", "fix", "id", "received_at", "ts"]
                .map(String::from)
                .to_vec(),
            ["acc", "lat", "lon", "prov", "ts"]
                .map(String::from)
                .to_vec()
        )
    );
}

/// TC-001
#[tokio::test]
async fn tc_001_the_list_carries_no_file_bytes() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let text = fx.list(DEV).await.text();

    assert!(
        !text.contains("FRONT-FILLER")
            && !text.contains("BACK-FILLER")
            && !text.contains("AUDIO-FILLER"),
        "{text}"
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_files_follow_the_fixed_order_not_the_upload_order() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B1, 1_700_000_000_000).await;
    fx.upload(DEV, B1, "audio", AUDIO).await;
    fx.upload(DEV, B1, "front_photo", FRONT).await;

    let listed = fx.list(DEV).await;

    assert_eq!(
        files_in(&listed, B1),
        Some(vec!["front_photo".to_string(), "audio".to_string()])
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_a_repeated_upload_does_not_repeat_the_file() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B1, 1_700_000_000_000).await;
    fx.upload(DEV, B1, "audio", AUDIO).await;
    fx.upload(DEV, B1, "front_photo", FRONT).await;
    fx.upload(DEV, B1, "front_photo", b"SECOND").await;

    let listed = fx.list(DEV).await;

    assert_eq!(
        files_in(&listed, B1),
        Some(vec!["front_photo".to_string(), "audio".to_string()])
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_bursts_are_newest_first_with_ties_on_ts_by_reception() {
    let fx = PanelFx::new().await;
    fx.b1_to_b4().await;

    let listed = fx.list(DEV).await;

    assert_eq!(
        burst_ids(&listed),
        vec!["burst-0003", "burst-0004", "burst-0002", "burst-0001"]
    );
}

/// TC-004
#[tokio::test]
async fn tc_004_equal_ts_and_reception_are_ordered_by_id_descending() {
    let fx = PanelFx::new().await;
    fx.register_at(DEV, "burst-0005", 1_700_000_000_000, 1_700_000_001_000)
        .await;
    fx.register_at(DEV, "burst-0006", 1_700_000_000_000, 1_700_000_001_000)
        .await;

    let listed = fx.list(DEV).await;

    assert_eq!(burst_ids(&listed), vec!["burst-0006", "burst-0005"]);
}

/// TC-005
#[tokio::test]
async fn tc_005_a_device_with_no_bursts_lists_an_empty_array() {
    let fx = PanelFx::new().await;

    let listed = fx.list(DEV).await;

    assert_eq!(
        (listed.status, listed.text()),
        (StatusCode::OK, r#"{"bursts":[]}"#.to_string())
    );
}

/// The `files` of B1, B2 and B3 as listed now.
async fn three_files(fx: &PanelFx) -> Vec<Option<Vec<String>>> {
    let listed = fx.list(DEV).await;
    vec![
        files_in(&listed, B1),
        files_in(&listed, B2),
        files_in(&listed, B3),
    ]
}

fn complete_partial_empty() -> Vec<Option<Vec<String>>> {
    vec![
        Some(
            ["front_photo", "back_photo", "audio"]
                .map(String::from)
                .to_vec(),
        ),
        Some(vec!["back_photo".to_string()]),
        Some(vec![]),
    ]
}

/// TC-006
#[tokio::test]
async fn tc_006_complete_partial_and_empty_bursts_are_listed_with_the_mode_inactive() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    fx.register(DEV, B2, 1_700_000_100_000).await;
    fx.upload(DEV, B2, "back_photo", BACK).await;
    fx.register(DEV, B3, 1_700_000_200_000).await;

    assert_eq!(three_files(&fx).await, complete_partial_empty());
}

/// TC-006
#[tokio::test]
async fn tc_006_complete_partial_and_empty_bursts_are_listed_with_the_mode_active() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    fx.register(DEV, B2, 1_700_000_100_000).await;
    fx.upload(DEV, B2, "back_photo", BACK).await;
    fx.register(DEV, B3, 1_700_000_200_000).await;
    let activated = reply(
        &fx.panel,
        request(Method::POST, "/anti-theft/dev-example/activate", &[], ""),
    )
    .await;
    assert_eq!(activated.status, StatusCode::CREATED, "{activated:?}");

    assert_eq!(three_files(&fx).await, complete_partial_empty());
}

/// TC-007
#[tokio::test]
async fn tc_007_each_device_lists_only_its_own_bursts() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B1, 1_700_000_000_000).await;
    fx.register(OTHER, B1, 1_700_000_500_000).await;
    fx.register(OTHER, "burst-0009", 1_700_000_400_000).await;

    let example = fx.list(DEV).await.json();
    let other = fx.list(OTHER).await.json();

    let pairs = |body: &Value| -> Vec<(String, i64)> {
        body["bursts"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .map(|b| {
                (
                    b["id"].as_str().unwrap_or_default().to_string(),
                    b["ts"].as_i64().unwrap_or_default(),
                )
            })
            .collect()
    };
    assert_eq!(
        (pairs(&example), pairs(&other)),
        (
            vec![("burst-0001".to_string(), 1_700_000_000_000)],
            vec![
                ("burst-0001".to_string(), 1_700_000_500_000),
                ("burst-0009".to_string(), 1_700_000_400_000)
            ]
        )
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_a_burst_and_a_file_stored_later_appear_on_the_next_request() {
    let fx = PanelFx::new().await;
    let first = fx.list(DEV).await.text();
    fx.register(DEV, B1, 1_700_000_000_000).await;
    let second = files_in(&fx.list(DEV).await, B1);
    fx.upload(DEV, B1, "front_photo", FRONT).await;
    let third = files_in(&fx.list(DEV).await, B1);

    assert_eq!(
        (first, second, third),
        (
            r#"{"bursts":[]}"#.to_string(),
            Some(vec![]),
            Some(vec!["front_photo".to_string()])
        )
    );
}

/// `(status, Content-Type, Cache-Control)` of a list answer.
fn list_headers(reply: &Reply) -> (StatusCode, Option<String>, Option<String>) {
    (
        reply.status,
        reply.content_type.clone(),
        reply.header("cache-control"),
    )
}

fn json_no_store() -> (StatusCode, Option<String>, Option<String>) {
    (
        StatusCode::OK,
        Some("application/json".to_string()),
        Some("no-store".to_string()),
    )
}

/// TC-009
#[tokio::test]
async fn tc_009_a_list_with_bursts_is_json_and_no_store() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    assert_eq!(list_headers(&fx.list(DEV).await), json_no_store());
}

/// TC-009
#[tokio::test]
async fn tc_009_an_empty_list_is_json_and_no_store() {
    let fx = PanelFx::new().await;

    assert_eq!(list_headers(&fx.list(DEV).await), json_no_store());
}

/// TC-010
#[tokio::test]
async fn tc_010_the_fingerprint_header_changes_nothing_in_the_answer() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let answers = [
        fx.list_with(DEV, &[(HEADER, FP_A)]).await,
        fx.list_with(DEV, &[(HEADER, FP_B)]).await,
        fx.list_with(DEV, &[]).await,
        fx.list_with(DEV, &[]).await,
    ];
    let seen: Vec<(StatusCode, String)> = answers.iter().map(|a| (a.status, a.text())).collect();

    assert_eq!(
        seen.iter().map(|(status, _)| *status).collect::<Vec<_>>(),
        vec![StatusCode::OK; 4]
    );
    assert!(seen.iter().all(|answer| answer == &seen[0]), "{seen:?}");
}

/// TC-010
#[tokio::test]
async fn tc_010_listing_changes_no_stored_row() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    let before = fx.db.all_rows().await;

    fx.list_with(DEV, &[(HEADER, FP_A)]).await;
    fx.list_with(DEV, &[(HEADER, FP_B)]).await;
    fx.list(DEV).await;

    assert_eq!(fx.db.all_rows().await, before);
}

// ---------------------------------------------------------------------------
// Contract examples
// ---------------------------------------------------------------------------

/// TC-039
#[tokio::test]
async fn tc_039_the_list_answers_the_contract_example() {
    let fx = PanelFx::new().await;
    fx.register_with_fix(
        DEV,
        B2,
        1_767_225_600_000,
        json!({"lat":40.41680,"lon":-3.70380,"acc":12.5,"ts":1767225599000_i64,"prov":"gps"}),
    )
    .await;
    fx.received_at(DEV, B2, 1_767_225_601_000).await;
    fx.upload(DEV, B2, "front_photo", FRONT).await;
    fx.upload(DEV, B2, "audio", AUDIO).await;

    let listed = fx.list(DEV).await;

    assert_eq!(
        (list_headers(&listed), listed.json()),
        (
            json_no_store(),
            json(
                r#"{"bursts":[{"id":"burst-0002","ts":1767225600000,"received_at":1767225601000,"fix":{"lat":40.41680,"lon":-3.70380,"acc":12.5,"ts":1767225599000,"prov":"gps"},"files":["front_photo","audio"]}]}"#
            )
        )
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_integer_fields_are_serialised_as_integers() {
    let fx = PanelFx::new().await;
    fx.register_with_fix(
        DEV,
        B2,
        1_767_225_600_000,
        json!({"lat":40.41680,"lon":-3.70380,"acc":12.5,"ts":1767225599000_i64,"prov":"gps"}),
    )
    .await;
    fx.received_at(DEV, B2, 1_767_225_601_000).await;

    let text = fx.list(DEV).await.text().replace(' ', "");

    assert!(
        text.contains(r#""ts":1767225600000,"#)
            && text.contains(r#""received_at":1767225601000,"#)
            && text.contains(r#""ts":1767225599000,"#),
        "{text}"
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_an_empty_list_is_exactly_the_contract_body() {
    let fx = PanelFx::new().await;

    assert_eq!(fx.list(DEV).await.text(), r#"{"bursts":[]}"#);
}

/// TC-040
#[tokio::test]
async fn tc_040_a_revoked_device_with_no_bursts_is_also_the_empty_body() {
    let fx = PanelFx::new().await;
    fx.db.cli().revoke(DEV);

    let listed = fx.list(DEV).await;

    assert_eq!(
        (listed.status, listed.text()),
        (StatusCode::OK, r#"{"bursts":[]}"#.to_string())
    );
}

/// TC-046
#[tokio::test]
async fn tc_046_ties_are_broken_by_binary_id_descending() {
    let fx = PanelFx::new().await;
    for id in ["burst-0009", "burst-B", "burst-0010", "burst-b"] {
        fx.register_at(DEV, id, 1_700_000_000_000, 1_700_000_001_000)
            .await;
    }

    let listed = fx.list(DEV).await;

    assert_eq!(
        burst_ids(&listed),
        vec!["burst-b", "burst-B", "burst-0010", "burst-0009"]
    );
}

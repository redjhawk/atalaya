//! `GET /anti-theft/{device}/bursts/{burst}/{file}` on the panel (#267,
//! server part of #156): stored bytes and their type, first upload wins,
//! headers, the single `404`, one device only, the fingerprint header
//! ignored. TC-011 to TC-017, and the contract examples TC-043 and TC-044.

mod common;

use axum::http::StatusCode;
use common::burst_panel::*;
use common::*;

/// What "identical" compares for a `404`: status, every header, body.
fn whole(reply: &Reply) -> (StatusCode, Vec<(String, String)>, Vec<u8>) {
    let mut headers: Vec<(String, String)> = reply
        .headers
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_string(),
                value.to_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    headers.sort();
    (reply.status, headers, reply.body.clone())
}

/// TC-011
#[tokio::test]
async fn tc_011_each_file_answers_its_stored_bytes_and_type() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let mut seen = Vec::new();
    for file in ["front_photo", "back_photo", "audio"] {
        let answer = fx.file(DEV, B1, file).await;
        seen.push((answer.status, answer.body, answer.content_type));
    }

    assert_eq!(
        seen,
        vec![
            (
                StatusCode::OK,
                b"FRONT-FILLER".to_vec(),
                Some("image/jpeg".to_string())
            ),
            (
                StatusCode::OK,
                b"BACK-FILLER".to_vec(),
                Some("image/jpeg".to_string())
            ),
            (
                StatusCode::OK,
                b"AUDIO-FILLER".to_vec(),
                Some("audio/mp4".to_string())
            ),
        ]
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_a_non_utf8_payload_comes_back_byte_for_byte() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B1, 1_700_000_000_000).await;
    fx.upload(DEV, B1, "front_photo", &[0x00, 0xff, 0xfe]).await;

    let answer = fx.file(DEV, B1, "front_photo").await;

    assert_eq!(
        (answer.status, answer.body),
        (StatusCode::OK, vec![0x00, 0xff, 0xfe])
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_the_first_upload_is_the_one_served() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B1, 1_700_000_000_000).await;
    fx.upload(DEV, B1, "front_photo", b"FIRST").await;
    fx.upload(DEV, B1, "front_photo", b"SECOND").await;

    let answer = fx.file(DEV, B1, "front_photo").await;

    assert_eq!(
        (answer.status, answer.text()),
        (StatusCode::OK, "FIRST".to_string())
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_every_file_is_no_store_and_nosniff() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let mut seen = Vec::new();
    for file in ["front_photo", "back_photo", "audio"] {
        let answer = fx.file(DEV, B1, file).await;
        seen.push((
            answer.header("cache-control"),
            answer.header("x-content-type-options"),
        ));
    }

    assert_eq!(
        seen,
        vec![(Some("no-store".to_string()), Some("nosniff".to_string())); 3]
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_file_not_yet_received_is_404() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B2, 1_700_000_100_000).await;
    fx.upload(DEV, B2, "back_photo", BACK).await;

    let front = fx.file(DEV, B2, "front_photo").await.status;
    let audio = fx.file(DEV, B2, "audio").await.status;

    assert_eq!(
        (front, audio),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_the_same_url_answers_200_once_the_file_is_uploaded() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B2, 1_700_000_100_000).await;
    fx.upload(DEV, B2, "back_photo", BACK).await;
    let before = fx.file(DEV, B2, "front_photo").await.status;
    fx.upload(DEV, B2, "front_photo", FRONT).await;

    let after = fx.file(DEV, B2, "front_photo").await;

    assert_eq!(
        (before, after.status, after.body),
        (StatusCode::NOT_FOUND, StatusCode::OK, FRONT.to_vec())
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_every_cause_of_404_is_the_same_answer() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    fx.register(OTHER, "burst-0007", 1_700_000_000_000).await;
    fx.upload(OTHER, "burst-0007", "front_photo", FRONT).await;

    let mut answers = Vec::new();
    answers.push(fx.file(DEV, "burst-9999", "front_photo").await);
    answers.push(fx.file(DEV, "burst-0007", "front_photo").await);
    for name in ["video", "FRONT_PHOTO", "front_photo.jpg", "..", "%2e%2e"] {
        answers.push(fx.file(DEV, B1, name).await);
    }
    let first = whole(&answers[0]);

    assert_eq!(first.0, StatusCode::NOT_FOUND);
    assert_eq!(
        answers.iter().map(whole).collect::<Vec<_>>(),
        vec![first; 7]
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_the_same_burst_id_on_two_devices_serves_each_its_own_bytes() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B1, 1_700_000_000_000).await;
    fx.register(OTHER, B1, 1_700_000_000_000).await;
    fx.upload(DEV, B1, "front_photo", b"EXAMPLE-FRONT").await;
    fx.upload(OTHER, B1, "front_photo", b"OTHER-FRONT").await;

    let example = fx.file(DEV, B1, "front_photo").await.text();
    let other = fx.file(OTHER, B1, "front_photo").await.text();

    assert_eq!(
        (example, other),
        ("EXAMPLE-FRONT".to_string(), "OTHER-FRONT".to_string())
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_the_fingerprint_header_changes_nothing_in_the_file() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let mut seen = Vec::new();
    for headers in [&[(HEADER, FP_A)][..], &[(HEADER, FP_F)][..], &[][..]] {
        let answer = fx.file_with(DEV, B1, "front_photo", headers).await;
        seen.push((answer.status, answer.body));
    }

    assert_eq!(seen, vec![(StatusCode::OK, FRONT.to_vec()); 3]);
}

/// TC-017
#[tokio::test]
async fn tc_017_reading_a_file_changes_no_stored_row() {
    let fx = PanelFx::new().await;
    fx.b1().await;
    let before = fx.db.all_rows().await;

    fx.file_with(DEV, B1, "front_photo", &[(HEADER, FP_A)])
        .await;
    fx.file_with(DEV, B1, "audio", &[(HEADER, FP_F)]).await;
    fx.file(DEV, B1, "back_photo").await;

    assert_eq!(fx.db.all_rows().await, before);
}

// ---------------------------------------------------------------------------
// Contract examples
// ---------------------------------------------------------------------------

/// TC-043
#[tokio::test]
async fn tc_043_each_file_has_the_contract_headers_and_its_bytes() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let mut seen = Vec::new();
    for file in ["front_photo", "back_photo", "audio"] {
        let answer = fx.file(DEV, B1, file).await;
        seen.push((
            answer.status,
            answer.header("content-type"),
            answer.header("cache-control"),
            answer.header("x-content-type-options"),
            answer.body,
        ));
    }

    let expected = |kind: &str, body: &[u8]| {
        (
            StatusCode::OK,
            Some(kind.to_string()),
            Some("no-store".to_string()),
            Some("nosniff".to_string()),
            body.to_vec(),
        )
    };
    assert_eq!(
        seen,
        vec![
            expected("image/jpeg", FRONT),
            expected("image/jpeg", BACK),
            expected("audio/mp4", AUDIO),
        ]
    );
}

/// TC-044
#[tokio::test]
async fn tc_044_the_five_causes_of_404_give_one_identical_text_answer() {
    let fx = PanelFx::new().await;
    fx.register(DEV, B2, 1_700_000_100_000).await;
    fx.upload(DEV, B2, "back_photo", BACK).await;
    fx.register(OTHER, "burst-0007", 1_700_000_000_000).await;
    fx.upload(OTHER, "burst-0007", "front_photo", FRONT).await;

    let answers = [
        fx.file("dev-unknown", B2, "back_photo").await,
        fx.file(DEV, "burst-9999", "back_photo").await,
        fx.file(DEV, "burst-0007", "front_photo").await,
        fx.file(DEV, B2, "Back_Photo").await,
        fx.file(DEV, B2, "front_photo").await,
    ];
    let first = whole(&answers[0]);

    assert_eq!(
        (first.0, first.2.last().copied()),
        (StatusCode::NOT_FOUND, Some(b'\n'))
    );
    assert_eq!(
        answers.iter().map(whole).collect::<Vec<_>>(),
        vec![first; 5]
    );
}

//! Uploading the files of a burst (#155):
//! `PUT /bursts/{device}/{burst}/{file}`, TC-011 and TC-013 to TC-027.

mod common;

use axum::http::StatusCode;
use common::bursts::*;
use common::*;

/// TC-011
#[tokio::test]
async fn tc_011_a_repeated_registration_lists_the_uploaded_files() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    fx.upload_1(BURST, "audio", &[0, 1, 2]).await;

    let reply = fx.register_1(REGISTER).await;

    assert!(
        is_status(&reply, BURST, &["front_photo", "audio"]),
        "{reply:?}"
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_a_repeated_registration_keeps_the_stored_bytes() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    fx.upload_1(BURST, "audio", &[0, 1, 2]).await;

    fx.register_1(REGISTER).await;

    assert_eq!(
        fx.files("phone-1", BURST).await,
        vec![
            ("audio".to_string(), vec![0, 1, 2]),
            ("front_photo".to_string(), b"front-bytes-1".to_vec()),
        ]
    );
}

/// The panel answers about `device` that a burst must never change.
async fn panel_view(fx: &BurstFx, device: &str) -> Vec<(StatusCode, Vec<u8>)> {
    let paths = [
        format!("/locations/{device}?from=0&to=4000000000000"),
        format!("/locations/{device}/latest"),
        format!("/locations/{device}/stops?from=0&to=4000000000000"),
    ];
    let mut view = Vec::new();
    for path in paths {
        view.push(send(&fx.panel, get(&path, &[])).await);
    }
    view
}

/// TC-013
#[tokio::test]
async fn tc_013_the_burst_fix_is_not_part_of_the_trace() {
    let fx = BurstFx::new().await;
    let now = now_ms();
    let ordinary = set(
        set(fix_at("fix-0001", now - 60_000), "lat", 10.0.into()),
        "lon",
        20.0.into(),
    );
    let sent = post(&fx.device, "phone-1", Some(FP_A), &fixes_only(&[ordinary])).await;
    assert_eq!(sent.status, StatusCode::OK, "{sent:?}");
    let before = panel_view(&fx, "phone-1").await;

    let registered = fx.register_1(&burst_body(BURST, now, 40.0)).await;

    assert!(is_status(&registered, BURST, &[]), "{registered:?}");
    assert_eq!(panel_view(&fx, "phone-1").await, before);
}

/// TC-013
#[tokio::test]
async fn tc_013_the_latest_position_stays_the_ordinary_fix() {
    let fx = BurstFx::new().await;
    let now = now_ms();
    let ordinary = set(
        set(fix_at("fix-0001", now - 60_000), "lat", 10.0.into()),
        "lon",
        20.0.into(),
    );
    post(&fx.device, "phone-1", Some(FP_A), &fixes_only(&[ordinary])).await;

    fx.register_1(&burst_body(BURST, now, 40.0)).await;

    let latest = reply(&fx.panel, get("/locations/phone-1/latest", &[])).await;
    let body = latest.json();
    assert_eq!(
        (
            latest.status,
            body["fix"]["lat"].clone(),
            body["fix"]["lon"].clone()
        ),
        (
            StatusCode::OK,
            serde_json::json!(10.0),
            serde_json::json!(20.0)
        )
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_with_no_ordinary_fix_the_panel_shows_no_position() {
    let fx = BurstFx::new().await;
    let before = panel_view(&fx, "phone-1").await;

    let registered = fx.register_1(&burst_body(BURST, now_ms(), 40.0)).await;

    assert!(is_status(&registered, BURST, &[]), "{registered:?}");
    assert_eq!(panel_view(&fx, "phone-1").await, before);
    let latest = reply(&fx.panel, get("/locations/phone-1/latest", &[])).await;
    assert_eq!(latest.json(), json(r#"{"fix":null}"#));
}

/// TC-014
#[tokio::test]
async fn tc_014_a_front_photo_is_accepted_and_listed() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let reply = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    assert!(is_status(&reply, BURST, &["front_photo"]), "{reply:?}");
}

/// TC-014
#[tokio::test]
async fn tc_014_the_front_photo_is_stored_byte_for_byte() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    assert_eq!(
        fx.file("phone-1", BURST, "front_photo").await,
        Some(b"front-bytes-1".to_vec())
    );
}

/// Bytes with NUL, 0xFF and a CRLF sequence.
const BINARY: &[u8] = &[0x00, 0xFF, b'\r', b'\n', 0x41, 0x00, 0x0A, 0xFE];

/// TC-015
#[tokio::test]
async fn tc_015_back_photo_and_audio_are_accepted() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let back = fx.upload_1(BURST, "back_photo", b"back-bytes-2").await;
    let audio = fx.upload_1(BURST, "audio", BINARY).await;

    assert!(is_status(&back, BURST, &["back_photo"]), "{back:?}");
    assert!(
        is_status(&audio, BURST, &["back_photo", "audio"]),
        "{audio:?}"
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_binary_bytes_are_stored_unchanged() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    fx.upload_1(BURST, "back_photo", b"back-bytes-2").await;
    fx.upload_1(BURST, "audio", BINARY).await;

    assert_eq!(
        fx.files("phone-1", BURST).await,
        vec![
            ("audio".to_string(), BINARY.to_vec()),
            ("back_photo".to_string(), b"back-bytes-2".to_vec()),
        ]
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_a_one_byte_file_is_accepted_and_stored() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let reply = fx.upload_1(BURST, "front_photo", b"x").await;

    assert!(is_status(&reply, BURST, &["front_photo"]), "{reply:?}");
    assert_eq!(
        fx.file("phone-1", BURST, "front_photo").await,
        Some(b"x".to_vec())
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_a_file_of_exactly_10_mib_is_accepted_and_stored() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    let bytes: Vec<u8> = (0..TEN_MIB).map(|n| (n % 251) as u8).collect();

    let reply = fx.upload_1(BURST, "audio", &bytes).await;

    assert!(is_status(&reply, BURST, &["audio"]), "{reply:?}");
    let stored = fx.file("phone-1", BURST, "audio").await.unwrap_or_default();
    assert!(
        stored.len() == TEN_MIB && stored == bytes,
        "stored {} bytes",
        stored.len()
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_files_are_listed_in_fixed_order_whatever_the_arrival_order() {
    let fx = BurstFx::new().await;
    let orders: [[&str; 3]; 6] = [
        ["front_photo", "back_photo", "audio"],
        ["front_photo", "audio", "back_photo"],
        ["back_photo", "front_photo", "audio"],
        ["back_photo", "audio", "front_photo"],
        ["audio", "front_photo", "back_photo"],
        ["audio", "back_photo", "front_photo"],
    ];

    let mut wrong = Vec::new();
    for (n, order) in orders.iter().enumerate() {
        let id = format!("perm-{n}");
        fx.register_1(&burst_body(&id, TS, 40.0)).await;
        let mut received: Vec<&str> = Vec::new();
        for file in order {
            received.push(file);
            let expected: Vec<&str> = FILES
                .into_iter()
                .filter(|name| received.contains(name))
                .collect();
            let reply = fx
                .upload_1(&id, file, format!("{id}-{file}").as_bytes())
                .await;
            if !is_status(&reply, &id, &expected) {
                wrong.push((id.clone(), file.to_string(), reply.text()));
            }
        }
        let stored = fx.files("phone-1", &id).await;
        let expected_bytes: Vec<(String, Vec<u8>)> = ["audio", "back_photo", "front_photo"]
            .into_iter()
            .map(|name| (name.to_string(), format!("{id}-{name}").into_bytes()))
            .collect();
        if stored != expected_bytes {
            wrong.push((id.clone(), "stored".to_string(), format!("{stored:?}")));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-017
#[tokio::test]
async fn tc_017_audio_then_front_photo_lists_front_photo_first() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    fx.upload_1(BURST, "audio", b"audio-bytes").await;
    let reply = fx.upload_1(BURST, "front_photo", b"front-bytes").await;

    assert!(
        is_status(&reply, BURST, &["front_photo", "audio"]),
        "{reply:?}"
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_a_repeated_upload_with_other_bytes_answers_200_without_repeating_the_name() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"first").await;

    let reply = fx.upload_1(BURST, "front_photo", b"second-different").await;

    assert!(is_status(&reply, BURST, &["front_photo"]), "{reply:?}");
}

/// TC-018
#[tokio::test]
async fn tc_018_a_repeated_upload_keeps_the_first_bytes() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"first").await;

    fx.upload_1(BURST, "front_photo", b"second-different").await;

    assert_eq!(
        fx.files("phone-1", BURST).await,
        vec![("front_photo".to_string(), b"first".to_vec())]
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_an_identical_repeat_answers_200_and_keeps_the_state() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"first").await;
    let before = fx.snapshot().await;

    let reply = fx.upload_1(BURST, "front_photo", b"first").await;

    assert!(is_status(&reply, BURST, &["front_photo"]), "{reply:?}");
    assert_eq!(fx.snapshot().await, before);
}

/// TC-019
#[tokio::test]
async fn tc_019_a_file_goes_only_to_its_own_burst() {
    let fx = BurstFx::new().await;
    fx.register_1(&burst_body("burst-a", TS, 1.0)).await;
    fx.register_1(&burst_body("burst-b", TS, 2.0)).await;
    fx.register_2(&burst_body("burst-a", TS, 3.0)).await;

    let uploaded = fx
        .upload_1("burst-a", "front_photo", b"front-bytes-1")
        .await;

    assert!(
        is_status(&uploaded, "burst-a", &["front_photo"]),
        "{uploaded:?}"
    );
    let other_burst = fx.register_1(&burst_body("burst-b", TS, 2.0)).await;
    let other_device = fx.register_2(&burst_body("burst-a", TS, 3.0)).await;
    assert!(is_status(&other_burst, "burst-b", &[]), "{other_burst:?}");
    assert!(is_status(&other_device, "burst-a", &[]), "{other_device:?}");
    assert_eq!(
        (
            fx.files("phone-1", "burst-b").await,
            fx.files("phone-2", "burst-a").await
        ),
        (vec![], vec![])
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_a_file_of_an_unregistered_burst_answers_404_and_stores_nothing() {
    let fx = BurstFx::new().await;

    let reply = fx
        .upload_1("never-registered", "front_photo", b"front-bytes-1")
        .await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{reply:?}");
    let later = fx
        .register_1(&burst_body("never-registered", TS, 40.0))
        .await;
    assert!(is_status(&later, "never-registered", &[]), "{later:?}");
}

/// TC-021
#[tokio::test]
async fn tc_021_a_file_of_another_devices_burst_answers_404() {
    let fx = BurstFx::new().await;
    fx.register_2(&burst_body("burst-a", TS, 3.0)).await;

    let reply = fx
        .upload_1("burst-a", "front_photo", b"front-bytes-1")
        .await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{reply:?}");
    assert_eq!(fx.files("phone-2", "burst-a").await, vec![]);
}

/// TC-022
#[tokio::test]
async fn tc_022_unknown_file_names_answer_404_and_store_nothing() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let mut wrong = Vec::new();
    for (file, kind) in [
        ("video", "image/jpeg"),
        ("FRONT_PHOTO", "image/jpeg"),
        ("front_photo.jpg", "image/jpeg"),
        ("front-photo", "image/jpeg"),
        ("audio/", "audio/mp4"),
    ] {
        let reply = fx.upload_typed(BURST, file, Some(kind), b"bytes").await;
        if reply.status != StatusCode::NOT_FOUND {
            wrong.push((file, reply.status));
        }
    }

    assert!(wrong.is_empty(), "{wrong:?}");
    assert_eq!(count_files(&fx.db.path).await, 0);
}

/// TC-023
#[tokio::test]
async fn tc_023_an_unregistered_burst_is_404_before_a_wrong_type() {
    let fx = BurstFx::new().await;

    let reply = fx
        .upload_typed(
            "never-registered",
            "front_photo",
            Some("text/plain"),
            b"bytes",
        )
        .await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{reply:?}");
}

/// TC-023
#[tokio::test]
async fn tc_023_an_unknown_file_is_404_before_a_wrong_type() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let reply = fx
        .upload_typed(BURST, "video", Some("text/plain"), b"bytes")
        .await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{reply:?}");
}

/// TC-024
#[tokio::test]
async fn tc_024_a_missing_or_wrong_content_type_answers_415_and_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let mut wrong = Vec::new();
    for (file, kind) in [
        ("front_photo", None),
        ("front_photo", Some("image/png")),
        ("front_photo", Some("audio/mp4")),
        ("front_photo", Some("application/octet-stream")),
        ("audio", Some("image/jpeg")),
        ("back_photo", Some("audio/mp4")),
    ] {
        let reply = fx.upload_typed(BURST, file, kind, b"bytes").await;
        if reply.status != StatusCode::UNSUPPORTED_MEDIA_TYPE {
            wrong.push((file, kind, reply.status));
        }
    }

    assert!(wrong.is_empty(), "{wrong:?}");
    let later = fx.register_1(REGISTER).await;
    assert!(is_status(&later, BURST, &[]), "{later:?}");
}

/// TC-025
#[tokio::test]
async fn tc_025_an_empty_file_answers_400_with_a_message_and_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let reply = fx.upload_1(BURST, "front_photo", b"").await;

    assert!(
        reply.status == StatusCode::BAD_REQUEST && !reply.text().trim().is_empty(),
        "{reply:?}"
    );
    assert_eq!(count_files(&fx.db.path).await, 0);
}

/// TC-026
#[tokio::test]
async fn tc_026_a_file_over_10_mib_answers_413_and_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let one_over = fx.upload_1(BURST, "audio", &vec![7u8; TEN_MIB + 1]).await;
    let twenty = fx
        .upload_1(BURST, "front_photo", &vec![7u8; 2 * TEN_MIB])
        .await;

    assert_eq!(
        (one_over.status, twenty.status),
        (StatusCode::PAYLOAD_TOO_LARGE, StatusCode::PAYLOAD_TOO_LARGE)
    );
    assert_eq!(count_files(&fx.db.path).await, 0);
}

/// TC-026
#[tokio::test]
async fn tc_026_after_a_413_a_valid_upload_still_works() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "audio", &vec![7u8; TEN_MIB + 1]).await;

    let reply = fx.upload_1(BURST, "audio", b"audio-bytes").await;

    assert!(is_status(&reply, BURST, &["audio"]), "{reply:?}");
}

/// TC-027
#[tokio::test]
async fn tc_027_a_wrong_type_and_an_empty_body_answer_415() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let reply = fx
        .upload_typed(BURST, "front_photo", Some("image/png"), b"")
        .await;

    assert_eq!(
        reply.status,
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "{reply:?}"
    );
    assert_eq!(count_files(&fx.db.path).await, 0);
}

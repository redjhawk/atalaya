//! Whole burst flows on the real routers (#155): TC-044 to TC-047.

mod common;

use axum::http::StatusCode;
use common::bursts::*;
use common::*;

/// TC-044
#[tokio::test]
async fn tc_044_the_device_registers_a_burst_and_uploads_its_three_files() {
    let fx = BurstFx::new().await;
    let before = (
        send(
            &fx.panel,
            get("/locations/phone-1?from=0&to=4000000000000", &[]),
        )
        .await,
        send(&fx.panel, get("/locations/phone-1/latest", &[])).await,
    );

    let registered = fx.register_1(REGISTER).await;
    let front = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    let back = fx.upload_1(BURST, "back_photo", b"back-bytes-2").await;
    let t0 = now_ms();
    let audio = fx.upload_1(BURST, "audio", &[0, 1, 2]).await;
    let t1 = now_ms();

    assert_eq!(
        [
            files_of(&registered),
            files_of(&front),
            files_of(&back),
            files_of(&audio)
        ],
        [
            Some(vec![]),
            Some(vec!["front_photo".to_string()]),
            Some(vec!["front_photo".to_string(), "back_photo".to_string()]),
            Some(FILES.map(String::from).to_vec()),
        ]
    );
    assert_eq!(
        fx.files("phone-1", BURST).await,
        vec![
            ("audio".to_string(), vec![0, 1, 2]),
            ("back_photo".to_string(), b"back-bytes-2".to_vec()),
            ("front_photo".to_string(), b"front-bytes-1".to_vec()),
        ]
    );
    let after = (
        send(
            &fx.panel,
            get("/locations/phone-1?from=0&to=4000000000000", &[]),
        )
        .await,
        send(&fx.panel, get("/locations/phone-1/latest", &[])).await,
    );
    assert_eq!(after, before);
    assert!(
        fx.last_contact("phone-1")
            .await
            .is_some_and(|at| (t0..=t1).contains(&at))
    );
}

/// TC-045
#[tokio::test]
async fn tc_045_a_burst_interrupted_by_the_network_is_completed_safely() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    let again = fx
        .register_1(&burst_body(BURST, 1_700_000_999_999, 41.0))
        .await;
    fx.upload_1(BURST, "back_photo", b"back-bytes-2").await;
    let audio = fx.upload_1(BURST, "audio", b"audio-first").await;
    let audio_again = fx.upload_1(BURST, "audio", b"audio-second").await;

    assert!(is_status(&again, BURST, &["front_photo"]), "{again:?}");
    assert!(is_status(&audio, BURST, &FILES), "{audio:?}");
    assert!(is_status(&audio_again, BURST, &FILES), "{audio_again:?}");
    let stored = fx.bursts("phone-1").await;
    assert_eq!(
        stored.iter().map(|b| (b.ts, b.lat)).collect::<Vec<_>>(),
        vec![(1_700_000_000_000, 40.0)]
    );
    assert_eq!(
        fx.file("phone-1", BURST, "audio").await,
        Some(b"audio-first".to_vec())
    );
}

/// TC-046
#[tokio::test]
async fn tc_046_a_file_sent_before_the_registration_is_sent_again_after_it() {
    let fx = BurstFx::new().await;

    let early = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    let registered = fx.register_1(REGISTER).await;
    let again = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    assert_eq!(early.status, StatusCode::NOT_FOUND, "{early:?}");
    assert!(is_status(&registered, BURST, &[]), "{registered:?}");
    assert!(is_status(&again, BURST, &["front_photo"]), "{again:?}");
}

/// TC-047
#[tokio::test]
async fn tc_047_a_foreign_identity_gets_nothing_and_the_owner_still_works() {
    let fx = BurstFx::new().await;

    let foreign_register = register(&fx.device, "phone-1", Some(FP_B), REGISTER).await;
    let foreign_upload = upload(
        &fx.device,
        "phone-1",
        BURST,
        "front_photo",
        Some(FP_B),
        Some("image/jpeg"),
        b"front-bytes-1",
    )
    .await;
    let at_panel = register(&fx.panel, "phone-1", Some(FP_A), REGISTER).await;

    assert_eq!(
        [
            foreign_register.status,
            foreign_upload.status,
            at_panel.status
        ],
        [
            StatusCode::UNAUTHORIZED,
            StatusCode::UNAUTHORIZED,
            StatusCode::NOT_FOUND
        ]
    );
    let own = fx.register_1(REGISTER).await;
    let own_upload = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    assert!(is_status(&own, BURST, &[]), "{own:?}");
    assert!(
        is_status(&own_upload, BURST, &["front_photo"]),
        "{own_upload:?}"
    );
}

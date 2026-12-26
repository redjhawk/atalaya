//! Identity, untouched state and listeners of the burst routes (#155):
//! TC-028 to TC-035, TC-041 and TC-042.

mod common;

use axum::http::{Method, StatusCode};
use common::bursts::*;
use common::*;

/// The identity cases of a request for `phone-1`: device in the path and
/// fingerprint, when sent. `ghost` is not enrolled.
const FOREIGN: [(&str, Option<&str>); 4] = [
    ("phone-1", None),
    ("phone-1", Some(FP_UNKNOWN)),
    ("phone-1", Some(FP_B)),
    ("ghost", Some(FP_A)),
];

/// TC-028
#[tokio::test]
async fn tc_028_no_rejected_request_changes_the_bursts_or_their_files() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"keep").await;
    let before = fx.snapshot().await;
    assert_eq!(before.0.len(), 1, "the burst is stored");

    let mut changed = Vec::new();
    let register_new = burst_body("burst-demo-0002", TS, 40.0);
    let cases: Vec<(&str, Reply)> = vec![
        ("400 register", fx.register_1("not json").await),
        (
            "404",
            fx.upload_1("never-registered", "back_photo", b"x").await,
        ),
        (
            "415",
            fx.upload_typed(BURST, "back_photo", Some("image/png"), b"x")
                .await,
        ),
        ("400 file", fx.upload_1(BURST, "back_photo", b"").await),
        (
            "413",
            fx.upload_1(BURST, "back_photo", &vec![1u8; TEN_MIB + 1])
                .await,
        ),
        (
            "401",
            upload(
                &fx.device,
                "phone-1",
                BURST,
                "back_photo",
                Some(FP_B),
                Some("image/jpeg"),
                b"x",
            )
            .await,
        ),
    ];
    for (name, reply) in cases {
        let after = fx.snapshot().await;
        if after != before || reply.status == StatusCode::OK {
            changed.push((name, reply.status));
        }
    }
    fx.db.execute(BURST_FAULT).await;
    let failed = fx.register_1(&register_new).await;
    if fx.snapshot().await != before || failed.status != StatusCode::SERVICE_UNAVAILABLE {
        changed.push(("503 register", failed.status));
    }
    fx.db.execute(REMOVE_BURST_FAULT).await;
    fx.db.execute(FILE_FAULT).await;
    let failed = fx.upload_1(BURST, "back_photo", b"x").await;
    if fx.snapshot().await != before || failed.status != StatusCode::SERVICE_UNAVAILABLE {
        changed.push(("503 file", failed.status));
    }

    assert!(changed.is_empty(), "{changed:?}");
}

/// TC-029
#[tokio::test]
async fn tc_029_a_foreign_registration_answers_401_like_telemetry() {
    let fx = BurstFx::new().await;

    let mut wrong = Vec::new();
    for (device, fingerprint) in FOREIGN {
        let burst = Answer::of(&register(&fx.device, device, fingerprint, REGISTER).await);
        let telemetry = telemetry_answer(&fx.device, device, fingerprint).await;
        if burst.status != StatusCode::UNAUTHORIZED || burst != telemetry {
            wrong.push((device, fingerprint, burst, telemetry));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-029
#[tokio::test]
async fn tc_029_foreign_registrations_answer_the_same_and_store_nothing() {
    let fx = BurstFx::new().await;

    let mut answers = Vec::new();
    for (device, fingerprint) in FOREIGN {
        answers.push(Answer::of(
            &register(&fx.device, device, fingerprint, REGISTER).await,
        ));
    }

    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:#?}"
    );
    assert_eq!(count_bursts(&fx.db.path).await, 0);
}

/// TC-030
#[tokio::test]
async fn tc_030_a_revoked_device_gets_the_telemetry_401_on_both_routes() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    let unknown = telemetry_answer(&fx.device, "phone-1", Some(FP_UNKNOWN)).await;
    fx.db.cli().revoke("phone-1");
    let before = fx.snapshot().await;

    let telemetry = telemetry_answer(&fx.device, "phone-1", Some(FP_A)).await;
    let registered = Answer::of(
        &register(
            &fx.device,
            "phone-1",
            Some(FP_A),
            &burst_body("burst-demo-0002", TS, 1.0),
        )
        .await,
    );
    let uploaded = Answer::of(&fx.upload_1(BURST, "front_photo", b"front-bytes-1").await);

    assert_eq!(telemetry.status, StatusCode::UNAUTHORIZED);
    assert_eq!((&registered, &uploaded), (&telemetry, &telemetry));
    assert_eq!(registered, unknown);
    assert_eq!(fx.snapshot().await, before);
}

/// TC-031
#[tokio::test]
async fn tc_031_a_foreign_upload_answers_401_like_telemetry() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let mut wrong = Vec::new();
    for (device, fingerprint) in FOREIGN {
        let burst = Answer::of(
            &upload(
                &fx.device,
                device,
                BURST,
                "front_photo",
                fingerprint,
                Some("image/jpeg"),
                b"front-bytes-1",
            )
            .await,
        );
        let telemetry = telemetry_answer(&fx.device, device, fingerprint).await;
        if burst.status != StatusCode::UNAUTHORIZED || burst != telemetry {
            wrong.push((device, fingerprint, burst, telemetry));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
    let later = fx.register_1(REGISTER).await;
    assert!(is_status(&later, BURST, &[]), "{later:?}");
}

/// TC-031
#[tokio::test]
async fn tc_031_an_upload_after_revocation_answers_the_same_401_and_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    let foreign = Answer::of(
        &upload(
            &fx.device,
            "phone-1",
            BURST,
            "front_photo",
            Some(FP_B),
            Some("image/jpeg"),
            b"front-bytes-1",
        )
        .await,
    );
    fx.db.cli().revoke("phone-1");

    let revoked = Answer::of(&fx.upload_1(BURST, "front_photo", b"front-bytes-1").await);

    assert_eq!(
        (revoked.status, &revoked),
        (StatusCode::UNAUTHORIZED, &foreign)
    );
    assert_eq!(fx.files("phone-1", BURST).await, vec![]);
}

/// TC-032
#[tokio::test]
async fn tc_032_identity_is_checked_before_every_other_error() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    let big = vec![1u8; 11 * 1_048_576];

    let mut wrong = Vec::new();
    for fingerprint in [Some(FP_UNKNOWN), None] {
        let replies: Vec<(&str, Reply)> = vec![
            (
                "not json",
                register(&fx.device, "phone-1", fingerprint, "not json").await,
            ),
            (
                "ts 0",
                register(
                    &fx.device,
                    "phone-1",
                    fingerprint,
                    &burst_body(BURST, 0, 1.0),
                )
                .await,
            ),
            (
                "unregistered",
                upload(
                    &fx.device,
                    "phone-1",
                    "never-registered",
                    "front_photo",
                    fingerprint,
                    Some("image/jpeg"),
                    b"x",
                )
                .await,
            ),
            (
                "video",
                upload(
                    &fx.device,
                    "phone-1",
                    BURST,
                    "video",
                    fingerprint,
                    Some("image/jpeg"),
                    b"x",
                )
                .await,
            ),
            (
                "wrong type",
                upload(
                    &fx.device,
                    "phone-1",
                    BURST,
                    "front_photo",
                    fingerprint,
                    Some("text/plain"),
                    b"x",
                )
                .await,
            ),
            (
                "empty",
                upload(
                    &fx.device,
                    "phone-1",
                    BURST,
                    "front_photo",
                    fingerprint,
                    Some("image/jpeg"),
                    b"",
                )
                .await,
            ),
            (
                "11 MiB",
                upload(
                    &fx.device,
                    "phone-1",
                    BURST,
                    "front_photo",
                    fingerprint,
                    Some("image/jpeg"),
                    &big,
                )
                .await,
            ),
        ];
        for (name, reply) in replies {
            if reply.status != StatusCode::UNAUTHORIZED {
                wrong.push((fingerprint, name, reply.status));
            }
        }
    }

    assert!(wrong.is_empty(), "{wrong:?}");
}

/// TC-033
#[tokio::test]
async fn tc_033_a_rejected_registration_leaves_no_burst_behind() {
    let fx = BurstFx::new().await;
    let body = burst_body("burst-demo-0002", TS, 40.0);
    let ghost = register(&fx.device, "ghost", Some(FP_A), &body).await;
    let unknown = register(&fx.device, "phone-1", Some(FP_UNKNOWN), &body).await;

    let reply = fx
        .upload_1("burst-demo-0002", "front_photo", b"front-bytes-1")
        .await;

    assert_eq!(
        (ghost.status, unknown.status, reply.status),
        (
            StatusCode::UNAUTHORIZED,
            StatusCode::UNAUTHORIZED,
            StatusCode::NOT_FOUND
        )
    );
}

/// The last contact of `phone-1` is within `t0..=t1`.
async fn contact_within(fx: &BurstFx, t0: i64, t1: i64) -> bool {
    fx.last_contact("phone-1")
        .await
        .is_some_and(|at| (t0..=t1).contains(&at))
}

/// TC-034
#[tokio::test]
async fn tc_034_an_accepted_registration_moves_the_last_contact() {
    let fx = BurstFx::new().await;
    fx.set_last_contact("phone-1", 1_000).await;
    let t0 = now_ms();

    let reply = fx.register_1(REGISTER).await;

    let t1 = now_ms();
    assert_eq!(reply.status, StatusCode::OK);
    assert!(
        contact_within(&fx, t0, t1).await,
        "{:?}",
        fx.last_contact("phone-1").await
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_an_accepted_upload_moves_the_last_contact() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.set_last_contact("phone-1", 1_000).await;
    let t0 = now_ms();

    let reply = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    let t1 = now_ms();
    assert_eq!(reply.status, StatusCode::OK);
    assert!(
        contact_within(&fx, t0, t1).await,
        "{:?}",
        fx.last_contact("phone-1").await
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_an_accepted_repeat_also_moves_the_last_contact() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;

    fx.set_last_contact("phone-1", 1_000).await;
    let t0 = now_ms();
    fx.register_1(REGISTER).await;
    let t1 = now_ms();
    let after_register = contact_within(&fx, t0, t1).await;

    fx.set_last_contact("phone-1", 1_000).await;
    let t2 = now_ms();
    fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    let t3 = now_ms();
    let after_upload = contact_within(&fx, t2, t3).await;

    assert_eq!((after_register, after_upload), (true, true));
}

/// TC-035
#[tokio::test]
async fn tc_035_rejected_requests_never_touch_the_last_contact() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    fx.set_last_contact("phone-1", 1_000).await;
    fx.set_last_contact("phone-2", 2_000).await;
    let unchanged = (Some(1_000), Some(2_000));

    let mut wrong = Vec::new();
    let cases: Vec<(&str, Reply)> = vec![
        ("400", fx.register_1("not json").await),
        ("404", fx.upload_1("never-registered", "audio", b"x").await),
        (
            "413",
            fx.upload_1(BURST, "audio", &vec![1u8; TEN_MIB + 1]).await,
        ),
        (
            "415",
            fx.upload_typed(BURST, "audio", Some("image/jpeg"), b"x")
                .await,
        ),
        (
            "401",
            register(&fx.device, "phone-1", Some(FP_B), REGISTER).await,
        ),
    ];
    for (name, reply) in cases {
        let now = (
            fx.last_contact("phone-1").await,
            fx.last_contact("phone-2").await,
        );
        if now != unchanged || reply.status == StatusCode::OK {
            wrong.push((name, reply.status, now));
        }
    }
    fx.db.execute(FILE_FAULT).await;
    let failed = fx.upload_1(BURST, "audio", b"x").await;
    let now = (
        fx.last_contact("phone-1").await,
        fx.last_contact("phone-2").await,
    );
    if now != unchanged || failed.status != StatusCode::SERVICE_UNAVAILABLE {
        wrong.push(("503", failed.status, now));
    }

    assert!(wrong.is_empty(), "{wrong:?}");
}

/// TC-041
#[tokio::test]
async fn tc_041_the_panel_answers_404_to_both_burst_routes_and_stores_nothing() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;
    let before = (fx.snapshot().await, fx.last_contact("phone-1").await);

    let mut wrong = Vec::new();
    for fingerprint in [None, Some(FP_A)] {
        let posted = register(
            &fx.panel,
            "phone-1",
            fingerprint,
            &burst_body("burst-demo-0002", TS, 1.0),
        )
        .await;
        let put = upload(
            &fx.panel,
            "phone-1",
            BURST,
            "front_photo",
            fingerprint,
            Some("image/jpeg"),
            b"front-bytes-1",
        )
        .await;
        for (name, reply) in [("POST", posted), ("PUT", put)] {
            if reply.status != StatusCode::NOT_FOUND {
                wrong.push((name, fingerprint, reply.status));
            }
        }
    }

    assert!(wrong.is_empty(), "{wrong:?}");
    assert_eq!(
        (fx.snapshot().await, fx.last_contact("phone-1").await),
        before
    );
}

/// TC-042
#[tokio::test]
async fn tc_042_the_burst_routes_exist_on_the_device_router() {
    let fx = BurstFx::new().await;

    let accepted = fx.register_1(REGISTER).await;
    let refused = register(&fx.device, "phone-1", None, REGISTER).await;
    let uploaded = fx.upload_1(BURST, "front_photo", b"front-bytes-1").await;
    let upload_refused = upload(
        &fx.device,
        "phone-1",
        BURST,
        "back_photo",
        None,
        Some("image/jpeg"),
        b"x",
    )
    .await;

    assert_eq!(
        [
            accepted.status,
            refused.status,
            uploaded.status,
            upload_refused.status
        ],
        [
            StatusCode::OK,
            StatusCode::UNAUTHORIZED,
            StatusCode::OK,
            StatusCode::UNAUTHORIZED
        ]
    );
}

/// TC-042
#[tokio::test]
async fn tc_042_a_get_of_the_burst_paths_is_not_200_on_either_router() {
    let fx = BurstFx::new().await;
    fx.with_burst().await;

    let mut answered = Vec::new();
    for (name, router) in [("device", &fx.device), ("panel", &fx.panel)] {
        for path in [
            "/bursts/phone-1",
            "/bursts/phone-1/burst-demo-0001/front_photo",
        ] {
            let status = send(router, get(path, &[(HEADER, FP_A)])).await.0;
            if status == StatusCode::OK {
                answered.push((name, path));
            }
        }
    }

    assert!(answered.is_empty(), "{answered:?}");
}

/// TC-042
#[tokio::test]
async fn tc_042_the_panel_page_does_not_answer_on_the_device_router() {
    let fx = BurstFx::new().await;

    let device = send(&fx.device, request(Method::GET, "/", &[(HEADER, FP_A)], "")).await;
    let panel = send(&fx.panel, request(Method::GET, "/", &[], "")).await;

    assert_eq!((device.0, panel.0), (StatusCode::NOT_FOUND, StatusCode::OK));
}

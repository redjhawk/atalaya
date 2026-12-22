//! Lock schedules in the device API (#127): `GET /lock-schedules/{device}`.
//! TC-013..TC-016.

mod common;

use axum::http::StatusCode;
use common::lock::*;
use common::{FP_A, FP_B, FP_C, FP_UNKNOWN, VALID, json, post};

/// TC-013
#[tokio::test]
async fn tc_013_the_device_reads_the_same_set_as_the_panel_and_sees_a_new_put() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.put_ok(DEV_A, &set_of(&[NIGHT, MON_NIGHT])).await;
    let panel_before = env.get_schedules(DEV_A).await.json();
    let device_before = env.device_schedules(DEV_A, Some(FP_A)).await;
    env.put_ok(DEV_A, &set_of(&[MON_NIGHT])).await;
    let device_after = env.device_schedules(DEV_A, Some(FP_A)).await;

    assert_eq!(
        (
            device_before.status,
            device_before.json(),
            device_after.json()
        ),
        (StatusCode::OK, panel_before, json(&set_of(&[MON_NIGHT])))
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_device_without_schedules_reads_an_empty_set() {
    let env = LockEnv::new(mon_noon_winter()).await;

    let reply = env.device_schedules(DEV_A, Some(FP_A)).await;

    assert!(reply.is_ack(EMPTY_SET), "{reply:?}");
}

/// TC-015
#[tokio::test]
async fn tc_015_every_identity_failure_is_the_telemetry_rejection() {
    let env = LockEnv::new(mon_noon_winter()).await;
    env.enrol_revoked();
    env.put_ok(DEV_A, &set_of(&[NIGHT])).await;
    let cases: [(&str, Option<&str>); 5] = [
        (DEV_A, None),
        (DEV_A, Some(FP_UNKNOWN)),
        (DEV_A, Some(FP_B)),
        (DEV_GONE, Some(FP_A)),
        (DEV_REV, Some(FP_C)),
    ];

    let mut seen = Vec::new();
    for (device, fingerprint) in cases {
        let schedules = env.device_schedules(device, fingerprint).await;
        let telemetry = post(&env.routers.device, device, fingerprint, VALID).await;
        seen.push((
            (schedules.status, schedules.content_type, schedules.body),
            (telemetry.status, telemetry.content_type, telemetry.body),
        ));
    }

    let first = seen[0].1.clone();
    assert!(
        first.0 == StatusCode::UNAUTHORIZED
            && seen
                .iter()
                .all(|(schedules, telemetry)| *schedules == first && *telemetry == first),
        "{seen:?}"
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_a_device_cannot_read_another_devices_schedules() {
    let env = LockEnv::new(mon_noon_winter()).await;
    let secret = r#"{"days":["sun"],"start":"13:17","end":"19:43","enabled":true}"#;
    env.put_ok(DEV_A, &set_of(&[secret])).await;
    env.put_ok(DEV_B, &set_of(&[NIGHT])).await;

    let reply = env.device_schedules(DEV_A, Some(FP_B)).await;

    let text = reply.text();
    assert!(
        reply.status == StatusCode::UNAUTHORIZED
            && !text.contains("13:17")
            && !text.contains("19:43")
            && !text.contains("sun"),
        "{reply:?}"
    );
}

//! Provider side of `docs/specifications/locator-anti-theft-button/contract.md`
//! (#232, part of #150): each example and rule answered through the device
//! API, checking status, `Content-Type` and the exact body bytes.
//! TC-037..TC-044.

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::anti_theft::*;
use common::lock::LockEnv;
use common::{FP_A, FP_B, FP_F, HEADER, NAME, Reply, VALID, fix_request, hex64, request};

const DEVICE: &str = "device-example-1";
const OTHER: &str = "device-example-2";
const REVOKED: &str = "device-example-3";
const UNKNOWN: &str = "device-example-9";

const CLOCK: i64 = 1_893_495_900_000;

const INACTIVE: &[u8] = br#"{"active":false,"ends_at":null}"#;
const ACTIVE: &[u8] = br#"{"active":true,"ends_at":1893499500000}"#;

fn fp_device() -> String {
    hex64('d')
}

fn fp_revoked() -> String {
    hex64('e')
}

/// `LockEnv` at `CLOCK` with `device-example-1` (`d…d`), `device-example-2`
/// (`FP_B` is taken by `dev-b`, so `9…9`) and the revoked
/// `device-example-3` (`e…e`).
async fn env() -> LockEnv {
    let env = LockEnv::new(CLOCK).await;
    env.db.cli().enrol(DEVICE, NAME, &fp_device());
    env.db.cli().enrol(OTHER, NAME, &hex64('9'));
    env.db.cli().enrol(REVOKED, NAME, &fp_revoked());
    env.db.cli().revoke(REVOKED);
    env
}

fn device_request(
    method: Method,
    path: &str,
    fingerprint: Option<&str>,
    content: Option<&str>,
) -> Request<Body> {
    let mut headers: Vec<(&str, &str)> = fingerprint.map(|fp| (HEADER, fp)).into_iter().collect();
    if content.is_some() {
        headers.push(("content-type", "application/json"));
    }
    request(method, path, &headers, content.unwrap_or(""))
}

async fn query(env: &LockEnv, device: &str, fingerprint: Option<&str>) -> Reply {
    env.device_api(device_request(
        Method::GET,
        &format!("/anti-theft-status/{device}"),
        fingerprint,
        None,
    ))
    .await
}

async fn activate_with(
    env: &LockEnv,
    device: &str,
    fingerprint: Option<&str>,
    content: Option<&str>,
) -> Reply {
    env.device_api(device_request(
        Method::POST,
        &format!("/anti-theft-status/{device}/activate"),
        fingerprint,
        content,
    ))
    .await
}

async fn activate_own(env: &LockEnv) -> Reply {
    activate_with(env, DEVICE, Some(&fp_device()), None).await
}

/// `(status, Content-Type, body)` of a reply.
fn wire(reply: &Reply) -> (StatusCode, Option<String>, Vec<u8>) {
    (reply.status, reply.content_type.clone(), reply.body.clone())
}

fn json_wire(status: StatusCode, body: &[u8]) -> (StatusCode, Option<String>, Vec<u8>) {
    (status, Some("application/json".to_string()), body.to_vec())
}

/// TC-037
#[tokio::test]
async fn tc_037_query_without_activation_is_the_inactive_example() {
    let env = env().await;

    let reply = query(&env, DEVICE, Some(&fp_device())).await;

    assert_eq!(wire(&reply), json_wire(StatusCode::OK, INACTIVE));
}

/// TC-038
#[tokio::test]
async fn tc_038_query_with_a_current_activation_is_the_active_example() {
    let env = env().await;
    activated(&env, DEVICE).await;

    let reply = query(&env, DEVICE, Some(&fp_device())).await;

    assert_eq!(wire(&reply), json_wire(StatusCode::OK, ACTIVE));
}

/// TC-039
#[tokio::test]
async fn tc_039_activate_with_an_empty_body_is_the_201_example() {
    let env = env().await;

    let reply = activate_own(&env).await;
    let events = stored_events(&env.db.path, DEVICE).await;

    assert_eq!(
        (wire(&reply), events),
        (
            json_wire(StatusCode::CREATED, ACTIVE),
            vec![row("ACTIVATED", "device", 1_893_495_900_000)]
        )
    );
}

/// TC-039
#[tokio::test]
async fn tc_039_activate_ignores_an_arbitrary_json_body() {
    let env = env().await;

    let reply = activate_with(
        &env,
        DEVICE,
        Some(&fp_device()),
        Some(r#"{"active":false,"ends_at":1,"by":"panel"}"#),
    )
    .await;
    let events = stored_events(&env.db.path, DEVICE).await;

    assert_eq!(
        (wire(&reply), events),
        (
            json_wire(StatusCode::CREATED, ACTIVE),
            vec![row("ACTIVATED", "device", 1_893_495_900_000)]
        )
    );
}

/// TC-040
#[tokio::test]
async fn tc_040_activate_ten_minutes_later_is_the_200_example() {
    let env = env().await;
    activate_own(&env).await;
    at(&env, CLOCK + 600_000);

    let reply = activate_own(&env).await;

    assert_eq!(
        (wire(&reply), counts(&env.db.path).await),
        (json_wire(StatusCode::OK, ACTIVE), (1, 1))
    );
}

/// TC-041
#[tokio::test]
async fn tc_041_activate_without_header_is_byte_identical_to_telemetry() {
    let env = env().await;

    let activation = activate_with(&env, DEVICE, None, None).await;
    let telemetry = env.device_api(fix_request(DEVICE, None, VALID)).await;

    assert_eq!(
        (
            activation.status,
            wire(&activation),
            counts(&env.db.path).await
        ),
        (StatusCode::UNAUTHORIZED, wire(&telemetry), (0, 0))
    );
}

/// TC-041
#[tokio::test]
async fn tc_041_every_query_identity_failure_is_byte_identical_to_telemetry() {
    let env = env().await;
    let revoked = fp_revoked();
    let cases: [(&str, Option<&str>); 5] = [
        (DEVICE, None),
        (DEVICE, Some(FP_F)),
        (DEVICE, Some(FP_A)),
        (UNKNOWN, Some(FP_B)),
        (REVOKED, Some(&revoked)),
    ];

    let mut differing = Vec::new();
    for (device, fingerprint) in cases {
        let state = query(&env, device, fingerprint).await;
        let telemetry = env
            .device_api(fix_request(device, fingerprint, VALID))
            .await;
        if state.status != StatusCode::UNAUTHORIZED || wire(&state) != wire(&telemetry) {
            differing.push((device, fingerprint, state.status, state.text()));
        }
    }

    assert_eq!((differing, counts(&env.db.path).await), (vec![], (0, 0)));
}

/// TC-042
#[tokio::test]
async fn tc_042_query_follows_the_activation_until_its_end() {
    let env = env().await;
    activate_own(&env).await;
    let fp = fp_device();

    let now = query(&env, DEVICE, Some(&fp)).await.body;
    at(&env, 1_893_499_499_999);
    let just_before = query(&env, DEVICE, Some(&fp)).await.body;
    at(&env, 1_893_499_500_000);
    let at_end = query(&env, DEVICE, Some(&fp)).await.body;

    assert_eq!(
        (now, just_before, at_end),
        (ACTIVE.to_vec(), ACTIVE.to_vec(), INACTIVE.to_vec())
    );
}

/// TC-042
#[tokio::test]
async fn tc_042_query_after_a_panel_deactivation_is_inactive() {
    let env = env().await;
    activate_own(&env).await;
    at(&env, CLOCK + 60_000);
    ok(deactivate(&env, DEVICE).await).await;

    let reply = query(&env, DEVICE, Some(&fp_device())).await;

    assert_eq!(wire(&reply), json_wire(StatusCode::OK, INACTIVE));
}

/// TC-043
#[tokio::test]
async fn tc_043_deactivate_renew_and_delete_do_not_exist_for_the_device() {
    let env = env().await;
    activate_own(&env).await;
    let before = (
        stored_activations(&env.db.path, DEVICE).await,
        stored_events(&env.db.path, DEVICE).await,
    );
    let fp = fp_device();

    let mut posts = Vec::new();
    for action in ["deactivate", "renew"] {
        for fingerprint in [Some(fp.as_str()), None] {
            let path = format!("/anti-theft-status/{DEVICE}/{action}");
            let reply = env
                .device_api(device_request(Method::POST, &path, fingerprint, None))
                .await;
            posts.push(reply.status);
        }
    }
    let mut deletes_ok = Vec::new();
    for path in [
        format!("/anti-theft-status/{DEVICE}/activate"),
        format!("/anti-theft-status/{DEVICE}"),
    ] {
        let reply = env
            .device_api(device_request(Method::DELETE, &path, Some(&fp), None))
            .await;
        deletes_ok.push(reply.status.is_success());
    }
    let after = (
        stored_activations(&env.db.path, DEVICE).await,
        stored_events(&env.db.path, DEVICE).await,
    );

    assert_eq!(
        (posts, deletes_ok, after == before),
        (vec![StatusCode::NOT_FOUND; 4], vec![false, false], true)
    );
}

/// TC-044
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_044_simultaneous_activations_answer_one_201_in_every_run() {
    let mut wrong = Vec::new();
    for rep in 0..20 {
        let env = env().await;
        let path = format!("/anti-theft-status/{DEVICE}/activate");
        let fp = fp_device();
        let first = tokio::spawn(common::reply_owned(
            env.routers.device.clone(),
            device_request(Method::POST, &path, Some(&fp), None),
        ));
        let second = tokio::spawn(common::reply_owned(
            env.routers.device.clone(),
            device_request(Method::POST, &path, Some(&fp), None),
        ));
        let (first, second) = (first.await.unwrap(), second.await.unwrap());
        let mut statuses = vec![first.status.as_u16(), second.status.as_u16()];
        statuses.sort_unstable();
        let later = query(&env, DEVICE, Some(&fp)).await.body;
        if statuses != [200, 201]
            || first.body != ACTIVE
            || second.body != ACTIVE
            || later != ACTIVE
        {
            wrong.push((rep, statuses, first.text(), second.text()));
        }
    }

    assert_eq!(wrong, vec![]);
}

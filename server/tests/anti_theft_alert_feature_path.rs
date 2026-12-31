//! The server side of the anti-theft alert path (#242, server part of
//! #151): the panel saves the numbers, the device learns them, an activation
//! is alerted and answered, the panel reads the results, and an empty list
//! leaves the later events without recipients; then the listener split.
//! Both routers in process with a manual clock. TC-048, TC-049.

mod common;

use axum::http::StatusCode;
use common::alerts::*;
use common::anti_theft::{T0, activated, at, deactivate, id_of, ok, renew};
use common::lock::{DEV_A, LockEnv};
use common::{FP_A, reply};
use serde_json::{Value, json};

const T10: i64 = T0 + 600_000;
const T20: i64 = T0 + 1_200_000;

/// TC-048
#[tokio::test]
async fn tc_048_numbers_activation_results_and_an_empty_list_end_to_end() {
    let env = LockEnv::new(T0).await;

    // Section 1: the numbers.
    save(&env, DEV_A, &[A, B]).await;
    let conflicting = put_numbers(
        &env,
        DEV_A,
        r#"{"numbers":[{"name":"Ejemplo C","number":"600 000 000"},{"name":"Ejemplo D","number":"+34 600 000 000"}]}"#,
    )
    .await
    .status;
    save(&env, DEV_A, &[B, A]).await;
    save(&env, DEV_A, &[A, B]).await;
    let idle = query(&env, DEV_A, Some(FP_A)).await.json();
    ack_all(&env, DEV_A, FP_A).await;

    // Section 2: the activation and its results.
    let id = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    let reloads_after_activation = reloads_in(&env, DEV_A, "pending").await;
    let pending_after_activation = pending_of(&env, DEV_A, FP_A).await;
    let posted = send_results(
        &env,
        DEV_A,
        FP_A,
        &results(
            id,
            "ACTIVATED",
            T0,
            &[
                result(A, Some(st("sent", Some(T0 + 4_000), None)), None),
                result(
                    B,
                    Some(st("failed", Some(T0 + 5_000), Some("no_service"))),
                    Some(st("done", Some(T0 + 6_000), None)),
                ),
            ],
        ),
    )
    .await
    .status;
    let shown = alert_events(&env, DEV_A).await;
    let pending_after_results = pending_of(&env, DEV_A, FP_A).await;

    // Section 3: an empty list.
    save(&env, DEV_A, &[]).await;
    at(&env, T10);
    ok(renew(&env, DEV_A).await).await;
    at(&env, T20);
    ok(deactivate(&env, DEV_A).await).await;
    let later: Vec<Value> = alert_events(&env, DEV_A)
        .await
        .get(1..)
        .map(<[Value]>::to_vec)
        .unwrap_or_default();
    let pending_at_end = pending_of(&env, DEV_A, FP_A).await;

    assert_eq!(
        (
            conflicting,
            idle,
            reloads_after_activation,
            pending_after_activation,
            posted,
            shown,
            pending_after_results,
            later,
            pending_at_end
        ),
        (
            StatusCode::BAD_REQUEST,
            json!({
                "device_name": "Móvil de ejemplo", "activation_id": null, "active": false,
                "ends_at": null, "numbers": [number(A), number(B)], "pending": [],
            }),
            1,
            json!([pending_event(id, "ACTIVATED", T0)]),
            StatusCode::OK,
            vec![alert_event(
                "ACTIVATED",
                T0,
                vec![
                    recipient(A, st("sent", Some(T0 + 4_000), None), pending()),
                    recipient(
                        B,
                        st("failed", Some(T0 + 5_000), Some("no_service")),
                        st("done", Some(T0 + 6_000), None)
                    ),
                ]
            )],
            json!([]),
            vec![
                alert_event("RENEWED", T10, vec![]),
                alert_event("DEACTIVATED", T20, vec![]),
            ],
            json!([])
        )
    );
}

/// TC-049
#[tokio::test]
async fn tc_049_each_route_lives_on_its_own_listener_and_the_query_needs_identity() {
    let env = LockEnv::new(T0).await;
    save(&env, DEV_A, &[A]).await;

    let numbers_on_device_api = reply(&env.routers.device, numbers_get(DEV_A, &[]))
        .await
        .status;
    let query_on_panel = reply(&env.routers.panel, query_request(DEV_A, Some(FP_A)))
        .await
        .status;
    let no_header = query(&env, DEV_A, None).await.status;

    assert_eq!(
        (numbers_on_device_api, query_on_panel, no_header),
        (
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND,
            StatusCode::UNAUTHORIZED
        )
    );
}

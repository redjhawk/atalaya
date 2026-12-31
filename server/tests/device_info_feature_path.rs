//! The server side of the whole device information path (#263, server part
//! of #204), with the device simulated over the device API: activation,
//! command, reply, panel request, second reply, the mode ending before the
//! reply, and the rejections. Both routers in process with a manual clock.
//! TC-062..TC-064.

mod common;

use axum::http::{Method, StatusCode};
use common::anti_theft::{HOUR, T0, activated, at, deactivate, id_of, ok};
use common::device_info::*;
use common::lock::{DEV_A, LockEnv};
use common::{FP_A, HEADER, request};
use serde_json::{Value, json};

const MIN: i64 = 60_000;

/// TC-062
#[tokio::test]
async fn tc_062_activation_command_reply_request_and_second_reply() {
    let env = LockEnv::new(T0).await;
    let activation = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    let first = current_request(&env, DEV_A).await;
    let r1 = first["id"].as_i64().unwrap_or_default();
    let commands: Vec<Value> = deliver_infos(&env, DEV_A, FP_A)
        .await
        .iter()
        .map(|command| command["request_id"].clone())
        .collect();
    at(&env, T0 + MIN);
    let reply_1 = send_reply(&env, DEV_A, FP_A, &full(r1)).await;
    let after_1 = info(&env, DEV_A).await;
    at(&env, T0 + 2 * MIN);
    let asked = ask(&env, DEV_A).await;
    let r2 = asked.json()["id"].as_i64().unwrap_or_default();
    let again = ask(&env, DEV_A).await;
    at(&env, T0 + 3 * MIN);
    let wifi = json!({
        "request_id": r2,
        "battery": {"level": 40, "charging": false},
        "network": {"type": "wifi"},
        "operator": OPERATOR,
        "sim": {"inserted": true, "number": NUMBER},
        "imei": IMEI,
    });
    let reply_2 = send_reply(&env, DEV_A, FP_A, &wifi).await;
    let repeated = send_reply(&env, DEV_A, FP_A, &wifi).await;
    let listed = replies(&env, DEV_A).await;
    let id_1 = reply_1.json()["id"].as_i64().unwrap_or_default();
    let id_2 = reply_2.json()["id"].as_i64().unwrap_or_default();
    let second = stored(
        id_2,
        r2,
        Some(activation),
        T0 + 3 * MIN,
        &json!({
            "battery": {"level": 40, "charging": false},
            "network": {"type": "wifi", "generation": null},
            "operator": OPERATOR,
            "sim": {"inserted": true, "iccid": null, "number": NUMBER},
            "imei": IMEI,
        }),
    );
    let first_reply = stored(id_1, r1, Some(activation), T0 + MIN, &full_data());

    assert_eq!(
        (
            no_id(&first),
            commands,
            (reply_1.status, after_1),
            (asked.status, again.status, again.json()["id"].clone()),
            (reply_2.status, reply_2.json()),
            (repeated.status, repeated.json()),
            listed
        ),
        (
            json!({"status": "pending", "requested_by": "server",
                   "requested_at": T0, "ended_at": null}),
            vec![json!(r1)],
            (
                StatusCode::CREATED,
                json!({
                    "request": request_value(r1, "answered", "server", T0, Some(T0 + MIN)),
                    "reply": first_reply.clone(),
                })
            ),
            (StatusCode::CREATED, StatusCode::OK, json!(r2)),
            (StatusCode::CREATED, second.clone()),
            (StatusCode::OK, second.clone()),
            vec![second, first_reply]
        )
    );
}

/// TC-063
#[tokio::test]
async fn tc_063_a_reply_after_the_mode_ended_is_the_last_one_without_activation() {
    let env = LockEnv::new(T0).await;
    let activation = id_of(&activated(&env, DEV_A).await).unwrap_or_default();
    at(&env, T0 + MIN);
    answer_current(&env, DEV_A, FP_A).await;
    asked(&env, DEV_A).await;
    at(&env, T0 + 2 * MIN);
    answer_current(&env, DEV_A, FP_A).await;
    let pending = asked(&env, DEV_A).await["id"].as_i64().unwrap_or_default();
    at(&env, T0 + 3 * MIN);
    ok(deactivate(&env, DEV_A).await).await;
    at(&env, T0 + 3 * MIN + 3 * HOUR);

    let late = answered(&env, DEV_A, FP_A, &bare(pending)).await;
    let listed: Vec<Value> = replies(&env, DEV_A)
        .await
        .iter()
        .map(|reply| reply["activation_id"].clone())
        .collect();

    assert_eq!(
        (
            late["activation_id"].clone(),
            last_reply(&env, DEV_A).await,
            listed
        ),
        (
            Value::Null,
            late,
            vec![Value::Null, json!(activation), json!(activation)]
        )
    );
}

/// TC-064
#[tokio::test]
async fn tc_064_each_rejection_has_its_code() {
    let env = LockEnv::new(T0).await;
    let inactive = ask(&env, DEV_A).await.status;
    activated(&env, DEV_A).await;
    let request_id = current_id(&env, DEV_A).await;

    let seen = (
        inactive,
        post_reply(&env, DEV_A, None, &full(request_id).to_string())
            .await
            .status,
        send_reply(&env, DEV_A, FP_A, &full(99_999)).await.status,
        send_reply(
            &env,
            DEV_A,
            FP_A,
            &json!({"request_id": request_id, "battery": {"level": 101}}),
        )
        .await
        .status,
        env.device_api(ask_request(DEV_A, &[(HEADER, FP_A)], ""))
            .await
            .status,
        env.panel(request(
            Method::POST,
            "/device-info/dev-a/replies",
            &[("content-type", "application/json")],
            &full(request_id).to_string(),
        ))
        .await
        .status,
    );

    assert_eq!(
        seen,
        (
            StatusCode::CONFLICT,
            StatusCode::UNAUTHORIZED,
            StatusCode::NOT_FOUND,
            StatusCode::BAD_REQUEST,
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND
        )
    );
}

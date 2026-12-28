//! The feature path of the anti-theft mode cycle (#145), followed literally
//! with the clock fixed at each step: run 1 (activate, renew, the device's
//! state), run 2 (deactivate and activate again) and run 3 (routes on their
//! listener). Each test runs the earlier runs as its starting state. TC-043.

mod common;

use axum::http::Method;
use common::anti_theft::*;
use common::lock::{DEV_A, LockEnv};
use common::{FP_A, HEADER, Reply, request};
use serde_json::{Value, json};

/// The status and the body (without `id`, when it has one) of an answer.
fn seen(reply: &Reply) -> Value {
    json!({ "status": reply.status.as_u16(), "body": without_id(&reply.json()) })
}

/// Run 1; returns its observations and the activation of step 3.
async fn run_1(env: &LockEnv) -> (Vec<Value>, Value) {
    let mut observed = Vec::new();
    observed.push(seen(&current(env, DEV_A).await));
    observed.push(seen(&status(env, DEV_A, Some(FP_A)).await));
    let created = activate(env, DEV_A).await;
    observed.push(seen(&created));
    at(env, T0 + 60_000);
    let again = activate(env, DEV_A).await;
    observed.push(seen(&again));
    observed.push(json!(id_of(&again.json()) == id_of(&created.json())));
    observed.push(seen(&status(env, DEV_A, Some(FP_A)).await));
    at(env, T0 + 120_000);
    observed.push(seen(&renew(env, DEV_A).await));
    at(env, T0 + 180_000);
    observed.push(seen(&renew(env, DEV_A).await));
    observed.push(seen(&status(env, DEV_A, Some(FP_A)).await));
    (observed, created.json())
}

fn first_events(renewals: usize) -> Vec<Value> {
    let mut events = vec![event("ACTIVATED", "panel", 1_700_000_000_000)];
    let renewed = [1_700_000_120_000, 1_700_000_180_000];
    events.extend(
        renewed
            .iter()
            .take(renewals)
            .map(|at| event("RENEWED", "panel", *at)),
    );
    events
}

fn status_body(status: u16, body: Value) -> Value {
    json!({ "status": status, "body": body })
}

/// Run 2; returns its observations and the activation of step 6.
async fn run_2(env: &LockEnv) -> (Vec<Value>, Value) {
    let mut observed = Vec::new();
    at(env, T0 + 240_000);
    observed.push(seen(&deactivate(env, DEV_A).await));
    observed.push(seen(&current(env, DEV_A).await));
    observed.push(seen(&status(env, DEV_A, Some(FP_A)).await));
    let renewal = renew(env, DEV_A).await;
    observed.push(json!([
        renewal.status.as_u16(),
        renewal.text().contains(NO_ACTIVE)
    ]));
    let closing = deactivate(env, DEV_A).await;
    observed.push(json!([
        closing.status.as_u16(),
        closing.text().contains(NO_ACTIVE)
    ]));
    at(env, T0 + 300_000);
    let created = activate(env, DEV_A).await;
    observed.push(seen(&created));
    observed.push(json!(activations_without_ids(&history(env, DEV_A).await)));
    (observed, created.json())
}

fn deactivated_first() -> Value {
    let mut events = first_events(2);
    events.push(event("DEACTIVATED", "panel", 1_700_000_240_000));
    closed(
        1_700_000_000_000,
        1_700_003_780_000,
        1_700_000_240_000,
        "DEACTIVATED",
        &events,
    )
}

fn second() -> Value {
    open(
        1_700_000_300_000,
        1_700_003_900_000,
        &[event("ACTIVATED", "panel", 1_700_000_300_000)],
    )
}

/// TC-043
#[tokio::test]
async fn tc_043_run_1_activate_renew_and_see_the_state() {
    let env = LockEnv::new(T0).await;

    let (observed, _) = run_1(&env).await;

    assert_eq!(
        observed,
        vec![
            status_body(200, json!({ "activation": null })),
            status_body(200, inactive()),
            status_body(
                201,
                open(1_700_000_000_000, 1_700_003_600_000, &first_events(0))
            ),
            status_body(
                200,
                open(1_700_000_000_000, 1_700_003_600_000, &first_events(0))
            ),
            json!(true),
            status_body(200, device_state(true, Some(1_700_003_600_000))),
            status_body(
                200,
                open(1_700_000_000_000, 1_700_003_720_000, &first_events(1))
            ),
            status_body(
                200,
                open(1_700_000_000_000, 1_700_003_780_000, &first_events(2))
            ),
            status_body(200, device_state(true, Some(1_700_003_780_000))),
        ]
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_run_2_deactivate_and_activate_again() {
    let env = LockEnv::new(T0).await;
    let (_, first) = run_1(&env).await;

    let (observed, created) = run_2(&env).await;

    assert_eq!(
        (observed, id_of(&created) != id_of(&first)),
        (
            vec![
                status_body(200, deactivated_first()),
                status_body(200, json!({ "activation": null })),
                status_body(200, inactive()),
                json!([409, true]),
                json!([409, true]),
                status_body(201, second()),
                json!([second(), deactivated_first()]),
            ],
            true
        )
    );
}

/// TC-043
#[tokio::test]
async fn tc_043_run_3_each_route_answers_only_on_its_listener() {
    let env = LockEnv::new(T0).await;
    run_1(&env).await;
    let (_, created) = run_2(&env).await;

    let on_device_api = env
        .device_api(request(
            Method::POST,
            "/anti-theft/dev-a/activate",
            &[(HEADER, FP_A)],
            "",
        ))
        .await;
    let shown = current(&env, DEV_A).await.json();
    let on_panel = env.panel(status_request(DEV_A, Some(FP_A))).await;
    let no_header = status(&env, DEV_A, None).await;

    assert_eq!(
        (
            on_device_api.status.as_u16(),
            shown,
            on_panel.status.as_u16(),
            no_header.status.as_u16()
        ),
        (404, json!({ "activation": created }), 404, 401)
    );
}

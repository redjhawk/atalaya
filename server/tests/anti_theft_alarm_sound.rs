//! Sounding the anti-theft alarm from the panel (#259, server part of
//! #199): the alarm object, the `SOUND_ALARM` command, idempotency, the
//! current alarm of a closed activation, the inactive mode, a new alarm after
//! a finished one, and concurrent calls. TC-001..TC-006, TC-055, TC-056,
//! TC-065.
//!
//! The routers run in process with a manual clock on a temporary database;
//! `dev-a` (`fp-a` = `FP_A`) is activated at `T0`.

mod common;

use axum::http::{Method, StatusCode};
use common::alarm::*;
use common::anti_theft::{HOUR, T0, activated, at, deactivate};
use common::lock::{DEV_A, LockEnv};
use common::{FP_B, HEADER, reply_owned, request};
use serde_json::{Value, json};

/// The alarm object of a sound at `1700000001000` on activation
/// `activation`, with id `id`.
fn pending_at_t0_plus_1s(id: i64, activation: i64) -> Value {
    json!({
        "id": id,
        "activation_id": activation,
        "status": "pending",
        "requested_by": "panel",
        "requested_at": 1_700_000_001_000_i64,
        "started_at": null,
        "ends_at": null,
        "ended_at": null,
        "stop_reason": null,
        "stop_request": null,
        "pin_failures": [],
    })
}

// ---------------------------------------------------------------------------
// TC-001, TC-055
// ---------------------------------------------------------------------------

/// TC-001
#[tokio::test]
async fn tc_001_sound_creates_a_pending_alarm_with_201() {
    let (env, activation) = active_env().await;
    at(&env, T0 + 1_000);

    let reply = sound(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (reply.status, body.clone()),
        (
            StatusCode::CREATED,
            pending_at_t0_plus_1s(alarm_id(&body), activation)
        )
    );
}

/// TC-001
#[tokio::test]
async fn tc_001_the_alarm_object_has_exactly_the_eleven_keys() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);

    let reply = sound(&env, DEV_A).await;

    assert_eq!(raw_keys(&reply.text()), KEYS.to_vec());
}

/// TC-001
#[tokio::test]
async fn tc_001_sound_queues_one_sound_alarm_with_the_alarm_id() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, T0 + 1_000).await;

    let commands = delivered_raw(&env, DEV_A, SOUND).await;
    let shapes: Vec<(Vec<String>, Value)> = commands
        .iter()
        .map(|text| (raw_keys(text), common::json(text)["alarm_id"].clone()))
        .collect();

    assert_eq!(
        shapes,
        vec![(
            COMMAND_KEYS.map(String::from).to_vec(),
            json!(alarm_id(&alarm))
        )]
    );
}

/// TC-001
#[tokio::test]
async fn tc_001_body_and_headers_are_ignored() {
    let (env, activation) = active_env().await;
    at(&env, T0 + 1_000);

    let reply = env
        .panel(request(
            Method::POST,
            "/anti-theft/dev-a/alarm/sound",
            &[(HEADER, FP_B), ("content-type", "application/json")],
            "{not json",
        ))
        .await;
    let body = reply.json();

    assert_eq!(
        (reply.status, body.clone()),
        (
            StatusCode::CREATED,
            pending_at_t0_plus_1s(alarm_id(&body), activation)
        )
    );
}

/// TC-055 contract: alarm object shape, keys in the contract's order.
#[tokio::test]
async fn tc_055_contract_alarm_object_shape() {
    let (env, activation) = active_env().await;
    at(&env, 1_700_000_001_000);

    let reply = sound(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (reply.status, raw_keys(&reply.text()), body.clone()),
        (
            StatusCode::CREATED,
            KEYS.map(String::from).to_vec(),
            pending_at_t0_plus_1s(alarm_id(&body), activation)
        )
    );
}

/// TC-056 contract: the sound command as `GET /commands` lists it.
#[tokio::test]
async fn tc_056_contract_sound_command_listed() {
    let (env, _) = active_env().await;
    let alarm = sounded(&env, DEV_A, 1_700_000_001_000).await;

    let commands = delivered_raw(&env, DEV_A, SOUND).await;
    let text = commands.first().cloned().unwrap_or_default();
    let first = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);

    assert_eq!(
        (commands.len(), raw_keys(&text), first.clone()),
        (
            1,
            COMMAND_KEYS.map(String::from).to_vec(),
            json!({
                "id": first["id"],
                "type": "SOUND_ALARM",
                "alarm_id": alarm_id(&alarm),
                "status": "sent",
                "created_at": 1_700_000_001_000_i64,
            })
        )
    );
}

/// TC-056 contract: a command of another type has no `alarm_id` key.
#[tokio::test]
async fn tc_056_contract_a_lock_command_has_no_alarm_id() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, 1_700_000_001_000).await;
    let lock = env.lock(DEV_A).await;
    assert!(lock.status.is_success(), "lock: {}", lock.text());

    let locks = delivered(&env, DEV_A, "LOCK").await;

    assert_eq!(
        locks
            .iter()
            .map(|command| command.get("alarm_id").is_some())
            .collect::<Vec<_>>(),
        vec![false]
    );
}

// ---------------------------------------------------------------------------
// TC-002, TC-065
// ---------------------------------------------------------------------------

/// TC-002
#[tokio::test]
async fn tc_002_sound_on_a_pending_alarm_answers_200_with_the_same_alarm() {
    let (env, _) = active_env().await;
    let first = sounded(&env, DEV_A, T0 + 1_000).await;
    at(&env, T0 + 2_000);

    let again = sound(&env, DEV_A).await;
    let commands = rows_of(&env, DEV_A, SOUND).await.len();

    assert_eq!(
        (again.status, again.json(), commands),
        (StatusCode::OK, first, 1)
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_sound_on_a_ringing_alarm_answers_200_with_the_same_alarm() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0 + 1_000, T0 + 5_000).await;
    let before = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 6_000);

    let again = sound(&env, DEV_A).await;
    let commands = rows_of(&env, DEV_A, SOUND).await.len();

    assert_eq!(
        (again.status, again.json(), commands),
        (StatusCode::OK, before, 1)
    );
}

/// TC-065 contract: sound idempotent status, first `201`, second `200`.
#[tokio::test]
async fn tc_065_contract_sound_twice_is_201_then_200_with_the_same_object() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);

    let first = sound(&env, DEV_A).await;
    let second = sound(&env, DEV_A).await;

    assert_eq!(
        (first.status, second.status, first.json() == second.json()),
        (StatusCode::CREATED, StatusCode::OK, true)
    );
}

/// TC-065 contract: stop on a pending alarm with undelivered order.
#[tokio::test]
async fn tc_065_contract_stop_of_an_undelivered_alarm_is_200_stopped_by_panel() {
    let (env, _) = active_env().await;
    sounded(&env, DEV_A, T0 + 1_000).await;
    at(&env, T0 + 2_000);

    let reply = stop(&env, DEV_A).await;
    let body = reply.json();

    assert_eq!(
        (
            reply.status,
            body["status"].clone(),
            body["stop_reason"].clone()
        ),
        (StatusCode::OK, json!("stopped"), json!("panel"))
    );
}

/// TC-065 contract: stop on a ringing alarm twice, one `STOP_ALARM`.
#[tokio::test]
async fn tc_065_contract_stop_of_a_ringing_alarm_twice_is_200_with_one_stop_alarm() {
    let (env, _) = active_env().await;
    ringing(&env, DEV_A, T0 + 1_000, T0 + 5_000).await;
    at(&env, T0 + 10_000);

    let first = stop(&env, DEV_A).await;
    let second = stop(&env, DEV_A).await;
    let stops = rows_of(&env, DEV_A, STOP).await.len();

    assert_eq!(
        (first.status, second.status, stops),
        (StatusCode::OK, StatusCode::OK, 1)
    );
}

// ---------------------------------------------------------------------------
// TC-003
// ---------------------------------------------------------------------------

/// TC-003
#[tokio::test]
async fn tc_003_the_current_alarm_of_a_closed_activation_still_blocks_a_new_one() {
    let (env, first_activation) = active_env().await;
    let (id, _) = ringing(&env, DEV_A, T0 + 1_000, T0 + 5_000).await;
    at(&env, T0 + 10_000);
    let closing = deactivate(&env, DEV_A).await;
    assert_eq!(closing.status, StatusCode::OK, "{}", closing.text());
    at(&env, T0 + 20_000);
    activated(&env, DEV_A).await;

    let reply = sound(&env, DEV_A).await;
    let body = reply.json();
    let sounds = rows_of(&env, DEV_A, SOUND).await.len();
    let count = listed(&env, DEV_A).await.len();

    assert_eq!(
        (
            reply.status,
            body["id"].clone(),
            body["activation_id"].clone(),
            sounds,
            count
        ),
        (StatusCode::OK, json!(id), json!(first_activation), 1, 1)
    );
}

// ---------------------------------------------------------------------------
// TC-004
// ---------------------------------------------------------------------------

/// The answer to sound, the alarms and the alarm commands after it.
async fn sound_outcome(env: &LockEnv) -> (StatusCode, String, Vec<Value>, usize) {
    let reply = sound(env, DEV_A).await;
    (
        reply.status,
        reply.text(),
        listed(env, DEV_A).await,
        alarm_commands(env, DEV_A).await.len(),
    )
}

fn refused_inactive() -> (StatusCode, String, Vec<Value>, usize) {
    (StatusCode::CONFLICT, NOT_ACTIVE.to_string(), vec![], 0)
}

/// TC-004
#[tokio::test]
async fn tc_004_sound_on_a_never_activated_device_is_409() {
    let env = LockEnv::new(T0).await;

    assert_eq!(sound_outcome(&env).await, refused_inactive());
}

/// TC-004
#[tokio::test]
async fn tc_004_sound_on_a_deactivated_device_is_409() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);
    deactivate(&env, DEV_A).await;

    assert_eq!(sound_outcome(&env).await, refused_inactive());
}

/// TC-004
#[tokio::test]
async fn tc_004_sound_exactly_at_ends_at_is_409() {
    let (env, _) = active_env().await;
    at(&env, T0 + HOUR);

    assert_eq!(sound_outcome(&env).await, refused_inactive());
}

/// TC-004
#[tokio::test]
async fn tc_004_sound_past_ends_at_before_the_expiry_job_is_409() {
    let (env, _) = active_env().await;
    at(&env, T0 + HOUR + 5_000);

    assert_eq!(sound_outcome(&env).await, refused_inactive());
}

// ---------------------------------------------------------------------------
// TC-005
// ---------------------------------------------------------------------------

/// TC-005
#[tokio::test]
async fn tc_005_after_a_stopped_alarm_sound_creates_a_new_one() {
    let (env, _) = active_env().await;
    let old = sounded(&env, DEV_A, T0 + 1_000).await;
    let old_stopped = stopped(&env, DEV_A, T0 + 2_000).await;
    at(&env, T0 + 3_000);

    let reply = sound(&env, DEV_A).await;
    let body = reply.json();
    let kept = listed_alarm(&env, DEV_A, alarm_id(&old)).await;

    assert_eq!(
        (
            reply.status,
            alarm_id(&body) > alarm_id(&old),
            body["status"].clone(),
            kept
        ),
        (StatusCode::CREATED, true, json!("pending"), old_stopped)
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_after_an_alarm_in_error_sound_creates_a_new_one() {
    let (env, _) = active_env().await;
    let old = sounded(&env, DEV_A, T0 + 1_000).await;
    let command = deliver(&env, DEV_A, SOUND).await;
    at(&env, T0 + 2_000);
    ack(&env, DEV_A, command, "error").await;
    let old_error = current_alarm(&env, DEV_A).await;
    at(&env, T0 + 3_000);

    let reply = sound(&env, DEV_A).await;
    let body = reply.json();
    let kept = listed_alarm(&env, DEV_A, alarm_id(&old)).await;

    assert_eq!(
        (
            reply.status,
            alarm_id(&body) > alarm_id(&old),
            body["status"].clone(),
            old_error["status"].clone(),
            kept == old_error
        ),
        (
            StatusCode::CREATED,
            true,
            json!("pending"),
            json!("error"),
            true
        )
    );
}

// ---------------------------------------------------------------------------
// TC-006
// ---------------------------------------------------------------------------

/// TC-006
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_006_ten_concurrent_sounds_create_exactly_one_alarm() {
    let (env, _) = active_env().await;
    at(&env, T0 + 1_000);

    let calls: Vec<_> = (0..10)
        .map(|_| {
            tokio::spawn(reply_owned(
                env.routers.panel.clone(),
                alarm_post(DEV_A, "sound"),
            ))
        })
        .collect();
    let mut created = 0;
    let mut repeated = 0;
    let mut ids = Vec::new();
    for call in calls {
        let reply = call.await.unwrap();
        match reply.status {
            StatusCode::CREATED => created += 1,
            StatusCode::OK => repeated += 1,
            _ => {}
        }
        ids.push(alarm_id(&reply.json()));
    }
    ids.dedup();
    let sounds = rows_of(&env, DEV_A, SOUND).await.len();
    let count = listed(&env, DEV_A).await.len();

    assert_eq!(
        (created, repeated, ids.len(), sounds, count),
        (1, 9, 1, 1, 1)
    );
}

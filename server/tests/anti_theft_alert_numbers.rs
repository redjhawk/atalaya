//! The alert numbers of a device on the panel (#242, server part of #151):
//! `GET`/`PUT /anti-theft/{device}/alert-numbers`, the number conversion,
//! the validation of the list, isolation between devices, the
//! `RELOAD_ANTI_THEFT` each accepted `PUT` creates, and the absence of these
//! routes on the device API. Both routers in process on a temporary database
//! with a manual clock. TC-001..TC-013.

mod common;

use atalaya_server::anti_theft_alerts::parse_number;
use axum::http::StatusCode;
use common::alerts::*;
use common::anti_theft::T0;
use common::lock::{DEV_A, DEV_B, DEV_GONE, LockEnv};
use common::{FP_A, HEADER, get, reply};
use serde_json::{Value, json};

async fn env() -> LockEnv {
    LockEnv::new(T0).await
}

/// `{"numbers":[{"name":…,"number":…}]}` with one typed entry.
fn one(name: &str, typed: &str) -> String {
    json!({ "numbers": [{ "name": name, "number": typed }] }).to_string()
}

/// `{"numbers":[A, {name, typed}]}`: the typed entry in position 2.
fn second(name: &str, typed: &str) -> String {
    json!({ "numbers": [number(A), { "name": name, "number": typed }] }).to_string()
}

/// The typed forms that are accepted, with their E.164.
const ACCEPTED: [(&str, &str); 9] = [
    ("600 000 000", "+34600000000"),
    ("900.000.000", "+34900000000"),
    ("600-000-000", "+34600000000"),
    ("07 00 00 00 00", "+33700000000"),
    ("+34 600 000 000", "+34600000000"),
    ("0034 600000000", "+34600000000"),
    ("+33 6 00 00 00 00", "+33600000000"),
    ("0033 6 00 00 00 00", "+33600000000"),
    ("+33100000000", "+33100000000"),
];

/// The typed forms that are rejected.
const REJECTED: [&str; 12] = [
    "500 000 000",
    "+34500000000",
    "60000000",
    "6000000000",
    "00 00 00 00 00",
    "+330600000000",
    "+49 30 000000",
    "+44 7000 000000",
    "60a 000 000",
    "600 000 00#",
    "",
    "+34",
];

// ---------------------------------------------------------------------------
// TC-001, TC-002
// ---------------------------------------------------------------------------

/// TC-001
#[tokio::test]
async fn tc_001_a_device_without_numbers_has_exactly_an_empty_list() {
    let env = env().await;

    let reply = get_numbers(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.text()),
        (StatusCode::OK, r#"{"numbers":[]}"#.to_string())
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_a_put_answers_the_list_with_trimmed_names_and_e164_numbers() {
    let env = env().await;
    let body = r#"{"numbers":[{"name":"  Ejemplo A ","number":"600 000 000"},{"name":"Ejemplo B","number":"06 00 00 00 00"}]}"#;

    let reply = put_numbers(&env, DEV_A, body).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, numbers(&[A, B]))
    );
}

/// TC-002
#[tokio::test]
async fn tc_002_a_later_get_returns_the_saved_list() {
    let env = env().await;
    let body = r#"{"numbers":[{"name":"  Ejemplo A ","number":"600 000 000"},{"name":"Ejemplo B","number":"06 00 00 00 00"}]}"#;
    put_numbers(&env, DEV_A, body).await;

    let reply = get_numbers(&env, DEV_A).await;

    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, numbers(&[A, B]))
    );
}

// ---------------------------------------------------------------------------
// TC-003
// ---------------------------------------------------------------------------

/// TC-003
#[test]
fn tc_003_the_parser_converts_every_accepted_form_to_e164() {
    let seen: Vec<(&str, Option<String>)> = ACCEPTED
        .iter()
        .map(|(typed, _)| (*typed, parse_number(typed)))
        .collect();

    let expected: Vec<(&str, Option<String>)> = ACCEPTED
        .iter()
        .map(|(typed, e164)| (*typed, Some(e164.to_string())))
        .collect();
    assert_eq!(seen, expected);
}

/// TC-003
#[test]
fn tc_003_the_parser_rejects_every_invalid_form() {
    let accepted: Vec<(&str, String)> = REJECTED
        .iter()
        .filter_map(|typed| parse_number(typed).map(|e164| (*typed, e164)))
        .collect();

    assert_eq!(accepted, vec![]);
}

/// TC-003
#[tokio::test]
async fn tc_003_a_put_stores_every_accepted_form_in_e164() {
    let env = env().await;

    let mut seen = Vec::new();
    for (typed, _) in ACCEPTED {
        let reply = put_numbers(&env, DEV_A, &one("Ejemplo A", typed)).await;
        seen.push((
            typed,
            reply.status,
            reply.json()["numbers"][0]["number"].clone(),
        ));
    }

    let expected: Vec<(&str, StatusCode, Value)> = ACCEPTED
        .iter()
        .map(|(typed, e164)| (*typed, StatusCode::OK, json!(e164)))
        .collect();
    assert_eq!(seen, expected);
}

/// TC-003
#[tokio::test]
async fn tc_003_a_put_rejects_every_invalid_form() {
    let env = env().await;

    let mut seen = Vec::new();
    for typed in REJECTED {
        let reply = put_numbers(&env, DEV_A, &one("Ejemplo A", typed)).await;
        seen.push((typed, reply.status));
    }

    let expected: Vec<(&str, StatusCode)> = REJECTED
        .iter()
        .map(|typed| (*typed, StatusCode::BAD_REQUEST))
        .collect();
    assert_eq!(seen, expected);
}

// ---------------------------------------------------------------------------
// TC-004 to TC-007: rejections
// ---------------------------------------------------------------------------

/// Sends each body to a device whose list is `[A, B]`; returns, per body,
/// whether the answer was `400` naming every one of its texts, and whether
/// the list stayed `[A, B]`.
async fn rejections(bodies: &[(String, Vec<String>)]) -> Vec<(bool, bool)> {
    let env = env().await;
    save(&env, DEV_A, &[A, B]).await;
    let mut seen = Vec::new();
    for (body, texts) in bodies {
        let reply = put_numbers(&env, DEV_A, body).await;
        let named = reply.status == StatusCode::BAD_REQUEST
            && texts
                .iter()
                .all(|text| reply.text().contains(text.as_str()));
        seen.push((named, saved(&env, DEV_A).await == numbers(&[A, B])));
    }
    seen
}

/// TC-004
#[tokio::test]
async fn tc_004_an_invalid_number_is_400_naming_its_position_and_text_and_changes_nothing() {
    let bodies: Vec<(String, Vec<String>)> = ["+49 30 000000", "60000000", "abc"]
        .iter()
        .map(|typed| {
            (
                second("Ejemplo C", typed),
                vec!["número 2".to_string(), format!("«{typed}»")],
            )
        })
        .collect();

    assert_eq!(rejections(&bodies).await, vec![(true, true); 3]);
}

/// TC-005
#[tokio::test]
async fn tc_005_an_empty_blank_or_too_long_name_is_400_naming_it_and_changes_nothing() {
    let long = "n".repeat(51);
    let bodies: Vec<(String, Vec<String>)> = ["", "   ", long.as_str()]
        .iter()
        .map(|name| {
            (
                json!({ "numbers": [{ "name": name, "number": "+34700000000" }, number(B)] })
                    .to_string(),
                vec!["nombre 1".to_string(), format!("«{name}»")],
            )
        })
        .collect();

    assert_eq!(rejections(&bodies).await, vec![(true, true); 3]);
}

/// TC-005
#[tokio::test]
async fn tc_005_names_of_one_and_fifty_characters_are_accepted() {
    let env = env().await;
    let fifty = "n".repeat(50);

    let short = put_numbers(&env, DEV_A, &one("n", "+34600000000")).await;
    let long = put_numbers(&env, DEV_A, &one(&fifty, "+34600000000")).await;

    assert_eq!(
        (short.status, long.status, saved(&env, DEV_A).await),
        (
            StatusCode::OK,
            StatusCode::OK,
            json!({ "numbers": [{ "name": fifty, "number": "+34600000000" }] })
        )
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_two_numbers_may_have_the_same_name() {
    let env = env().await;
    let same = [("Ejemplo", A.1), ("Ejemplo", B.1)];

    let reply = put_numbers(&env, DEV_A, &numbers_body(&same)).await;

    assert_eq!(
        (reply.status, saved(&env, DEV_A).await),
        (StatusCode::OK, numbers(&same))
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_five_distinct_numbers_are_accepted() {
    let env = env().await;

    let reply = put_numbers(&env, DEV_A, &numbers_body(&[A, B, C, D4, E5])).await;

    assert_eq!(
        (reply.status, saved(&env, DEV_A).await),
        (StatusCode::OK, numbers(&[A, B, C, D4, E5]))
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_six_numbers_are_400_and_change_nothing() {
    let bodies = vec![(numbers_body(&[A, B, C, D4, E5, F6]), vec![])];

    assert_eq!(rejections(&bodies).await, vec![(true, true)]);
}

/// TC-007
#[tokio::test]
async fn tc_007_the_same_number_in_two_forms_is_400_repetido_and_changes_nothing() {
    let bodies: Vec<(String, Vec<String>)> = [
        ("600 000 000", "+34 600 000 000"),
        ("0033 6 00 00 00 00", "06 00 00 00 00"),
    ]
    .iter()
    .map(|(first, again)| {
        (
            json!({ "numbers": [
                { "name": "Ejemplo C", "number": first },
                { "name": "Ejemplo D", "number": again },
            ] })
            .to_string(),
            vec!["repetido".to_string()],
        )
    })
    .collect();

    assert_eq!(rejections(&bodies).await, vec![(true, true); 2]);
}

/// TC-007
#[tokio::test]
async fn tc_007_the_same_digits_in_two_countries_are_different_numbers() {
    let env = env().await;

    let reply = put_numbers(&env, DEV_A, &numbers_body(&[A, B])).await;

    assert_eq!(reply.status, StatusCode::OK);
}

// ---------------------------------------------------------------------------
// TC-008 to TC-010
// ---------------------------------------------------------------------------

/// TC-008
#[tokio::test]
async fn tc_008_saving_the_list_in_another_order_stores_that_order() {
    let env = env().await;
    save(&env, DEV_A, &[A, B]).await;

    save(&env, DEV_A, &[B, A]).await;

    assert_eq!(saved(&env, DEV_A).await, numbers(&[B, A]));
}

/// TC-009
#[tokio::test]
async fn tc_009_an_empty_list_leaves_the_device_without_numbers() {
    let env = env().await;
    save(&env, DEV_A, &[A, B]).await;

    let reply = put_numbers(&env, DEV_A, r#"{"numbers":[]}"#).await;

    assert_eq!(
        (reply.status, reply.json(), saved(&env, DEV_A).await),
        (
            StatusCode::OK,
            json!({"numbers": []}),
            json!({"numbers": []})
        )
    );
}

/// TC-009
#[tokio::test]
async fn tc_009_malformed_bodies_are_400_and_change_nothing() {
    let bodies: Vec<(String, Vec<String>)> = [
        "not json",
        "{}",
        r#"{"numbers":"x"}"#,
        r#"{"numbers":[{"name":"A"}]}"#,
        r#"{"numbers":[{"name":"A","number":"600000000","extra":1}]}"#,
    ]
    .iter()
    .map(|body| (body.to_string(), vec![]))
    .collect();

    assert_eq!(rejections(&bodies).await, vec![(true, true); 5]);
}

/// TC-010
#[tokio::test]
async fn tc_010_the_list_of_one_device_is_not_the_list_of_another() {
    let env = env().await;
    save(&env, DEV_A, &[A, B]).await;

    let other_before = saved(&env, DEV_B).await;
    save(&env, DEV_B, &[C]).await;

    assert_eq!(
        (
            other_before,
            saved(&env, DEV_A).await,
            saved(&env, DEV_B).await
        ),
        (json!({"numbers": []}), numbers(&[A, B]), numbers(&[C]))
    );
}

// ---------------------------------------------------------------------------
// TC-011: unknown device and database failure
// ---------------------------------------------------------------------------

/// TC-011
#[tokio::test]
async fn tc_011_an_unknown_device_is_404_on_the_three_panel_routes_and_nothing_is_created() {
    let env = env().await;
    let before = env.db.all_rows().await;

    let statuses = (
        get_numbers(&env, DEV_GONE).await.status,
        put_numbers(&env, DEV_GONE, &numbers_body(&[A]))
            .await
            .status,
        alerts(&env, DEV_GONE).await.status,
    );

    assert_eq!(
        (statuses, env.db.all_rows().await == before),
        (
            (
                StatusCode::NOT_FOUND,
                StatusCode::NOT_FOUND,
                StatusCode::NOT_FOUND
            ),
            true
        )
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_a_put_that_cannot_store_the_numbers_is_503_and_the_list_is_intact() {
    let env = env().await;
    save(&env, DEV_A, &[A, B]).await;
    env.db.execute(NUMBERS_FAULT).await;

    let reply = put_numbers(&env, DEV_A, &numbers_body(&[C])).await;
    env.db.execute(REMOVE_NUMBERS_FAULT).await;

    assert_eq!(
        (reply.status, saved(&env, DEV_A).await),
        (StatusCode::SERVICE_UNAVAILABLE, numbers(&[A, B]))
    );
}

/// TC-011
#[tokio::test]
async fn tc_011_a_put_with_the_database_closed_is_503() {
    let env = env().await;
    save(&env, DEV_A, &[A, B]).await;
    env.db.pool.close().await;

    let reply = put_numbers(&env, DEV_A, &numbers_body(&[C])).await;

    assert_eq!(
        (reply.status, reply.text()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "database unavailable\n".to_string()
        )
    );
}

// ---------------------------------------------------------------------------
// TC-012: the RELOAD_ANTI_THEFT of a PUT
// ---------------------------------------------------------------------------

/// TC-012
#[tokio::test]
async fn tc_012_an_accepted_put_creates_one_pending_reload() {
    let env = env().await;

    save(&env, DEV_A, &[A]).await;

    assert_eq!(reloads_in(&env, DEV_A, "pending").await, 1);
}

/// TC-012
#[tokio::test]
async fn tc_012_a_second_put_while_one_is_pending_creates_none() {
    let env = env().await;
    save(&env, DEV_A, &[A]).await;

    save(&env, DEV_A, &[A, B]).await;

    assert_eq!(reload_count(&env, DEV_A).await, 1);
}

/// TC-012
#[tokio::test]
async fn tc_012_a_rejected_put_creates_none() {
    let env = env().await;

    let reply = put_numbers(&env, DEV_A, &numbers_body(&[A, B, C, D4, E5, F6])).await;

    assert_eq!(
        (reply.status, reload_count(&env, DEV_A).await),
        (StatusCode::BAD_REQUEST, 0)
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_after_the_device_acks_a_new_put_creates_a_new_reload() {
    let env = env().await;
    save(&env, DEV_A, &[A]).await;
    ack_all(&env, DEV_A, FP_A).await;

    save(&env, DEV_A, &[B]).await;
    let statuses: Vec<String> = reloads(&env, DEV_A)
        .await
        .into_iter()
        .map(|command| command.status)
        .collect();

    assert_eq!(statuses, vec!["ok".to_string(), "pending".to_string()]);
}

// ---------------------------------------------------------------------------
// TC-013: none of it exists on the device API
// ---------------------------------------------------------------------------

/// TC-013
#[tokio::test]
async fn tc_013_the_panel_routes_and_the_page_do_not_exist_on_the_device_api() {
    let env = env().await;
    save(&env, DEV_A, &[A]).await;
    let before = env.db.all_rows().await;
    let device = &env.routers.device;

    let mut found = Vec::new();
    for headers in [&[][..], &[(HEADER, FP_A)][..]] {
        let requests = [
            numbers_put(DEV_A, headers, &numbers_body(&[B])),
            numbers_get(DEV_A, headers),
            alerts_get(DEV_A, headers),
            get(&format!("/anti-theft-mode/{DEV_A}"), headers),
        ];
        for request in requests {
            let path = request.uri().to_string();
            let status = reply(device, request).await.status;
            if status != StatusCode::NOT_FOUND {
                found.push((path, headers.len(), status));
            }
        }
    }

    assert_eq!((found, env.db.all_rows().await == before), (vec![], true));
}

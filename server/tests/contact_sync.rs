//! The contact photo (#131): `POST /contacts/{device}/sync` on the device
//! API, run in process against one temporary database. No route reads the
//! photo, so it is read back from the `contacts` table.

mod common;

use std::collections::BTreeSet;

use atalaya_server::retention::Clock;
use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::Connection;

const ANA: (&str, &str) = ("Ana Ejemplo", "+15555550101");
const LUIS: (&str, &str) = ("Luis Ejemplo", "+15555550102");
const EVA: (&str, &str) = ("Eva Ejemplo", "+15555550103");

/// `dev-a` (`FP_A`), `dev-b` (`FP_B`) and the revoked `dev-r`, all enrolled
/// 30 days ago and seen 8 days ago, so that they are deletable.
struct Fx {
    db: Db,
    now: i64,
}

impl Fx {
    async fn new() -> Self {
        let db = Db::migrated().await;
        let now = now_ms();
        for (id, fingerprint) in [
            ("dev-a", Some(FP_A)),
            ("dev-b", Some(FP_B)),
            ("dev-r", None),
        ] {
            db.insert_device(id, NAME, fingerprint, Some(now - 30 * D), Some(now - 8 * D))
                .await;
        }
        Self { db, now }
    }

    fn device_api(&self) -> Router {
        self.db.device_router()
    }

    fn panel(&self) -> Router {
        self.db.panel_router_with_clock(Clock::manual(self.now))
    }

    async fn sync_a(&self, body: &str) -> Reply {
        sync(&self.device_api(), "dev-a", Some(FP_A), body).await
    }

    async fn sync_b(&self, body: &str) -> Reply {
        sync(&self.device_api(), "dev-b", Some(FP_B), body).await
    }

    async fn photo(&self, id: &str) -> Vec<(String, String)> {
        self.db.contacts(id).await
    }

    /// `dev-a` with the photo Ana, Luis.
    async fn with_photo(&self) {
        let stored = self.sync_a(&contacts_body(&[ANA, LUIS])).await;
        assert_eq!(
            stored.status,
            StatusCode::OK,
            "the photo is stored: {stored:?}"
        );
    }
}

fn rows(contacts: &[(&str, &str)]) -> Vec<(String, String)> {
    contacts
        .iter()
        .map(|(name, number)| (name.to_string(), number.to_string()))
        .collect()
}

/// `n` distinct valid contacts.
fn many(n: usize) -> Vec<(String, String)> {
    (0..n)
        .map(|i| (format!("Contacto {i}"), format!("+1555{i:07}")))
        .collect()
}

fn body_of(contacts: &[(String, String)]) -> String {
    let refs: Vec<(&str, &str)> = contacts
        .iter()
        .map(|(name, number)| (name.as_str(), number.as_str()))
        .collect();
    contacts_body(&refs)
}

/// What a device sees of a response.
fn seen(reply: &Reply) -> (StatusCode, Option<String>, Vec<u8>) {
    (reply.status, reply.content_type.clone(), reply.body.clone())
}

// ---------------------------------------------------------------------------
// TC-001 … TC-003: replacement
// ---------------------------------------------------------------------------

/// TC-001
#[tokio::test]
async fn tc_001_a_photo_of_two_contacts_answers_200_with_the_count() {
    let fx = Fx::new().await;

    let stored = fx.sync_a(&contacts_body(&[ANA, LUIS])).await;

    assert!(stored.is_ack(r#"{"contacts":2}"#), "{stored:?}");
}

/// TC-001
#[tokio::test]
async fn tc_001_the_photo_is_exactly_the_contacts_sent_in_order() {
    let fx = Fx::new().await;

    fx.sync_a(&contacts_body(&[ANA, LUIS])).await;

    assert_eq!(fx.photo("dev-a").await, rows(&[ANA, LUIS]));
}

/// TC-002
#[tokio::test]
async fn tc_002_a_new_photo_answers_its_own_count() {
    let fx = Fx::new().await;
    fx.with_photo().await;

    let stored = fx.sync_a(&contacts_body(&[EVA])).await;

    assert!(stored.is_ack(r#"{"contacts":1}"#), "{stored:?}");
}

/// TC-002
#[tokio::test]
async fn tc_002_a_new_photo_replaces_the_old_one() {
    let fx = Fx::new().await;
    fx.with_photo().await;

    fx.sync_a(&contacts_body(&[EVA])).await;

    assert_eq!(fx.photo("dev-a").await, rows(&[EVA]));
}

/// TC-002
#[tokio::test]
async fn tc_002_the_same_number_with_a_new_name_keeps_only_the_new_name() {
    let fx = Fx::new().await;
    fx.with_photo().await;

    fx.sync_a(&contacts_body(&[("Ana Nueva", "+15555550101")]))
        .await;

    assert_eq!(
        fx.photo("dev-a").await,
        rows(&[("Ana Nueva", "+15555550101")])
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_an_empty_list_empties_the_photo() {
    let fx = Fx::new().await;
    fx.with_photo().await;

    let stored = fx.sync_a(r#"{"contacts":[]}"#).await;

    assert_eq!(
        (stored.is_ack(r#"{"contacts":0}"#), fx.photo("dev-a").await),
        (true, vec![])
    );
}

/// TC-003
#[tokio::test]
async fn tc_003_an_empty_list_without_an_earlier_photo_answers_0() {
    let fx = Fx::new().await;

    let stored = fx.sync_a(r#"{"contacts":[]}"#).await;

    assert!(stored.is_ack(r#"{"contacts":0}"#), "{stored:?}");
}

// ---------------------------------------------------------------------------
// TC-004 … TC-008: validation
// ---------------------------------------------------------------------------

/// TC-004
#[tokio::test]
async fn tc_004_exactly_5000_contacts_are_accepted() {
    let fx = Fx::new().await;

    let stored = fx.sync_a(&body_of(&many(5000))).await;

    assert!(stored.is_ack(r#"{"contacts":5000}"#), "{:?}", stored.status);
}

/// TC-004
#[tokio::test]
async fn tc_004_5001_contacts_are_rejected_and_the_photo_is_unchanged() {
    let fx = Fx::new().await;
    fx.with_photo().await;

    let rejected = fx.sync_a(&body_of(&many(5001))).await.status;

    assert_eq!(
        (rejected, fx.photo("dev-a").await),
        (StatusCode::BAD_REQUEST, rows(&[ANA, LUIS]))
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_extra_fields_are_accepted() {
    let fx = Fx::new().await;
    let body = json!({
        "device": "x",
        "contacts": [{"name": "Ana Ejemplo", "number": "+15555550101", "email": "ana@example.invalid", "photo": "AAAA"}]
    });

    let stored = fx.sync_a(&body.to_string()).await;

    assert!(stored.is_ack(r#"{"contacts":1}"#), "{stored:?}");
}

/// TC-005
#[tokio::test]
async fn tc_005_extra_fields_are_not_persisted() {
    let fx = Fx::new().await;
    let body = json!({
        "device": "x",
        "contacts": [{"name": "Ana Ejemplo", "number": "+15555550101", "email": "ana@example.invalid", "photo": "AAAA"}]
    });

    let status = fx.sync_a(&body.to_string()).await.status;

    let stored = format!("{:?}", fx.db.all_rows().await);
    assert!(
        status == StatusCode::OK
            && stored.contains("Ana Ejemplo")
            && !stored.contains("example.invalid")
            && !stored.contains("AAAA"),
        "{status} {stored}"
    );
}

/// TC-005
#[tokio::test]
async fn tc_005_duplicated_names_and_numbers_are_stored_as_sent() {
    let fx = Fx::new().await;
    let sent = [
        ANA,
        ANA,
        ("Ana Ejemplo", "+15555550109"),
        ("Otra", "+15555550101"),
    ];

    let stored = fx.sync_a(&contacts_body(&sent)).await;

    assert_eq!(
        (stored.is_ack(r#"{"contacts":4}"#), fx.photo("dev-a").await),
        (true, rows(&sent))
    );
}

/// TC-006
#[tokio::test]
async fn tc_006_names_of_100_characters_are_accepted() {
    let fx = Fx::new().await;
    let ascii = "a".repeat(100);
    let multibyte = "ñ".repeat(99) + "€";

    let statuses = [
        fx.sync_a(&contacts_body(&[(&ascii, "+15555550101")]))
            .await
            .status,
        fx.sync_a(&contacts_body(&[(&multibyte, "+15555550101")]))
            .await
            .status,
    ];

    assert_eq!(statuses, [StatusCode::OK; 2]);
}

/// TC-006
#[tokio::test]
async fn tc_006_long_empty_or_blank_names_are_rejected() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let long = "a".repeat(101);
    let long_multibyte = "ñ".repeat(101);

    let mut statuses = Vec::new();
    for name in [long.as_str(), long_multibyte.as_str(), "", "   "] {
        statuses.push(
            fx.sync_a(&contacts_body(&[(name, "+15555550101")]))
                .await
                .status,
        );
    }

    assert_eq!(
        (statuses, fx.photo("dev-a").await),
        (vec![StatusCode::BAD_REQUEST; 4], rows(&[ANA, LUIS]))
    );
}

/// TC-007
#[tokio::test]
async fn tc_007_e164_numbers_are_accepted() {
    let fx = Fx::new().await;
    let longest = format!("+1{}", "5".repeat(14));

    let mut statuses = Vec::new();
    for number in ["+15555550101", "+12", longest.as_str()] {
        statuses.push(fx.sync_a(&contacts_body(&[("Ana", number)])).await.status);
    }

    assert_eq!(statuses, [StatusCode::OK; 3]);
}

/// TC-007
#[tokio::test]
async fn tc_007_numbers_that_are_not_e164_are_rejected_and_change_nothing() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let too_long = format!("+1{}", "5".repeat(15));
    let mut bodies: Vec<String> = [
        "15555550101",
        "+1 555 555 0101",
        "+0123",
        "112",
        "+1",
        too_long.as_str(),
        "+1555-555-0101",
        "",
    ]
    .iter()
    .map(|number| contacts_body(&[("Ana", number)]))
    .collect();
    bodies.push(json!({"contacts":[{"name":"Ana","number":15555550101_i64}]}).to_string());

    let mut statuses = Vec::new();
    for body in &bodies {
        statuses.push(fx.sync_a(body).await.status);
    }

    assert_eq!(
        (statuses, fx.photo("dev-a").await),
        (vec![StatusCode::BAD_REQUEST; 9], rows(&[ANA, LUIS]))
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_malformed_bodies_are_rejected_and_keep_the_photo() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let bodies = [
        "not json",
        "",
        "{}",
        r#"{"contacts":{}}"#,
        r#"{"contacts":"Ana"}"#,
        r#"{"contacts":null}"#,
        r#"{"contacts":["Ana"]}"#,
        r#"{"contacts":[{"number":"+15555550101"}]}"#,
        r#"{"contacts":[{"name":"Ana"}]}"#,
        r#"{"contacts":[{"name":7,"number":"+15555550101"}]}"#,
    ];

    let mut statuses = Vec::new();
    for body in bodies {
        statuses.push(fx.sync_a(body).await.status);
    }

    assert_eq!(
        (statuses, fx.photo("dev-a").await),
        (vec![StatusCode::BAD_REQUEST; 10], rows(&[ANA, LUIS]))
    );
}

/// TC-008
#[tokio::test]
async fn tc_008_one_invalid_contact_rejects_the_whole_photo() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let body = contacts_body(&[
        EVA,
        ("Uno", "+15555550104"),
        ("Dos", "+15555550105"),
        ("Mal", "600"),
    ]);

    let rejected = fx.sync_a(&body).await.status;

    assert_eq!(
        (rejected, fx.photo("dev-a").await),
        (StatusCode::BAD_REQUEST, rows(&[ANA, LUIS]))
    );
}

// ---------------------------------------------------------------------------
// TC-009: identity
// ---------------------------------------------------------------------------

/// The five identity failures: (device, fingerprint).
const FAILURES: [(&str, Option<&str>); 5] = [
    ("dev-a", None),
    ("dev-a", Some(FP_UNKNOWN)),
    ("dev-a", Some(FP_B)),
    ("nobody", Some(FP_A)),
    ("dev-r", Some(FP_C)),
];

async fn identity_failures_answer_like_telemetry(body: &str) {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let device = fx.device_api();
    let reference = seen(&post(&device, "dev-a", None, VALID).await);

    let mut different = Vec::new();
    for (id, fingerprint) in FAILURES {
        let answered = sync(&device, id, fingerprint, body).await;
        if seen(&answered) != reference || answered.status != StatusCode::UNAUTHORIZED {
            different.push((id, fingerprint, answered));
        }
    }

    assert_eq!(different, []);
}

/// TC-009
#[tokio::test]
async fn tc_009_identity_failures_are_the_telemetry_401() {
    identity_failures_answer_like_telemetry(&contacts_body(&[EVA])).await;
}

/// TC-009
#[tokio::test]
async fn tc_009_identity_failures_with_a_non_json_body_are_still_401() {
    identity_failures_answer_like_telemetry("not json").await;
}

/// TC-009
#[tokio::test]
async fn tc_009_identity_failures_with_a_bad_number_are_still_401() {
    identity_failures_answer_like_telemetry(&contacts_body(&[("Ana", "600")])).await;
}

/// TC-009
#[tokio::test]
async fn tc_009_identity_failures_change_no_photo() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let before = fx.db.all_rows().await;
    let device = fx.device_api();

    for (id, fingerprint) in FAILURES {
        sync(&device, id, fingerprint, &contacts_body(&[EVA])).await;
    }

    assert_eq!(fx.db.all_rows().await, before);
}

// ---------------------------------------------------------------------------
// TC-010 … TC-015
// ---------------------------------------------------------------------------

/// TC-010
#[tokio::test]
async fn tc_010_a_new_photo_of_one_device_leaves_the_other_one() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    fx.sync_b(&contacts_body(&[EVA])).await;

    fx.sync_a(&contacts_body(&[("Nuevo", "+15555550109")]))
        .await;

    assert_eq!(
        (fx.photo("dev-a").await, fx.photo("dev-b").await),
        (rows(&[("Nuevo", "+15555550109")]), rows(&[EVA]))
    );
}

/// TC-010
#[tokio::test]
async fn tc_010_an_empty_photo_of_one_device_leaves_the_other_one() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    fx.sync_b(&contacts_body(&[EVA])).await;

    fx.sync_a(r#"{"contacts":[]}"#).await;

    assert_eq!(
        (fx.photo("dev-a").await, fx.photo("dev-b").await),
        (vec![], rows(&[EVA]))
    );
}

/// TC-011
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_011_concurrent_photos_leave_exactly_one_of_them() {
    let fx = Fx::new().await;
    let lists: Vec<Vec<(String, String)>> = (1..=20)
        .map(|n| {
            (0..n * 5)
                .map(|i| {
                    (
                        format!("Lista {n} contacto {i}"),
                        format!("+1555{n:02}{i:05}"),
                    )
                })
                .collect()
        })
        .collect();

    let mut tasks = Vec::new();
    for list in &lists {
        let (device, body) = (fx.device_api(), body_of(list));
        tasks.push(tokio::spawn(async move {
            sync(&device, "dev-a", Some(FP_A), &body).await.status
        }));
    }
    let mut statuses = Vec::new();
    for task in tasks {
        statuses.push(task.await.unwrap());
    }
    let photo = fx.photo("dev-a").await;

    assert_eq!(
        (statuses, lists.contains(&photo)),
        (vec![StatusCode::OK; 20], true)
    );
}

/// TC-012
#[tokio::test]
async fn tc_012_deleting_a_device_removes_its_photo_and_keeps_the_other() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    fx.sync_b(&contacts_body(&[EVA])).await;
    fx.db.set_last_contact("dev-a", Some(fx.now - 8 * D)).await;

    let deleted = delete(&fx.panel(), "dev-a").await.status;

    assert_eq!(
        (deleted, fx.photo("dev-a").await, fx.photo("dev-b").await),
        (StatusCode::NO_CONTENT, vec![], rows(&[EVA]))
    );
}

/// TC-013
#[tokio::test]
async fn tc_013_the_panel_has_no_contact_sync_route() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let body = contacts_body(&[EVA]);

    let statuses = [
        send(&fx.panel(), sync_request("dev-a", None, &body))
            .await
            .0,
        send(&fx.panel(), sync_request("dev-a", Some(FP_A), &body))
            .await
            .0,
    ];

    assert_eq!(
        (statuses, fx.photo("dev-a").await),
        ([StatusCode::NOT_FOUND; 2], rows(&[ANA, LUIS]))
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_a_closed_database_answers_503_and_keeps_the_photo() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    let device = fx.device_api();
    fx.db.pool.close().await;

    let failed = sync(&device, "dev-a", Some(FP_A), &contacts_body(&[EVA])).await;

    assert_eq!(
        (failed.status, fx.photo("dev-a").await),
        (StatusCode::SERVICE_UNAVAILABLE, rows(&[ANA, LUIS]))
    );
}

/// A fault injected in the test database: inserting the contact named
/// `Fallo` fails, after the earlier rows of the photo were written.
const CONTACT_FAULT: &str = "CREATE TRIGGER fail_contact BEFORE INSERT ON contacts \
     WHEN NEW.name = 'Fallo' BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";

/// TC-014
#[tokio::test]
async fn tc_014_a_failure_halfway_answers_503_and_keeps_the_whole_photo() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    fx.db.execute(CONTACT_FAULT).await;

    let failed = fx
        .sync_a(&contacts_body(&[
            EVA,
            ("Uno", "+15555550104"),
            ("Fallo", "+15555550105"),
        ]))
        .await;

    assert_eq!(
        (failed.status, fx.photo("dev-a").await),
        (StatusCode::SERVICE_UNAVAILABLE, rows(&[ANA, LUIS]))
    );
}

/// TC-014
#[tokio::test]
async fn tc_014_after_a_failure_a_new_photo_is_stored() {
    let fx = Fx::new().await;
    fx.with_photo().await;
    fx.db.execute(CONTACT_FAULT).await;
    fx.sync_a(&contacts_body(&[EVA, ("Fallo", "+15555550105")]))
        .await;
    fx.db.execute("DROP TRIGGER fail_contact;").await;

    let stored = fx.sync_a(&contacts_body(&[EVA])).await;

    assert_eq!(
        (stored.status, fx.photo("dev-a").await),
        (StatusCode::OK, rows(&[EVA]))
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_the_schema_has_only_the_known_tables() {
    let fx = Fx::new().await;

    let tables: BTreeSet<String> = fx.db.all_rows().await.into_keys().collect();

    let expected: BTreeSet<String> = [
        "anti_theft_activations",
        "anti_theft_alarm_pin_failures",
        "anti_theft_alarms",
        "anti_theft_alert_numbers",
        "anti_theft_event_recipients",
        "anti_theft_events",
        "burst_files",
        "bursts",
        "call_policies",
        "commands",
        "contacts",
        "devices",
        "fixes",
        "lock_control",
        "lock_schedules",
        "lock_state",
        "samples",
    ]
    .map(String::from)
    .into();
    assert_eq!(tables, expected);
}

/// TC-015
#[tokio::test]
async fn tc_015_no_column_is_about_calls_or_attempts() {
    let fx = Fx::new().await;
    let mut connection = sqlx::SqliteConnection::connect_with(
        &sqlx::sqlite::SqliteConnectOptions::new().filename(&fx.db.path),
    )
    .await
    .unwrap();
    // The recipients of an anti-theft alert (#242) keep the result of the
    // alert's own call to an alert number, not a call log of the device.
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT p.name FROM sqlite_master m, pragma_table_info(m.name) p \
         WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%' AND m.name NOT LIKE '_sqlx%' \
         AND m.name <> 'anti_theft_event_recipients'",
    )
    .fetch_all(&mut connection)
    .await
    .unwrap();

    let suspicious: Vec<String> = columns
        .into_iter()
        .filter(|column| {
            let column = column.to_ascii_lowercase();
            ["call", "attempt", "duration", "dialed", "caller"]
                .iter()
                .any(|word| column.contains(word))
        })
        .collect();
    assert_eq!(suspicious, Vec::<String>::new());
}

/// TC-015
#[tokio::test]
async fn tc_015_call_log_routes_do_not_exist_and_store_nothing() {
    let fx = Fx::new().await;
    let before = fx.db.all_rows().await;
    let body = r#"{"number":"+15555550101","duration":10}"#;
    let headers = [(HEADER, FP_A), ("content-type", "application/json")];

    let mut answered = Vec::new();
    for router in [fx.device_api(), fx.panel()] {
        for path in ["/calls", "/calls/dev-a", "/call-log/dev-a"] {
            for method in [Method::POST, Method::PUT] {
                let status = send(&router, request(method.clone(), path, &headers, body))
                    .await
                    .0;
                if status != StatusCode::NOT_FOUND && status != StatusCode::METHOD_NOT_ALLOWED {
                    answered.push((path, method, status));
                }
            }
        }
    }

    assert_eq!((answered, fx.db.all_rows().await == before), (vec![], true));
}

/// TC-015
#[tokio::test]
async fn tc_015_a_photo_and_a_policy_change_write_only_their_tables() {
    let fx = Fx::new().await;
    let before = fx.db.all_rows().await;

    fx.sync_a(&contacts_body(&[ANA])).await;
    put_policy(
        &fx.panel(),
        "dev-a",
        &policy("EXPLICIT_LIST", &["+15555550101"], "ES"),
    )
    .await;

    let after = fx.db.all_rows().await;
    let changed: BTreeSet<String> = after
        .iter()
        .filter(|(table, rows)| before.get(*table) != Some(*rows))
        .map(|(table, _)| table.clone())
        .collect();
    // `devices` holds the sync time since #135 (`contacts_synced_at`).
    let allowed: BTreeSet<String> = ["call_policies", "commands", "contacts", "devices"]
        .map(String::from)
        .into();
    assert!(
        !changed.is_empty() && changed.is_subset(&allowed),
        "{changed:?}"
    );
}

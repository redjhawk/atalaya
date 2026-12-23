//! The call policy (#131): `GET /policies/{device}/call` on the device API,
//! `PUT /policies/{device}/call` on the panel, and the `UPDATE_CALL_POLICY`
//! command, run in process against one temporary database. The policy is
//! read back through the device route; the command queue is read from the
//! `commands` table when a query would deliver it.

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const UPDATE: &str = "UPDATE_CALL_POLICY";
const DEFAULT: &str = r#"{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}"#;
const N1: &str = "+15555550101";
const N2: &str = "+15555550102";

/// `dev-a` (`FP_A`), `dev-b` (`FP_B`) and the revoked `dev-r`.
struct Fx {
    db: Db,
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
            db.insert_device(id, NAME, fingerprint, Some(now), None)
                .await;
        }
        Self { db }
    }

    fn device_api(&self) -> Router {
        self.db.device_router()
    }

    fn panel(&self) -> Router {
        self.db.panel_router()
    }

    async fn get_a(&self) -> Reply {
        get_policy(&self.device_api(), "dev-a", FP_A).await
    }

    async fn get_b(&self) -> Reply {
        get_policy(&self.device_api(), "dev-b", FP_B).await
    }

    async fn put(&self, id: &str, body: &str) -> Reply {
        put_policy(&self.panel(), id, body).await
    }

    /// Puts `body` on `dev-a`, which must answer 200.
    async fn given(&self, body: &str) {
        let changed = self.put("dev-a", body).await;
        assert_eq!(
            changed.status,
            StatusCode::OK,
            "the policy is set: {changed:?}"
        );
    }

    async fn pending(&self, id: &str) -> Vec<CommandRow> {
        self.db.commands_with(id, UPDATE, "pending").await
    }

    /// Delivers every pending command of `dev-a` by query and acks each
    /// `ok`.
    async fn deliver_and_ack(&self) {
        let device = self.device_api();
        let delivered = query(&device, "dev-a", FP_A).await;
        for id in ids(&delivered) {
            ack(&device, "dev-a", FP_A, id, "ok").await;
        }
    }
}

fn explicit() -> String {
    policy("EXPLICIT_LIST", &[N1, N2], "ES")
}

fn numbers(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("+1555{i:07}")).collect()
}

fn with_numbers(numbers: &[String]) -> String {
    json!({"mode":"EXPLICIT_LIST","allowed_numbers":numbers,"default_region":"ES"}).to_string()
}

/// What a device sees of a response.
fn seen(reply: &Reply) -> (StatusCode, Option<String>, Vec<u8>) {
    (reply.status, reply.content_type.clone(), reply.body.clone())
}

// ---------------------------------------------------------------------------
// TC-017 … TC-019: query
// ---------------------------------------------------------------------------

/// TC-017
#[tokio::test]
async fn tc_017_a_device_without_policy_gets_the_default() {
    let fx = Fx::new().await;

    let policy = fx.get_a().await;

    assert_eq!(
        (policy.status, policy.json()),
        (StatusCode::OK, json(DEFAULT))
    );
}

/// TC-017
#[tokio::test]
async fn tc_017_the_query_writes_nothing() {
    let fx = Fx::new().await;
    let before = fx.db.all_rows().await;

    let read = fx.get_a().await.status;

    assert_eq!(
        (read, fx.db.all_rows().await == before),
        (StatusCode::OK, true)
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_a_stored_policy_is_returned_exactly_in_order() {
    let fx = Fx::new().await;
    fx.given(&policy("EXPLICIT_LIST", &[N2, N1], "PT")).await;

    let policy = fx.get_a().await;

    assert_eq!(
        (policy.status, policy.json()),
        (
            StatusCode::OK,
            json!({"mode":"EXPLICIT_LIST","allowed_numbers":[N2, N1],"default_region":"PT"})
        )
    );
}

/// TC-018
#[tokio::test]
async fn tc_018_repeated_queries_return_the_same_body() {
    let fx = Fx::new().await;
    fx.given(&policy("EXPLICIT_LIST", &[N2, N1], "PT")).await;

    let first = fx.get_a().await;
    let second = fx.get_a().await;

    assert_eq!(first.body, second.body);
}

/// TC-019
#[tokio::test]
async fn tc_019_identity_failures_are_the_telemetry_401() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;
    let device = fx.device_api();
    let reference = seen(&post(&device, "dev-a", None, VALID).await);

    let mut different = Vec::new();
    for (id, fingerprint) in [
        ("dev-a", None),
        ("dev-a", Some(FP_UNKNOWN)),
        ("dev-a", Some(FP_B)),
        ("nobody", Some(FP_A)),
        ("dev-r", Some(FP_C)),
    ] {
        let answered = reply(&device, policy_get_request(id, fingerprint)).await;
        if answered.status != StatusCode::UNAUTHORIZED
            || seen(&answered) != reference
            || answered.text().contains("EXPLICIT_LIST")
        {
            different.push((id, fingerprint, answered));
        }
    }

    assert_eq!(different, []);
}

// ---------------------------------------------------------------------------
// TC-020 … TC-027: change
// ---------------------------------------------------------------------------

/// TC-020
#[tokio::test]
async fn tc_020_a_change_answers_200_with_the_policy() {
    let fx = Fx::new().await;

    let changed = fx.put("dev-a", &explicit()).await;

    assert_eq!(
        (changed.status, changed.json()),
        (StatusCode::OK, json(&explicit()))
    );
}

/// TC-020
#[tokio::test]
async fn tc_020_the_device_reads_the_changed_policy_in_order() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;

    assert_eq!(fx.get_a().await.json(), json(&explicit()));
}

/// TC-020
#[tokio::test]
async fn tc_020_extra_fields_are_ignored_and_not_echoed() {
    let fx = Fx::new().await;
    let body =
        json!({"mode":"EXPLICIT_LIST","allowed_numbers":[N1, N2],"default_region":"ES","note":"x"});

    let changed = fx.put("dev-a", &body.to_string()).await;

    assert_eq!(
        (changed.json(), fx.get_a().await.json()),
        (json(&explicit()), json(&explicit()))
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_a_new_policy_replaces_the_stored_one() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;

    fx.given(&policy("OFF", &[N2], "PT")).await;

    assert_eq!(fx.get_a().await.json(), json(&policy("OFF", &[N2], "PT")));
}

/// TC-021
#[tokio::test]
async fn tc_021_all_contacts_keeps_its_numbers_as_sent() {
    let fx = Fx::new().await;

    fx.given(&policy("ALL_CONTACTS", &[N1], "ES")).await;

    assert_eq!(
        fx.get_a().await.json(),
        json(&policy("ALL_CONTACTS", &[N1], "ES"))
    );
}

/// TC-021
#[tokio::test]
async fn tc_021_a_revoked_device_accepts_a_change() {
    let fx = Fx::new().await;

    let changed = fx.put("dev-r", &explicit()).await.status;

    assert_eq!(changed, StatusCode::OK);
}

/// TC-021
#[tokio::test]
async fn tc_021_an_empty_list_and_exactly_1000_numbers_are_accepted() {
    let fx = Fx::new().await;
    let thousand = numbers(1000);

    let statuses = [
        fx.put("dev-a", &with_numbers(&[])).await.status,
        fx.put("dev-a", &with_numbers(&thousand)).await.status,
    ];

    assert_eq!(
        (statuses, fx.get_a().await.json()),
        ([StatusCode::OK; 2], json(&with_numbers(&thousand)))
    );
}

/// TC-022
#[tokio::test]
async fn tc_022_an_unknown_device_answers_404_and_stores_nothing() {
    let fx = Fx::new().await;
    let before = fx.db.all_rows().await;

    let missing = fx.put("nobody", &explicit()).await.status;

    assert_eq!(
        (missing, fx.db.all_rows().await == before),
        (StatusCode::NOT_FOUND, true)
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_invalid_policies_are_rejected_and_change_nothing() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;
    fx.deliver_and_ack().await;
    let before = fx.db.all_rows().await;
    let valid = json(&explicit());
    let with = |field: &str, value: Value| set(valid.clone(), field, value).to_string();
    let too_many: Vec<String> = numbers(1001);
    let mut bodies = vec![
        "not json".to_string(),
        String::new(),
        without(valid.clone(), "mode").to_string(),
        without(valid.clone(), "allowed_numbers").to_string(),
        without(valid.clone(), "default_region").to_string(),
        with("mode", json!("BLOCK")),
        with("mode", json!("off")),
        with("mode", json!(1)),
        with("allowed_numbers", json!(N1)),
        with("allowed_numbers", json!({"n": N1})),
        with("allowed_numbers", json!(too_many)),
        with("allowed_numbers", json!(["15555550101"])),
        with("allowed_numbers", json!(["+0123"])),
        with("allowed_numbers", json!([15555550101_i64])),
        with("allowed_numbers", json!([null])),
    ];
    for region in ["es", "ESP", "E1", "", "ÉS"] {
        bodies.push(with("default_region", json!(region)));
    }
    bodies.push(with("default_region", json!(34)));

    let mut statuses = Vec::new();
    for body in &bodies {
        statuses.push(fx.put("dev-a", body).await.status);
    }

    assert_eq!(
        (statuses, fx.db.all_rows().await == before),
        (vec![StatusCode::BAD_REQUEST; bodies.len()], true)
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_after_rejections_the_device_reads_the_original_policy() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;

    fx.put("dev-a", &policy("BLOCK", &[N1], "ES")).await;
    fx.put("dev-a", &policy("OFF", &[N1], "es")).await;

    assert_eq!(fx.get_a().await.json(), json(&explicit()));
}

/// TC-024
#[tokio::test]
async fn tc_024_the_fingerprint_header_is_ignored() {
    let fx = Fx::new().await;
    let body = explicit();

    let mut answers = Vec::new();
    for headers in [vec![], vec![(HEADER, FP_A)], vec![(HEADER, FP_UNKNOWN)]] {
        let answered = reply(&fx.panel(), policy_put_request("dev-a", &headers, &body)).await;
        answers.push((answered.status, answered.body));
    }

    let expected = (StatusCode::OK, answers[0].1.clone());
    assert_eq!(answers, vec![expected; 3]);
}

/// TC-025
#[tokio::test]
async fn tc_025_a_change_of_one_device_leaves_the_other_default() {
    let fx = Fx::new().await;

    fx.given(&explicit()).await;

    assert_eq!(
        (fx.get_b().await.json(), fx.db.commands("dev-b").await),
        (json(DEFAULT), vec![])
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_a_change_of_one_device_leaves_the_other_policy() {
    let fx = Fx::new().await;
    let own = policy("ALL_CONTACTS", &[], "PT");
    fx.put("dev-b", &own).await;
    let commands_b = fx.db.commands("dev-b").await;

    fx.given(&explicit()).await;

    assert_eq!(
        (fx.get_b().await.json(), fx.db.commands("dev-b").await),
        (json(&own), commands_b)
    );
}

/// TC-026
#[tokio::test]
async fn tc_026_each_listener_has_only_its_own_method() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;
    let before = fx.db.all_rows().await;

    let on_device = reply(
        &fx.device_api(),
        policy_put_request("dev-a", &[(HEADER, FP_A)], &policy("OFF", &[], "ES")),
    )
    .await;
    let on_panel = reply(&fx.panel(), policy_get_request("dev-a", Some(FP_A))).await;

    let mut leaked = Vec::new();
    for answered in [on_device, on_panel] {
        let refused = answered.status == StatusCode::NOT_FOUND
            || answered.status == StatusCode::METHOD_NOT_ALLOWED;
        if !refused || answered.text().contains("EXPLICIT_LIST") || answered.text().contains(N1) {
            leaked.push(answered);
        }
    }
    assert_eq!((leaked, fx.db.all_rows().await == before), (vec![], true));
}

/// TC-027
#[tokio::test]
async fn tc_027_a_closed_database_answers_503_on_both_routes() {
    let fx = Fx::new().await;
    let (device, panel) = (fx.device_api(), fx.panel());
    fx.db.pool.close().await;

    let statuses = [
        get_policy(&device, "dev-a", FP_A).await.status,
        put_policy(&panel, "dev-a", &explicit()).await.status,
    ];

    assert_eq!(statuses, [StatusCode::SERVICE_UNAVAILABLE; 2]);
}

/// A fault injected in the test database: inserting an
/// `UPDATE_CALL_POLICY` command fails, after the policy was written.
const COMMAND_FAULT: &str = "CREATE TRIGGER fail_policy_command BEFORE INSERT ON commands \
     WHEN NEW.type = 'UPDATE_CALL_POLICY' BEGIN SELECT RAISE(ABORT, 'injected fault'); END;";

/// TC-027
#[tokio::test]
async fn tc_027_a_failed_command_insert_answers_503() {
    let fx = Fx::new().await;
    fx.db.execute(COMMAND_FAULT).await;

    let failed = fx.put("dev-a", &explicit()).await.status;

    assert_eq!(failed, StatusCode::SERVICE_UNAVAILABLE);
}

/// TC-027
#[tokio::test]
async fn tc_027_a_failed_command_insert_keeps_policy_and_commands() {
    let fx = Fx::new().await;
    fx.given(&policy("ALL_CONTACTS", &[], "ES")).await;
    fx.deliver_and_ack().await;
    let commands = fx.db.commands("dev-a").await;
    fx.db.execute(COMMAND_FAULT).await;

    fx.put("dev-a", &explicit()).await;

    assert_eq!(
        (fx.get_a().await.json(), fx.db.commands("dev-a").await),
        (json(&policy("ALL_CONTACTS", &[], "ES")), commands)
    );
}

// ---------------------------------------------------------------------------
// TC-028 … TC-030, TC-032, TC-033: the notice
// ---------------------------------------------------------------------------

/// TC-028
#[tokio::test]
async fn tc_028_a_different_policy_leaves_one_command_for_the_device() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;

    let delivered = query(&fx.device_api(), "dev-a", FP_A).await.json();

    let commands = delivered["commands"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let kinds: Vec<(Value, Value)> = commands
        .iter()
        .map(|command| (command["type"].clone(), command["status"].clone()))
        .collect();
    assert_eq!(kinds, [(json!(UPDATE), json!("sent"))], "{delivered}");
}

/// TC-028
#[tokio::test]
async fn tc_028_the_command_has_the_four_fields_and_no_policy() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;

    let delivered = query(&fx.device_api(), "dev-a", FP_A).await.json();

    let command = delivered["commands"][0].clone();
    assert!(
        is_command_object(&command)
            && command.get("mode").is_none()
            && command.get("allowed_numbers").is_none(),
        "{delivered}"
    );
}

/// TC-028
#[tokio::test]
async fn tc_028_a_change_of_region_only_creates_a_command() {
    let fx = Fx::new().await;

    fx.given(&policy("OFF", &[], "PT")).await;

    assert_eq!(fx.pending("dev-a").await.len(), 1);
}

/// TC-028
#[tokio::test]
async fn tc_028_a_change_of_order_only_creates_a_command() {
    let fx = Fx::new().await;
    fx.given(&policy("EXPLICIT_LIST", &[N1, N2], "ES")).await;
    fx.deliver_and_ack().await;

    fx.given(&policy("EXPLICIT_LIST", &[N2, N1], "ES")).await;

    assert_eq!(fx.pending("dev-a").await.len(), 1);
}

/// TC-029
#[tokio::test]
async fn tc_029_two_changes_in_a_row_leave_one_pending_command() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;

    fx.given(&policy("ALL_CONTACTS", &[], "ES")).await;

    assert_eq!(
        (fx.pending("dev-a").await.len(), fx.get_a().await.json()),
        (1, json(&policy("ALL_CONTACTS", &[], "ES")))
    );
}

/// TC-029
#[tokio::test]
async fn tc_029_after_the_ack_a_new_change_creates_a_new_command() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;
    let first = fx.pending("dev-a").await;
    fx.deliver_and_ack().await;

    fx.given(&policy("ALL_CONTACTS", &[], "ES")).await;

    let second = fx.pending("dev-a").await;
    assert!(
        first.len() == 1 && second.len() == 1 && first[0].id != second[0].id,
        "{first:?} {second:?}"
    );
}

/// TC-030
#[tokio::test]
async fn tc_030_the_default_policy_on_a_device_without_one_creates_no_command() {
    let fx = Fx::new().await;

    let changed = fx.put("dev-a", DEFAULT).await.status;

    assert_eq!(
        (changed, fx.db.commands("dev-a").await),
        (StatusCode::OK, vec![])
    );
}

/// TC-030
#[tokio::test]
async fn tc_030_the_same_policy_again_creates_no_command() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;
    fx.deliver_and_ack().await;
    let commands = fx.db.commands("dev-a").await;

    let changed = fx.put("dev-a", &explicit()).await.status;

    assert_eq!(
        (changed, fx.db.commands("dev-a").await),
        (StatusCode::OK, commands)
    );
}

/// TC-032
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tc_032_concurrent_changes_leave_one_pending_command_and_one_policy() {
    let fx = Fx::new().await;
    let bodies: Vec<String> = (0..20)
        .map(|n| policy("EXPLICIT_LIST", &[&format!("+15555550{n:03}")], "ES"))
        .collect();

    let mut tasks = Vec::new();
    for body in &bodies {
        let (panel, body) = (fx.panel(), body.clone());
        tasks.push(tokio::spawn(async move {
            put_policy(&panel, "dev-a", &body).await.status
        }));
    }
    let mut statuses = Vec::new();
    for task in tasks {
        statuses.push(task.await.unwrap());
    }
    let stored = fx.get_a().await.json();

    assert_eq!(
        (
            statuses,
            fx.pending("dev-a").await.len(),
            bodies.iter().any(|body| json(body) == stored)
        ),
        (vec![StatusCode::OK; 20], 1, true)
    );
}

/// TC-033
#[tokio::test]
async fn tc_033_a_pending_policy_command_does_not_stop_a_refresh() {
    let fx = Fx::new().await;
    fx.given(&explicit()).await;

    refresh(&fx.panel(), "dev-a").await;

    assert_eq!(
        fx.db
            .commands_with("dev-a", "REQUEST_LOCATION", "pending")
            .await
            .len(),
        1
    );
}

/// TC-033
#[tokio::test]
async fn tc_033_a_pending_refresh_does_not_stop_a_policy_command() {
    let fx = Fx::new().await;
    refresh(&fx.panel(), "dev-a").await;

    fx.given(&explicit()).await;

    assert_eq!(fx.pending("dev-a").await.len(), 1);
}

// ---------------------------------------------------------------------------
// TC-036: the feature path
// ---------------------------------------------------------------------------

/// TC-036
#[tokio::test]
async fn tc_036_the_panel_changes_the_policy_and_the_device_receives_it() {
    let fx = Fx::new().await;
    let device = fx.device_api();
    let mut steps: Vec<(u8, bool)> = Vec::new();

    steps.push((1, fx.get_a().await.json() == json(DEFAULT)));

    let changed = fx.put("dev-a", &explicit()).await;
    steps.push((
        2,
        changed.status == StatusCode::OK && changed.json() == json(&explicit()),
    ));

    let delivered = query(&device, "dev-a", FP_A).await.json();
    let first = delivered["commands"][0].clone();
    steps.push((3, first["type"] == UPDATE && first["status"] == "sent"));

    steps.push((4, fx.get_a().await.json() == json(&explicit())));

    let acked = ack(
        &device,
        "dev-a",
        FP_A,
        first["id"].as_i64().unwrap_or_default(),
        "ok",
    )
    .await;
    steps.push((
        5,
        acked.status == StatusCode::OK && acked.json()["status"] == "ok",
    ));

    let again = fx.put("dev-a", &explicit()).await;
    steps.push((
        6,
        again.status == StatusCode::OK && again.json() == json(&explicit()),
    ));

    steps.push((
        7,
        query(&device, "dev-a", FP_A).await.json() == json(NO_COMMANDS),
    ));

    let all = policy("ALL_CONTACTS", &[], "ES");
    let changed = fx.put("dev-a", &all).await;
    steps.push((
        8,
        changed.status == StatusCode::OK && changed.json() == json(&all),
    ));

    let delivered = query(&device, "dev-a", FP_A).await.json();
    let second = delivered["commands"][0].clone();
    steps.push((
        9,
        second["type"] == UPDATE
            && second["status"] == "sent"
            && second["id"] != first["id"]
            && fx.get_a().await.json()["mode"] == "ALL_CONTACTS",
    ));

    let failed: Vec<u8> = steps
        .into_iter()
        .filter(|(_, ok)| !ok)
        .map(|(step, _)| step)
        .collect();
    assert_eq!(failed, Vec::<u8>::new());
}

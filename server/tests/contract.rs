//! `server/README.md` as the contract of `POST /telemetry/{device}` for the
//! locator: its example is a valid batch, and it names every rule, limit and
//! status the locator needs.

mod common;

use common::*;
use serde_json::{Value, json};

const ROUTE: &str = "POST /telemetry/{device}";

fn readme() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    std::fs::read_to_string(path).expect("server/README.md is readable")
}

/// The lines of the section whose heading names the route, from the heading
/// to the next heading of the same or a higher level. Lines inside code
/// blocks are never taken as headings.
fn contract_section(text: &str) -> Vec<&str> {
    let mut section = Vec::new();
    let mut level = None;
    let mut in_code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        let heading = (!in_code && line.starts_with('#'))
            .then(|| line.chars().take_while(|c| *c == '#').count());
        match (level, heading) {
            (None, Some(_)) if line.contains(ROUTE) => {
                level = heading;
                section.push(line);
            }
            (Some(open), Some(depth)) if depth <= open => break,
            (Some(_), _) => section.push(line),
            _ => {}
        }
    }
    section
}

/// The first `json` code block of the section.
fn first_json_block(section: &[&str]) -> Option<String> {
    let start = section.iter().position(|line| line.trim() == "```json")?;
    let block: Vec<&str> = section[start + 1..]
        .iter()
        .take_while(|line| line.trim() != "```")
        .copied()
        .collect();
    Some(block.join("\n"))
}

fn ids(example: &Value, list: &str) -> Vec<Value> {
    example[list]
        .as_array()
        .map(|items| items.iter().map(|item| item["id"].clone()).collect())
        .unwrap_or_default()
}

/// TC-064
#[tokio::test]
async fn tc_064_the_documented_example_is_a_valid_batch() {
    let text = readme();
    let section = contract_section(&text);
    assert!(!section.is_empty(), "no README heading names {ROUTE}");
    let example = first_json_block(&section).expect("the section has a json block");
    let parsed: Value = serde_json::from_str(&example).expect("the example is JSON");
    let db = Db::migrated().await;
    db.cli().enrol("phone-1", NAME, FP_A);

    let reply = post(&db.device_router(), "phone-1", Some(FP_A), &example).await;

    assert_eq!(
        (reply.status, reply.json()),
        (
            axum::http::StatusCode::OK,
            json!({ "fixes": ids(&parsed, "fixes"), "samples": ids(&parsed, "samples") })
        )
    );
}

/// TC-065
#[test]
fn tc_065_the_contract_names_every_rule_limit_and_status() {
    let text = readme();
    let section = contract_section(&text);
    let joined = section.join("\n");

    let missing: Vec<&str> = [
        "fixes", "samples", "battery", "charging", "network", "signal", "500", "1 MiB", "200",
        "400", "401", "503",
    ]
    .into_iter()
    .filter(|term| !joined.contains(term))
    .collect();

    assert!(missing.is_empty(), "the {ROUTE} section lacks {missing:?}");
}

/// Whether `line` speaks of sending a request again.
fn speaks_of_resending(line: &str) -> bool {
    let line = line.to_lowercase();
    ["resen", "retr", "send again", "sent again"]
        .iter()
        .any(|word| line.contains(word))
}

/// TC-065
#[test]
fn tc_065_the_contract_says_401_and_503_may_be_resent_and_400_must_not() {
    let text = readme();
    let section = contract_section(&text);
    let resend_lines: Vec<&str> = section
        .iter()
        .copied()
        .filter(|line| speaks_of_resending(line))
        .collect();
    let negated = |line: &str| {
        let line = line.to_lowercase();
        line.contains("not") || line.contains("never") || line.contains("n't")
    };

    let guidance = [
        resend_lines.iter().any(|line| line.contains("401")),
        resend_lines.iter().any(|line| line.contains("503")),
        resend_lines
            .iter()
            .any(|line| line.contains("400") && negated(line)),
    ];

    assert_eq!(
        guidance,
        [true, true, true],
        "retry guidance for [401, 503, 400] in {resend_lines:#?}"
    );
}

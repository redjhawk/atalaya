//! `server/README.md` documents the `ANTI_THEFT_CHANGED` notice and the
//! `anti_theft` tracking state (#238, part of #146). TC-015, TC-020.

fn readme() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    std::fs::read_to_string(path).expect("server/README.md is readable")
}

/// The README cut at every heading (outside code blocks), each part with
/// its heading.
fn sections(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut in_code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        if !in_code && line.starts_with('#') {
            parts.push(String::new());
        }
        let last = parts.last_mut().expect("at least one part");
        last.push_str(line);
        last.push('\n');
    }
    parts
}

/// The text of every section that mentions `term`.
fn sections_with(text: &str, term: &str) -> String {
    sections(text)
        .into_iter()
        .filter(|part| part.contains(term))
        .collect()
}

/// TC-015
#[test]
fn tc_015_the_readme_documents_when_the_notice_is_created_and_what_follows() {
    let text = sections_with(&readme(), "ANTI_THEFT_CHANGED");

    let absent: Vec<&str> = [
        "ANTI_THEFT_CHANGED",
        "activate",
        "renew",
        "deactivate",
        "expir",
        "pending",
        "GET /anti-theft-status/{device}",
        "GET /commands/{device}",
        "201",
    ]
    .into_iter()
    .filter(|term| !text.contains(term))
    .collect();

    assert!(
        !text.is_empty() && absent.is_empty(),
        "the README lacks the notice or {absent:?}"
    );
}

/// TC-020
#[test]
fn tc_020_the_readme_lists_anti_theft_among_the_tracking_states() {
    let text = sections_with(&readme(), "no_permission");

    let absent: Vec<&str> = [
        "`moving`",
        "`still`",
        "`reduced`",
        "`no_permission`",
        "`anti_theft`",
    ]
    .into_iter()
    .filter(|term| !text.contains(term))
    .collect();

    assert!(
        !text.is_empty() && absent.is_empty(),
        "the tracking states of the README lack {absent:?}"
    );
}

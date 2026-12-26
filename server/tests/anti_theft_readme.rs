//! `server/README.md` documents the anti-theft mode routes, objects, rules
//! and codes (#145). TC-042.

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

/// The text of every section that mentions an anti-theft route.
fn anti_theft_text(text: &str) -> String {
    sections(text)
        .into_iter()
        .filter(|part| part.contains("/anti-theft"))
        .collect()
}

const PANEL_ROUTES: [&str; 5] = [
    "POST /anti-theft/{device}/activate",
    "POST /anti-theft/{device}/renew",
    "POST /anti-theft/{device}/deactivate",
    "GET /anti-theft/{device}",
    "GET /anti-theft/{device}/history",
];

const DEVICE_ROUTE: &str = "GET /anti-theft-status/{device}";

/// TC-042
#[test]
fn tc_042_each_anti_theft_route_is_documented_with_its_listener_port() {
    let parts = sections(&readme());
    let documented = |route: &str, port: &str| {
        parts
            .iter()
            .any(|part| part.contains(route) && part.contains(port))
    };

    let absent: Vec<&str> = PANEL_ROUTES
        .iter()
        .filter(|route| !documented(route, "8081"))
        .chain(
            [DEVICE_ROUTE]
                .iter()
                .filter(|route| !documented(route, "8080")),
        )
        .copied()
        .collect();

    assert!(
        absent.is_empty(),
        "undocumented with their port: {absent:?}"
    );
}

/// TC-042
#[test]
fn tc_042_the_readme_documents_the_objects_the_rules_and_the_codes() {
    let text = anti_theft_text(&readme());

    let absent: Vec<&str> = [
        "started_at",
        "ends_at",
        "ended_at",
        "end_reason",
        "events",
        "by",
        "active",
        "ACTIVATED",
        "RENEWED",
        "DEACTIVATED",
        "EXPIRED",
        "panel",
        "server",
        "hour",
        "restart",
        "200",
        "201",
        "401",
        "404",
        "409",
        "503",
    ]
    .into_iter()
    .filter(|term| !text.contains(term))
    .collect();

    assert!(absent.is_empty(), "the README lacks {absent:?}");
}

/// TC-042
#[test]
fn tc_042_every_example_fingerprint_is_one_repeated_hex_digit() {
    let text = readme();

    let real_looking: Vec<&str> = text
        .split(|c: char| !c.is_ascii_hexdigit())
        .filter(|word| word.len() >= 32)
        .filter(|word| {
            let first = word.chars().next().unwrap_or_default();
            !word.chars().all(|c| c == first)
        })
        .collect();

    assert!(
        !anti_theft_text(&text).is_empty() && real_looking.is_empty(),
        "the anti-theft section is missing or a fingerprint looks real: {real_looking:?}"
    );
}

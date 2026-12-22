//! `server/README.md` documents the lock routes, commands, zone and states
//! (#127). TC-081.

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

/// The text of every section that mentions a lock route.
fn lock_text(text: &str) -> String {
    sections(text)
        .into_iter()
        .filter(|part| part.contains("/policies/") || part.contains("/lock-schedules/"))
        .collect()
}

const PANEL_ROUTES: [&str; 5] = [
    "GET /policies/{device}/lock-schedules",
    "PUT /policies/{device}/lock-schedules",
    "POST /policies/{device}/lock",
    "POST /policies/{device}/unlock",
    "GET /policies/{device}/lock-state",
];

const DEVICE_ROUTE: &str = "GET /lock-schedules/{device}";

/// TC-081
#[test]
fn tc_081_each_lock_route_is_documented_with_its_listener_port() {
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

/// TC-081
#[test]
fn tc_081_the_readme_documents_the_commands_the_zone_the_states_and_the_codes() {
    let text = lock_text(&readme());
    let whole = readme();

    let absent: Vec<&str> = [
        "RELOAD_LOCK_SCHEDULES",
        "reason",
        "desired",
        "MANUAL",
        "SCHEDULE",
        "200",
        "201",
        "400",
        "401",
        "404",
        "503",
    ]
    .into_iter()
    .filter(|term| !text.contains(term))
    .chain(
        ["ATALAYA_TIMEZONE", "Europe/Madrid"]
            .into_iter()
            .filter(|term| !whole.contains(term)),
    )
    .collect();

    assert!(absent.is_empty(), "the README lacks {absent:?}");
}

/// TC-081
#[test]
fn tc_081_every_example_fingerprint_is_one_repeated_hex_digit() {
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
        !lock_text(&text).is_empty() && real_looking.is_empty(),
        "the lock section is missing or a fingerprint looks real: {real_looking:?}"
    );
}

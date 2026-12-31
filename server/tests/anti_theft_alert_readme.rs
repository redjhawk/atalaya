//! Documentation and example data of the anti-theft alerts (#242, server
//! part of #151): the server files hold only obvious example numbers, and
//! `server/README.md` documents the routes, objects, number conversion,
//! `RELOAD_ANTI_THEFT` and response codes. TC-072, TC-073.
//! The locator and agent cases TC-050 to TC-071 belong to those components
//! and are tested there, not in the server.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn readme() -> String {
    std::fs::read_to_string(root().join("README.md")).expect("server/README.md is readable")
}

/// Every text file under `dir`, recursively.
fn text_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            text_files(&path, found);
        } else if std::fs::read_to_string(&path).is_ok() {
            found.push(path);
        }
    }
}

/// The digits after the country code of every Spanish or French number
/// written with its prefix (`+34`, `0034`, `+33`, `0033`) in `text`.
fn prefixed_numbers(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut numbers = Vec::new();
    for prefix in ["+34", "+33", "0034", "0033"] {
        for (at, _) in text.match_indices(prefix) {
            if at > 0 && bytes[at - 1].is_ascii_digit() {
                continue;
            }
            let rest = &text[at + prefix.len()..];
            if !rest.starts_with(|c: char| c.is_ascii_digit() || c == ' ') {
                continue;
            }
            let digits: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || matches!(c, ' ' | '.' | '-'))
                .filter(char::is_ascii_digit)
                .collect();
            if !digits.is_empty() {
                numbers.push(format!("{prefix}{digits}"));
            }
        }
    }
    numbers
}

/// An obvious example: at most one digit other than `0` and `1` after the
/// country code (`+34600000000`, `+34611111111`, `+33100000000`).
fn is_example(number: &str) -> bool {
    let digits = number.trim_start_matches(['+', '0']);
    let digits = &digits[2.min(digits.len())..];
    digits.chars().filter(|c| !matches!(c, '0' | '1')).count() <= 1
}

/// TC-072
#[test]
fn tc_072_the_server_files_hold_only_example_numbers() {
    let mut files = Vec::new();
    for dir in ["src", "tests", "static", "migrations"] {
        text_files(&root().join(dir), &mut files);
    }
    files.push(root().join("README.md"));

    let mut real_looking = Vec::new();
    let mut seen = 0;
    for path in &files {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        for number in prefixed_numbers(&text) {
            seen += 1;
            if !is_example(&number) {
                real_looking.push((path.display().to_string(), number));
            }
        }
    }

    assert!(
        seen > 0 && real_looking.is_empty(),
        "{seen} numbers seen; not obvious examples: {real_looking:#?}"
    );
}

/// TC-072: the scan itself tells an example from a real-looking number.
#[test]
fn tc_072_the_scan_flags_a_real_looking_number() {
    // Built from pieces so that this file holds no such number itself.
    let text = format!("{}{}", "+3", "4 612 345 678 and +33600000000");

    let flagged: Vec<String> = prefixed_numbers(&text)
        .into_iter()
        .filter(|number| !is_example(number))
        .collect();

    assert_eq!(flagged, vec![format!("{}{}", "+3", "4612345678")]);
}

/// TC-073
#[test]
fn tc_073_the_readme_documents_the_alert_routes_objects_conversion_command_and_codes() {
    let text = readme();

    let absent: Vec<&str> = [
        "GET /anti-theft/{device}/alert-numbers",
        "PUT /anti-theft/{device}/alert-numbers",
        "GET /anti-theft/{device}/alerts",
        "GET /anti-theft-mode/{device}",
        "GET /anti-theft-alerts/{device}",
        "POST /anti-theft-alerts/{device}/results",
        "RELOAD_ANTI_THEFT",
        "device_name",
        "recipients",
        "not_sent_offline",
        "no_service",
        "600 000 000",
        "+34600000000",
        "+33600000000",
        "0033",
        "invalid alert numbers",
        "invalid result",
        "event not found",
        "unauthorized",
        "database unavailable",
        "400",
        "401",
        "404",
        "503",
    ]
    .into_iter()
    .filter(|term| !text.contains(term))
    .collect();

    assert!(absent.is_empty(), "the README lacks {absent:?}");
}

/// TC-073: each alert route is documented next to its listener.
#[test]
fn tc_073_the_readme_names_the_listener_of_each_alert_route() {
    let text = readme();
    let line_of = |route: &str| {
        text.lines()
            .find(|line| line.contains(route))
            .unwrap_or_default()
            .to_ascii_lowercase()
    };

    let wrong: Vec<&str> = [
        ("GET /anti-theft/{device}/alert-numbers", "panel"),
        ("GET /anti-theft/{device}/alerts", "panel"),
        ("GET /anti-theft-alerts/{device}", "device"),
        ("POST /anti-theft-alerts/{device}/results", "device"),
    ]
    .into_iter()
    .filter(|(route, listener)| !line_of(route).contains(listener))
    .map(|(route, _)| route)
    .collect();

    assert!(wrong.is_empty(), "no listener next to {wrong:?}");
}

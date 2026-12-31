//! `server/README.md` documents the device information (#263, server part
//! of #204), and every example value of this change is an obvious fake.
//! TC-066, TC-067.

use std::path::{Path, PathBuf};

fn server_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn readme() -> String {
    std::fs::read_to_string(server_dir().join("README.md")).expect("server/README.md is readable")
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

/// The text of every section that mentions the device information.
fn device_info_text(text: &str) -> String {
    sections(text)
        .into_iter()
        .filter(|part| part.contains("device-info") || part.contains("REQUEST_DEVICE_INFO"))
        .collect()
}

const PANEL_ROUTES: [&str; 3] = [
    "POST /anti-theft/{device}/device-info/request",
    "GET /anti-theft/{device}/device-info",
    "GET /anti-theft/{device}/device-info/replies",
];

const DEVICE_ROUTE: &str = "POST /device-info/{device}/replies";

/// TC-066
#[test]
fn tc_066_each_device_info_route_is_documented_with_its_listener_port() {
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

/// TC-066
#[test]
fn tc_066_the_readme_documents_the_rules_fields_and_codes() {
    let text = device_info_text(&readme());

    let absent: Vec<&str> = [
        "REQUEST_DEVICE_INFO",
        "request_id",
        "activation_id",
        "pending",
        "answered",
        "error",
        "Pedir información",
        "battery",
        "network",
        "operator",
        "sim",
        "iccid",
        "number",
        "imei",
        "expire",
        "SMS",
        "200",
        "201",
        "400",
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

/// The test and documentation files of this change.
fn change_files() -> Vec<PathBuf> {
    let tests = server_dir().join("tests");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&tests)
        .expect("server/tests is readable")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("device_info"))
        })
        .collect();
    files.push(tests.join("common").join("device_info.rs"));
    files.push(server_dir().join("README.md"));
    files
}

/// The runs of ASCII digits of `text` that are exactly `len` long.
fn digit_runs(text: &str, len: usize) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|run| run.len() == len)
        .map(str::to_string)
        .collect()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// TC-067
#[test]
fn tc_067_every_15_digit_number_is_the_example_imei() {
    let mut real_looking = Vec::new();
    for path in change_files() {
        for run in digit_runs(&read(&path), 15) {
            if run != "000000000000000" {
                real_looking.push((path.display().to_string(), run));
            }
        }
    }

    assert!(real_looking.is_empty(), "{real_looking:?}");
}

/// TC-067
#[test]
fn tc_067_every_fingerprint_like_value_is_one_repeated_hex_digit() {
    let mut real_looking = Vec::new();
    for path in change_files() {
        let text = read(&path);
        for word in text.split(|c: char| !c.is_ascii_hexdigit()) {
            let first = word.chars().next().unwrap_or_default();
            if word.len() >= 32 && !word.chars().all(|c| c == first) {
                real_looking.push((path.display().to_string(), word.to_string()));
            }
        }
    }

    assert!(real_looking.is_empty(), "{real_looking:?}");
}

/// TC-067
#[test]
fn tc_067_the_readme_uses_the_example_iccid_and_number() {
    let text = device_info_text(&readme());

    assert!(
        text.contains("8900000000000000000") && text.contains("+15555550101"),
        "the README must use the example ICCID and number"
    );
}

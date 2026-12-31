//! Documentation and example data of the anti-theft alarm (#259, server
//! part of #199): `server/README.md` documents the routes with their
//! listener, the commands, statuses, stop reasons, the 15 minutes, the
//! absence of SMS and calls, and the response codes; the new test files and
//! the README section hold only fake data. TC-053, TC-054.

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn readme() -> String {
    std::fs::read_to_string(root().join("README.md")).expect("server/README.md is readable")
}

/// The README section of the alarm: from the first heading that names the
/// alarm to the next heading of the same or a higher level.
fn alarm_section() -> String {
    let text = readme();
    let mut lines = text.lines();
    let mut level = 0;
    let mut section = Vec::new();
    for line in lines.by_ref() {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && line.to_lowercase().contains("alarm") {
            level = hashes;
            section.push(line);
            break;
        }
    }
    for line in lines {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && hashes <= level && line[hashes..].starts_with(' ') {
            break;
        }
        section.push(line);
    }
    section.join("\n")
}

/// TC-053
#[test]
fn tc_053_the_readme_documents_the_alarm_routes_commands_states_and_codes() {
    let text = alarm_section();

    let absent: Vec<&str> = [
        "POST /anti-theft/{device}/alarm/sound",
        "POST /anti-theft/{device}/alarm/stop",
        "GET /anti-theft/{device}/alarm",
        "GET /anti-theft/{device}/alarms",
        "POST /anti-theft-alarm/{device}/reports",
        "SOUND_ALARM",
        "STOP_ALARM",
        "alarm_id",
        "pending",
        "ringing",
        "stopped",
        "error",
        "panel",
        "timeout",
        "pin",
        "mode_ended",
        "expired_undelivered",
        "STOPPED",
        "PIN_FAILED",
        "15",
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

    assert!(absent.is_empty(), "the alarm section lacks {absent:?}");
}

/// TC-053: the section says the alarm makes no call either.
#[test]
fn tc_053_the_readme_says_the_alarm_sends_no_sms_and_makes_no_call() {
    let text = alarm_section().to_lowercase();

    assert!(
        text.contains("sms") && (text.contains("call") || text.contains("llamada")),
        "the alarm section states neither SMS nor calls"
    );
}

/// TC-053: each alarm route is documented next to its listener.
#[test]
fn tc_053_the_readme_names_the_listener_of_each_alarm_route() {
    let text = alarm_section();
    let line_of = |route: &str| {
        text.lines()
            .find(|line| line.contains(route))
            .unwrap_or_default()
            .to_ascii_lowercase()
    };

    let wrong: Vec<&str> = [
        ("POST /anti-theft/{device}/alarm/sound", "panel"),
        ("POST /anti-theft/{device}/alarm/stop", "panel"),
        ("GET /anti-theft/{device}/alarm", "panel"),
        ("GET /anti-theft/{device}/alarms", "panel"),
        ("POST /anti-theft-alarm/{device}/reports", "device"),
    ]
    .into_iter()
    .filter(|(route, listener)| !line_of(route).contains(listener))
    .map(|(route, _)| route)
    .collect();

    assert!(wrong.is_empty(), "no listener next to {wrong:?}");
}

// ---------------------------------------------------------------------------
// TC-054
// ---------------------------------------------------------------------------

/// The files this change adds: its test files and helper, by name.
fn new_files() -> Vec<(String, String)> {
    let mut files = Vec::new();
    let tests = root().join("tests");
    for entry in std::fs::read_dir(&tests)
        .expect("tests/ is readable")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("anti_theft_alarm_") && name.ends_with(".rs") {
            files.push(entry.path());
        }
    }
    files.push(tests.join("common").join("alarm.rs"));
    files
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("the file is readable");
            (path.display().to_string(), text)
        })
        .collect()
}

/// Every file of the scan: the new files and the README section.
fn scanned() -> Vec<(String, String)> {
    let mut files = new_files();
    files.push(("README.md (alarm section)".to_string(), alarm_section()));
    files
}

/// Runs of hex digits of 32 or more that are not one repeated digit.
fn real_looking_fingerprints(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_hexdigit() {
            run.push(c);
            continue;
        }
        let first = run.chars().next();
        if run.len() >= 32 && !run.chars().all(|d| Some(d) == first) {
            found.push(run.clone());
        }
        run.clear();
    }
    found
}

/// Numbers written with digits only (underscores between digits removed).
fn numbers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut run = String::new();
    let mut previous = ' ';
    for c in text.chars().chain(std::iter::once(' ')) {
        let separator = c == '_' && previous.is_ascii_digit();
        if c.is_ascii_digit() || (c == '.' && !run.is_empty()) {
            run.push(c);
        } else if !separator {
            if !run.is_empty() {
                found.push(run.trim_end_matches('.').to_string());
            }
            run.clear();
        }
        previous = c;
    }
    found
}

/// Epoch-ms looking numbers (13 digits) outside the `1700000000000` family.
fn foreign_times(text: &str) -> Vec<String> {
    numbers(text)
        .into_iter()
        .filter(|number| !number.contains('.'))
        .filter(|number| number.len() == 13 && !number.starts_with("1700"))
        .collect()
}

/// Decimal numbers with four or more decimals, as coordinates are written.
fn coordinates(text: &str) -> Vec<String> {
    numbers(text)
        .into_iter()
        .filter(|number| {
            number
                .split_once('.')
                .is_some_and(|(_, decimals)| decimals.len() >= 4)
        })
        .collect()
}

/// Web addresses other than the loopback and `example` ones.
fn hostnames(text: &str) -> Vec<String> {
    let scheme = ["http", "://"].concat();
    let secure = ["https", "://"].concat();
    let mut found = Vec::new();
    for prefix in [secure, scheme] {
        for (at, _) in text.match_indices(&prefix) {
            let rest = &text[at + prefix.len()..];
            let host: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
                .collect();
            let fake = host.is_empty()
                || host == "localhost"
                || host.starts_with("127.")
                || host.ends_with("example")
                || host.contains("example.");
            if !fake {
                found.push(host);
            }
        }
    }
    for tld in [".com", ".net", ".org", ".io"] {
        for (at, _) in text.match_indices(tld) {
            let before = &text[..at];
            let name: String = before
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
                .collect();
            let after = text[at + tld.len()..].chars().next().unwrap_or(' ');
            if !name.is_empty() && !after.is_ascii_alphanumeric() && !name.contains("elpmaxe") {
                found.push(format!("{}{tld}", name.chars().rev().collect::<String>()));
            }
        }
    }
    found
}

/// Device ids in the alarm and report paths that are not fake.
fn foreign_devices(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for prefix in ["/anti-theft/", "/anti-theft-alarm/", "/anti-theft-mode/"] {
        for (at, _) in text.match_indices(prefix) {
            let id: String = text[at + prefix.len()..]
                .chars()
                .take_while(|c| !matches!(c, '/' | '"' | '`' | ' ' | ')' | '\n' | '?'))
                .collect();
            let fake =
                id.is_empty() || id.starts_with("dev-") || id.starts_with('{') || id == "ghost";
            if !fake {
                found.push(id);
            }
        }
    }
    found
}

/// TC-054
#[test]
fn tc_054_the_new_files_and_the_readme_section_hold_only_fake_data() {
    let mut problems = Vec::new();
    for (name, text) in scanned() {
        for value in real_looking_fingerprints(&text) {
            problems.push((name.clone(), "fingerprint", value));
        }
        for value in foreign_times(&text) {
            problems.push((name.clone(), "time", value));
        }
        for value in coordinates(&text) {
            problems.push((name.clone(), "coordinates", value));
        }
        for value in hostnames(&text) {
            problems.push((name.clone(), "hostname", value));
        }
        for value in foreign_devices(&text) {
            problems.push((name.clone(), "device", value));
        }
    }

    assert!(problems.is_empty(), "not fake data: {problems:#?}");
}

/// TC-054: the scan covers the new test files and finds the README section.
#[test]
fn tc_054_the_scan_covers_the_new_files_and_the_readme_section() {
    let names: Vec<String> = new_files()
        .into_iter()
        .map(|(name, _)| name.rsplit('/').next().unwrap_or_default().to_string())
        .collect();
    let section = alarm_section();

    assert_eq!(
        (
            names.iter().any(|name| name == "anti_theft_alarm_sound.rs"),
            names.iter().any(|name| name == "alarm.rs"),
            section.contains("1700000000000") || section.contains("dev-a"),
        ),
        (true, true, true)
    );
}

/// TC-054: the scan itself tells fake data from real-looking data.
#[test]
fn tc_054_the_scan_flags_real_looking_values() {
    // Built from pieces so that this file holds no such value itself.
    let fingerprint = ["0123456789abcdef"; 4].concat();
    let time = ["1794", "999600000"].concat();
    let place = ["40.", "4168"].concat();
    let host = ["tracker", ".com"].concat();
    let path = ["/anti-theft/", "phone-x", "/alarm"].concat();
    let text = format!("{fingerprint} {time} {place} {host} {path}");

    assert_eq!(
        (
            real_looking_fingerprints(&text).len(),
            foreign_times(&text).len(),
            coordinates(&text).len(),
            hostnames(&text).len(),
            foreign_devices(&text).len()
        ),
        (1, 1, 1, 1, 1)
    );
}

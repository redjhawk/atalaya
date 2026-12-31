//! TC-016 (#131): the contact photo and the call policy routes are
//! documented in the server README, with fake example values only.

fn readme() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap()
}

/// The text from the heading that contains `title` to the next heading of
/// the same or a higher level; empty when there is no such heading.
fn section(text: &str, title: &str) -> String {
    let mut lines = text.lines();
    let Some(level) = lines
        .by_ref()
        .find(|line| line.starts_with('#') && line.contains(title))
        .map(|line| line.chars().take_while(|c| *c == '#').count())
    else {
        return String::new();
    };
    lines
        .take_while(|line| {
            let hashes = line.chars().take_while(|c| *c == '#').count();
            hashes == 0 || hashes > level
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// TC-016
#[test]
fn tc_016_readme_documents_the_contact_sync_route_and_its_statuses() {
    let text = section(&readme(), "POST /contacts/{device}/sync");
    let missing: Vec<&str> = ["200", "400", "401", "503", "5000"]
        .into_iter()
        .filter(|needle| !text.contains(needle))
        .collect();

    assert_eq!(missing, Vec::<&str>::new(), "{text}");
}

/// TC-016
#[test]
fn tc_016_readme_states_that_no_call_log_is_kept() {
    let text = readme().to_lowercase();

    assert!(text.contains("no call log"));
}

/// TC-016
#[test]
fn tc_016_readme_documents_the_call_policy_routes() {
    let text = readme();
    let missing: Vec<&str> = [
        "GET /policies/{device}/call",
        "PUT /policies/{device}/call",
        "UPDATE_CALL_POLICY",
        "OFF",
        "ALL_CONTACTS",
        "EXPLICIT_LIST",
        "`ES`",
        "1000",
    ]
    .into_iter()
    .filter(|needle| !text.contains(needle))
    .collect();

    assert_eq!(missing, Vec::<&str>::new());
}

/// TC-016
#[test]
fn tc_016_readme_phone_numbers_are_fake_examples() {
    let text = readme();
    let numbers: Vec<String> = text
        .match_indices('+')
        .map(|(at, _)| {
            text[at + 1..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .filter(|digits| digits.len() >= 6)
        .filter(|digits| !digits.starts_with("1555555"))
        // The anti-theft alert example numbers (FR-ANTIALERT-010).
        .filter(|digits| !["34600000000", "33600000000", "34611111111"].contains(&digits.as_str()))
        .collect();

    assert_eq!(numbers, Vec::<String>::new());
}

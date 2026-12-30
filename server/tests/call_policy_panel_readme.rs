//! TC-064 (#135): the call policy page and its panel routes are documented
//! in the server README, with fake example values only.

fn readme() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap()
}

/// The text from the first heading that contains `title` to the next
/// heading of the same or a higher level; empty when there is none.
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

fn absent<'a>(text: &str, needles: &[&'a str]) -> Vec<&'a str> {
    needles
        .iter()
        .copied()
        .filter(|needle| !text.contains(needle))
        .collect()
}

/// TC-064
#[test]
fn tc_064_readme_names_the_page_and_the_panel_routes() {
    let missing = absent(
        &readme(),
        &[
            "GET /call-policy/{device}",
            "GET /policies/{device}/call-state",
            "GET /contacts/{device}",
            "GET /policies/{device}/call",
        ],
    );

    assert_eq!(missing, Vec::<&str>::new());
}

/// TC-064
#[test]
fn tc_064_readme_documents_the_state_route() {
    let text = section(&readme(), "GET /policies/{device}/call-state");
    let missing = absent(
        &text,
        &[
            "panel", "state", "last_ack", "null", "NONE", "PENDING", "APPLIED", "ERROR", "200",
            "404", "503",
        ],
    );

    assert_eq!(missing, Vec::<&str>::new(), "{text}");
}

/// TC-064
#[test]
fn tc_064_readme_documents_the_photo_route() {
    let text = section(&readme(), "GET /contacts/{device}");
    let missing = absent(
        &text,
        &[
            "panel",
            "synced_at",
            "contacts",
            "null",
            "200",
            "404",
            "503",
        ],
    );

    assert_eq!(missing, Vec::<&str>::new(), "{text}");
}

/// TC-064
#[test]
fn tc_064_readme_says_the_policy_read_is_on_both_listeners() {
    let text = readme();
    let lower = text.to_lowercase();

    assert!(
        text.contains("GET /policies/{device}/call")
            && lower.contains("panel")
            && lower.contains("device api")
    );
}

/// TC-064
#[test]
fn tc_064_readme_phone_numbers_are_fake_examples() {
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

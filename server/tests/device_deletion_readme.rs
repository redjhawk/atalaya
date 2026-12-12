//! TC-028 and TC-029 (#117): the deletion route is documented in the server
//! README, and the Cloudflare revocation in the operations guide.

fn readme() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap()
}

fn operations() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/OPERATIONS.md"
    ))
    .unwrap()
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

/// TC-028
#[test]
fn tc_028_readme_names_the_route_its_listener_and_every_status() {
    let text = readme();
    let missing: Vec<&str> = [
        "POST /devices/{device}/delete",
        "8081",
        "204",
        "404",
        "409",
        "503",
        "device not found",
        "device not deletable",
        "database unavailable",
    ]
    .into_iter()
    .filter(|needle| !text.contains(needle))
    .collect();

    assert_eq!(missing, Vec::<&str>::new());
}

/// TC-028
#[test]
fn tc_028_readme_states_the_7_day_rule_and_that_exactly_7_days_is_not_enough() {
    let text = readme().to_lowercase();

    assert!(
        text.contains("7 days") && text.contains("exactly 7 days"),
        "the README states the 7-day rule and its boundary"
    );
}

/// TC-028
#[test]
fn tc_028_readme_says_what_a_deletion_removes() {
    let section = section(&readme(), "/delete").to_lowercase();
    let missing: Vec<&str> = ["fixes", "samples", "commands"]
        .into_iter()
        .filter(|needle| !section.contains(needle))
        .collect();

    assert_eq!(missing, Vec::<&str>::new(), "{section}");
}

/// TC-028
#[test]
fn tc_028_readme_documents_the_deletable_field_of_the_list() {
    assert!(readme().contains("`deletable`"));
}

/// TC-028
#[test]
fn tc_028_readme_fingerprints_are_one_repeated_character() {
    let text = readme();
    let bytes = text.as_bytes();
    let mut real = Vec::new();
    let mut start = None;
    for (at, byte) in bytes.iter().chain(std::iter::once(&b' ')).enumerate() {
        if byte.is_ascii_hexdigit() {
            start.get_or_insert(at);
        } else if let Some(from) = start.take() {
            let run = &text[from..at];
            if run.len() >= 32 && run.chars().any(|c| c != run.chars().next().unwrap()) {
                real.push(run.to_string());
            }
        }
    }

    assert_eq!(real, Vec::<String>::new());
}

/// TC-029
#[test]
fn tc_029_operations_says_deletion_does_not_revoke_the_cloudflare_certificate() {
    let section = section(&operations(), "Retirar un device").to_lowercase();

    assert!(
        section.contains("cloudflare") && section.contains("revoca") && section.contains("supr"),
        "docs/OPERATIONS.md has a «Retirar un device» section about Cloudflare: {section:?}"
    );
}

/// TC-029
#[test]
fn tc_029_operations_lists_the_manual_revocation_steps() {
    let section = section(&operations(), "Retirar un device");
    let steps = section
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            line.starts_with("1.") || line.starts_with("2.") || line.starts_with("- ")
        })
        .count();

    assert!(steps >= 2, "the section lists the steps: {section:?}");
}

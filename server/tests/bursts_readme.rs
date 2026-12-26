//! TC-043 (#155): the burst routes are documented in the server README,
//! with fake example values only.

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

/// The burst intake section.
fn bursts() -> String {
    section(&readme(), "POST /bursts/{device}")
}

/// The needles missing from the burst section.
fn missing(needles: &[&'static str]) -> Vec<&'static str> {
    let text = bursts();
    needles
        .iter()
        .copied()
        .filter(|needle| !text.contains(needle))
        .collect()
}

/// The burst section, lowercased.
fn lower() -> String {
    bursts().to_lowercase()
}

/// TC-043
#[test]
fn tc_043_readme_has_a_section_for_both_burst_routes() {
    assert_eq!(
        missing(&[
            "POST /bursts/{device}",
            "PUT /bursts/{device}/{burst}/{file}"
        ]),
        Vec::<&str>::new()
    );
}

/// TC-043
#[test]
fn tc_043_readme_says_the_routes_are_on_the_device_listener_and_404_on_the_panel() {
    let text = lower();
    assert!(
        text.contains("8080") && text.contains("panel") && text.contains("404"),
        "{text}"
    );
}

/// TC-043
#[test]
fn tc_043_readme_says_identity_comes_from_the_fingerprint_header() {
    let text = lower();
    assert!(
        text.contains("fingerprint") && text.contains("header"),
        "{text}"
    );
}

/// TC-043
#[test]
fn tc_043_readme_says_to_register_before_uploading_files() {
    let text = lower();
    assert!(
        text.contains("register") && text.contains("first"),
        "{text}"
    );
}

/// TC-043
#[test]
fn tc_043_readme_documents_the_registration_fields_and_the_id_rule() {
    assert_eq!(
        missing(&["`id`", "`ts`", "`fix`", "64", "A-Z", "a-z", "0-9"]),
        Vec::<&str>::new()
    );
}

/// TC-043
#[test]
fn tc_043_readme_documents_the_64_kib_limit() {
    assert_eq!(missing(&["64 KiB"]), Vec::<&str>::new());
}

/// TC-043
#[test]
fn tc_043_readme_documents_the_file_names_and_types() {
    assert_eq!(
        missing(&[
            "front_photo",
            "back_photo",
            "audio",
            "image/jpeg",
            "audio/mp4"
        ]),
        Vec::<&str>::new()
    );
}

/// TC-043
#[test]
fn tc_043_readme_documents_the_file_size_limits() {
    let text = lower();
    assert!(text.contains("1 byte") && text.contains("10 mib"), "{text}");
}

/// TC-043
#[test]
fn tc_043_readme_documents_the_success_body_and_the_files_order() {
    let text = bursts().replace(' ', "");
    assert_eq!(missing(&["`files`", "200"]), Vec::<&str>::new());
    assert!(
        text.contains(r#"["front_photo","back_photo","audio"]"#),
        "the fixed order is shown: {text}"
    );
}

/// TC-043
#[test]
fn tc_043_readme_says_a_repeated_request_changes_nothing() {
    let text = lower();
    assert!(
        text.contains("repeat") && text.contains("changes nothing"),
        "{text}"
    );
}

/// TC-043
#[test]
fn tc_043_readme_documents_every_error_status() {
    assert_eq!(
        missing(&["400", "401", "404", "413", "415", "503"]),
        Vec::<&str>::new()
    );
}

/// The lines of the burst section that mention `status`.
fn lines_with(status: &str) -> String {
    bursts()
        .lines()
        .filter(|line| line.contains(status))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase()
}

/// TC-043
#[test]
fn tc_043_readme_says_which_errors_are_worth_repeating() {
    let wrong: Vec<&str> = [
        ("401", true),
        ("503", true),
        ("400", false),
        ("413", false),
        ("415", false),
    ]
    .into_iter()
    .filter(|(status, retry)| {
        let lines = lines_with(status);
        let says_no = lines.contains("not repeat");
        let says_yes = lines.contains("repeat") && !says_no;
        if *retry { !says_yes } else { !says_no }
    })
    .map(|(status, _)| status)
    .collect();

    assert_eq!(wrong, Vec::<&str>::new());
}

/// TC-043
#[test]
fn tc_043_readme_says_a_404_is_repeated_after_registering() {
    let lines = lines_with("404");
    assert!(
        lines.contains("register") && lines.contains("repeat"),
        "{lines}"
    );
}

/// TC-043
#[test]
fn tc_043_readme_burst_examples_are_fake() {
    let text = bursts();
    let fingerprints: Vec<&str> = text
        .split(|c: char| !c.is_ascii_hexdigit())
        .filter(|word| word.len() == 64)
        .filter(|word| !word.chars().all(|c| c == word.chars().next().unwrap()))
        .collect();

    assert_eq!(fingerprints, Vec::<&str>::new());
    assert!(!text.contains("https://"), "{text}");
}

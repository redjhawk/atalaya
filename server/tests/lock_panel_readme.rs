//! `server/README.md` documents the lock page and the `last_command` field
//! of the lock state (#130). TC-023.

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

/// TC-023
#[test]
fn tc_023_the_readme_documents_the_lock_page_with_its_listener() {
    let documented = sections(&readme())
        .iter()
        .any(|part| part.contains("/lock/{device}") && part.contains("8081"));

    assert!(
        documented,
        "no section documents /lock/{{device}} with 8081"
    );
}

/// TC-023
#[test]
fn tc_023_the_readme_documents_last_command_in_the_lock_state() {
    let parts = sections(&readme());
    let section = parts
        .iter()
        .find(|part| part.contains("lock-state") && part.contains("last_command"));

    let absent: Vec<&str> = match section {
        Some(text) => ["acked_at", "created_at", "null"]
            .into_iter()
            .filter(|term| !text.contains(term))
            .collect(),
        None => vec!["a lock-state section with last_command"],
    };

    assert!(absent.is_empty(), "the README lacks {absent:?}");
}

/// TC-023
#[test]
fn tc_023_the_readme_documents_the_ten_second_refresh_of_the_lock_page() {
    let documented = sections(&readme())
        .iter()
        .any(|part| part.contains("/lock/{device}") && part.contains("10 s"));

    assert!(documented, "the lock page section does not mention 10 s");
}

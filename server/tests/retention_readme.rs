//! TC-020: the server README documents the retention.

fn readme() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap()
}

/// The cells of the configuration table row of `ATALAYA_RETENTION_HOURS`.
fn retention_row() -> Vec<String> {
    readme()
        .lines()
        .find(|line| line.starts_with("| `ATALAYA_RETENTION_HOURS` |"))
        .map(|line| {
            line.trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// TC-020
#[test]
fn tc_020_readme_documents_the_retention_variable_default_and_range() {
    let text = readme();
    let missing: Vec<&str> = ["ATALAYA_RETENTION_HOURS", "168", "87600"]
        .into_iter()
        .filter(|needle| !text.contains(needle))
        .collect();

    assert_eq!(missing, Vec::<&str>::new());
}

/// TC-020
#[test]
fn tc_020_readme_gives_168_as_the_default_of_the_retention_variable() {
    assert_eq!(retention_row().get(1).map(String::as_str), Some("`168`"));
}

/// TC-020
#[test]
fn tc_020_readme_says_the_default_is_7_days() {
    assert!(readme().contains("7 days"));
}

/// TC-020
#[test]
fn tc_020_readme_no_longer_says_the_default_retention_is_24_hours() {
    assert!(!readme().to_lowercase().contains("24 hours"));
}

/// TC-020
#[test]
fn tc_020_readme_no_longer_says_ids_are_recognised_forever() {
    assert!(!readme().to_lowercase().contains("forever"));
}

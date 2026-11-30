//! TC-020: the server README documents the retention.

fn readme() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap()
}

/// TC-020
#[test]
fn tc_020_readme_documents_the_retention_variable_default_and_range() {
    let text = readme();
    let missing: Vec<&str> = ["ATALAYA_RETENTION_HOURS", "24", "87600"]
        .into_iter()
        .filter(|needle| !text.contains(needle))
        .collect();

    assert_eq!(missing, Vec::<&str>::new());
}

/// TC-020
#[test]
fn tc_020_readme_no_longer_says_ids_are_recognised_forever() {
    assert!(!readme().to_lowercase().contains("forever"));
}

//! TC-037, TC-038 (#267, server part of #156): the burst panel routes are
//! documented in the server README, and the new tests, fixtures and README
//! section hold fake data only.

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn readme() -> String {
    std::fs::read_to_string(format!("{ROOT}/README.md")).unwrap()
}

/// The text from the heading that contains `title` to the next heading of
/// the same or a higher level, heading included; empty when there is none.
fn section(text: &str, title: &str) -> String {
    let mut lines = text.lines();
    let Some(heading) = lines
        .by_ref()
        .find(|line| line.starts_with('#') && line.contains(title))
    else {
        return String::new();
    };
    let level = heading.chars().take_while(|c| *c == '#').count();
    let body: Vec<&str> = lines
        .take_while(|line| {
            let hashes = line.chars().take_while(|c| *c == '#').count();
            hashes == 0 || hashes > level
        })
        .collect();
    format!("{heading}\n{}", body.join("\n"))
}

/// The burst panel section.
fn captures() -> String {
    section(&readme(), "GET /anti-theft-captures/{device}")
}

fn lower() -> String {
    captures().to_lowercase()
}

/// The needles missing from the section.
fn missing(needles: &[&'static str]) -> Vec<&'static str> {
    let text = captures();
    needles
        .iter()
        .copied()
        .filter(|needle| !text.contains(needle))
        .collect()
}

/// The lines of the section that contain `needle`, lowercased.
fn lines_with(needle: &str) -> String {
    captures()
        .lines()
        .filter(|line| line.contains(needle))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase()
}

/// TC-037
#[test]
fn tc_037_readme_has_a_section_naming_the_three_routes() {
    assert_eq!(
        missing(&[
            "GET /anti-theft/{device}/bursts",
            "/{burst}/{file}",
            "GET /anti-theft-captures/{device}"
        ]),
        Vec::<&str>::new()
    );
}

/// TC-037
#[test]
fn tc_037_readme_says_the_routes_are_on_the_panel_listener_8081_only() {
    let text = lower();
    assert!(
        text.contains("8081") && text.contains("panel") && text.contains("404"),
        "{text}"
    );
}

/// TC-037
#[test]
fn tc_037_readme_documents_the_list_fields() {
    assert_eq!(
        missing(&["`id`", "`ts`", "`received_at`", "`fix`", "`files`"]),
        Vec::<&str>::new()
    );
}

/// TC-037
#[test]
fn tc_037_readme_documents_the_order() {
    let text = lower();
    assert!(
        text.contains("descending") && text.contains("received_at"),
        "{text}"
    );
}

/// TC-037
#[test]
fn tc_037_readme_documents_the_file_types() {
    assert_eq!(missing(&["image/jpeg", "audio/mp4"]), Vec::<&str>::new());
}

/// TC-037
#[test]
fn tc_037_readme_documents_no_store_and_nosniff() {
    assert_eq!(missing(&["no-store", "nosniff"]), Vec::<&str>::new());
}

/// TC-037
#[test]
fn tc_037_readme_documents_200_404_and_503() {
    assert_eq!(missing(&["200", "404", "503"]), Vec::<&str>::new());
}

/// TC-037
#[test]
fn tc_037_readme_gives_the_causes_of_404() {
    let lines = lines_with("404");
    assert!(
        lines.contains("unknown device") && lines.contains("not yet received"),
        "{lines}"
    );
}

/// TC-037
#[test]
fn tc_037_readme_gives_the_cause_of_503() {
    let lines = lines_with("503");
    assert!(lines.contains("database"), "{lines}");
}

/// TC-037
#[test]
fn tc_037_readme_says_login_and_its_redirect_belong_to_the_edge() {
    let text = lower();
    assert!(
        text.contains("login") && text.contains("redirect") && text.contains("edge"),
        "{text}"
    );
}

/// TC-037
#[test]
fn tc_037_readme_has_the_deployment_check_of_an_unauthenticated_request() {
    let text = lower();
    assert!(
        text.contains("unauthenticated") && text.contains("does not reach the server"),
        "{text}"
    );
}

/// The words of `text` that look like a real certificate fingerprint: 40
/// or more hex digits not all the same.
fn long_hex(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_hexdigit())
        .filter(|word| word.len() >= 40)
        .filter(|word| !word.chars().all(|c| c == word.chars().next().unwrap()))
        .map(str::to_string)
        .collect()
}

/// The new test files of this change and their fixture module.
fn new_test_sources() -> Vec<(String, String)> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(format!("{ROOT}/tests")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("burst_panel") && name.ends_with(".rs") {
            files.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
    let fixture = format!("{ROOT}/tests/common/burst_panel.rs");
    files.push((
        "common/burst_panel.rs".to_string(),
        std::fs::read_to_string(fixture).unwrap(),
    ));
    files.sort();
    files
}

/// TC-038
#[test]
fn tc_038_the_new_tests_and_the_readme_section_have_no_real_fingerprint() {
    let mut found: Vec<(String, Vec<String>)> = new_test_sources()
        .into_iter()
        .map(|(name, text)| (name, long_hex(&text)))
        .filter(|(_, words)| !words.is_empty())
        .collect();
    let readme = long_hex(&captures());
    if !readme.is_empty() {
        found.push(("README section".to_string(), readme));
    }

    assert_eq!(found, vec![]);
}

/// TC-038
#[test]
fn tc_038_the_new_tests_and_the_readme_section_name_no_host() {
    let mut texts = new_test_sources();
    texts.push(("README section".to_string(), captures()));

    let hosts: Vec<(String, String)> = texts
        .iter()
        .flat_map(|(name, text)| hosts_in(text).into_iter().map(|host| (name.clone(), host)))
        .collect();

    assert_eq!(hosts, Vec::<(String, String)>::new());
}

/// The hosts of the URLs in `text`, loopback ones aside.
fn hosts_in(text: &str) -> Vec<String> {
    text.split("://")
        .skip(1)
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
                .collect::<String>()
        })
        .filter(|host| !host.is_empty() && host != "localhost" && host != "127.0.0.1")
        .collect()
}

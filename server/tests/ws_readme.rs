//! `server/README.md` documents the command connection, the contract the
//! locator follows.

const HEADING: &str = "Command connection";

fn readme() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    std::fs::read_to_string(path).expect("server/README.md is readable")
}

/// The text of the section whose heading contains `title`, from the heading
/// to the next heading of the same or a higher level. Lines inside code
/// blocks are never taken as headings.
fn section(text: &str, title: &str) -> String {
    let mut lines = Vec::new();
    let mut level = None;
    let mut in_code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        let heading = (!in_code && line.starts_with('#'))
            .then(|| line.chars().take_while(|c| *c == '#').count());
        match (level, heading) {
            (None, Some(_)) if line.contains(title) => {
                level = heading;
                lines.push(line);
            }
            (Some(open), Some(depth)) if depth <= open => break,
            (Some(_), _) => lines.push(line),
            _ => {}
        }
    }
    lines.join("\n")
}

fn missing<'a>(text: &str, terms: &[&'a str]) -> Vec<&'a str> {
    terms
        .iter()
        .copied()
        .filter(|term| !text.contains(term))
        .collect()
}

/// TC-032
#[test]
fn tc_032_the_readme_has_a_command_connection_section() {
    assert!(
        !section(&readme(), HEADING).is_empty(),
        "no README heading contains {HEADING:?}"
    );
}

/// TC-032
#[test]
fn tc_032_the_readme_documents_the_route_identity_and_rejections() {
    let text = section(&readme(), HEADING);
    let lower = text.to_lowercase();

    let mut absent = missing(&text, &["GET /ws/{device}", "401", "400", "404", "503"]);
    absent.extend(missing(
        &lower,
        &["device api", "panel", "x-client-cert-sha256"],
    ));

    assert!(absent.is_empty(), "the {HEADING} section lacks {absent:?}");
}

/// TC-032
#[test]
fn tc_032_the_readme_shows_both_message_examples() {
    let text = section(&readme(), HEADING);

    let absent = missing(
        &text,
        &[
            r#""type": "REQUEST_LOCATION""#,
            r#""status": "sent""#,
            r#"{ "id": 7, "status": "ok" }"#,
        ],
    );

    assert!(absent.is_empty(), "the {HEADING} section lacks {absent:?}");
}

/// TC-032
#[test]
fn tc_032_the_readme_documents_order_keep_alive_replacement_and_silent_acks() {
    let lower = section(&readme(), HEADING).to_lowercase();

    let absent = missing(
        &lower,
        &[
            "created_at",
            "ascending",
            "30 seconds",
            "60 seconds",
            "replaces",
            "no response",
        ],
    );

    assert!(absent.is_empty(), "the {HEADING} section lacks {absent:?}");
}

/// TC-032
#[test]
fn tc_032_the_readme_examples_use_obviously_fake_fingerprints() {
    let text = section(&readme(), HEADING);

    let real_looking: Vec<String> = text
        .split(|c: char| !c.is_ascii_hexdigit())
        .filter(|run| run.len() >= 32)
        .filter(|run| run.chars().any(|c| c != run.chars().next().unwrap()))
        .map(str::to_string)
        .collect();

    assert!(
        real_looking.is_empty(),
        "fingerprints that look real: {real_looking:?}"
    );
}

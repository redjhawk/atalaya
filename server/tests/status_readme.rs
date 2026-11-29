//! `server/README.md` documents the device status route of the panel: its
//! response, when each part is `null`, and every response code.

const ROUTE: &str = "GET /status/{device}";

fn readme() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    std::fs::read_to_string(path).expect("server/README.md is readable")
}

/// The text of the section whose heading names `route`, from the heading to
/// the next heading of the same or a higher level. Lines inside code blocks
/// are never taken as headings.
fn section(text: &str, route: &str) -> String {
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
            (None, Some(_)) if line.contains(route) => {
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

/// TC-028
#[test]
fn tc_028_the_status_route_has_a_readme_section() {
    let text = section(&readme(), ROUTE);

    assert!(!text.is_empty(), "no README heading names {ROUTE}");
}

/// TC-028
#[test]
fn tc_028_the_readme_describes_the_status_response() {
    let text = section(&readme(), ROUTE);

    let absent = missing(
        &text,
        &[
            "panel",
            "last_contact",
            "sample",
            "ts",
            "battery",
            "level",
            "charging",
            "network",
            "type",
            "signal",
            "Unix ms",
            "null",
        ],
    );

    assert!(absent.is_empty(), "the {ROUTE} section lacks {absent:?}");
}

/// TC-028
#[test]
fn tc_028_the_readme_lists_the_response_codes_of_the_status_route() {
    let text = section(&readme(), ROUTE);

    let absent = missing(&text, &["200", "404", "503"]);

    assert!(absent.is_empty(), "the {ROUTE} section lacks {absent:?}");
}

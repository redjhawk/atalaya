//! `server/README.md` documents the stops route of the panel: its range,
//! the stop rule, its response and every response code.

const ROUTE: &str = "GET /locations/{device}/stops";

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

/// TC-283
#[test]
fn tc_283_the_stops_route_has_a_readme_section_on_the_panel_listener() {
    let text = section(&readme(), ROUTE);

    let absent = missing(&text, &["panel", "device API"]);

    assert!(
        !text.is_empty() && absent.is_empty(),
        "the {ROUTE} section is missing or lacks {absent:?}"
    );
}

/// TC-283
#[test]
fn tc_283_the_readme_describes_the_range_and_the_stop_rule() {
    let text = section(&readme(), ROUTE);

    let absent = missing(
        &text,
        &[
            "from", "to", "Unix ms", "included", "excluded", "100 m", "10 min",
        ],
    );

    assert!(absent.is_empty(), "the {ROUTE} section lacks {absent:?}");
}

/// TC-283
#[test]
fn tc_283_the_readme_shows_the_response_shape() {
    let text = section(&readme(), ROUTE);

    let absent = missing(
        &text,
        &["\"stops\"", "\"from\"", "\"to\"", "\"lat\"", "\"lon\""],
    );

    assert!(absent.is_empty(), "the {ROUTE} section lacks {absent:?}");
}

/// TC-283
#[test]
fn tc_283_the_readme_lists_the_response_codes_of_the_stops_route() {
    let text = section(&readme(), ROUTE);

    let absent = missing(
        &text,
        &["200", "400", "404", "503", "unknown device", "device API"],
    );

    assert!(absent.is_empty(), "the {ROUTE} section lacks {absent:?}");
}

/// TC-283
#[test]
fn tc_283_the_readme_example_values_are_obviously_fake() {
    let text = section(&readme(), ROUTE);

    let suspicious: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || "\"'`(),[]{}<>".contains(c))
        .filter(|word| {
            let hex = word.chars().filter(|c| c.is_ascii_hexdigit()).count();
            let fingerprint_like =
                hex >= 32 && word.chars().all(|c| c.is_ascii_hexdigit() || c == ':');
            let host_like = [".com", ".net", ".org", ".es", ".io"]
                .iter()
                .any(|tld| word.contains(tld))
                && !word.contains("example");
            fingerprint_like || host_like
        })
        .collect();

    assert!(
        !text.is_empty() && suspicious.is_empty(),
        "the {ROUTE} section is missing or has real-looking values: {suspicious:?}"
    );
}

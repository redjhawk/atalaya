//! `server/README.md` documents the optional tracking state of a sample
//! (issue #86): its values in the telemetry intake and its place in the
//! device status.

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

/// TC-279
#[test]
fn tc_279_the_telemetry_section_documents_the_tracking_field() {
    let text = section(&readme(), "POST /telemetry/{device}");

    let absent = missing(
        &text,
        &[
            "tracking",
            "moving",
            "still",
            "reduced",
            "no_permission",
            "since",
            "optional",
        ],
    );

    assert!(absent.is_empty(), "the telemetry section lacks {absent:?}");
}

/// TC-279
#[test]
fn tc_279_the_telemetry_section_says_since_goes_only_with_still() {
    let text = section(&readme(), "POST /telemetry/{device}");

    let tells = text
        .lines()
        .any(|line| line.contains("since") && line.contains("still"));

    assert!(
        tells,
        "no line of the telemetry section ties since to still"
    );
}

/// TC-279
#[test]
fn tc_279_the_status_section_documents_sample_tracking() {
    let text = section(&readme(), "GET /status/{device}");

    let absent = missing(&text, &["tracking", "state", "since"]);

    assert!(absent.is_empty(), "the status section lacks {absent:?}");
}

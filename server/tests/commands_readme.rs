//! `server/README.md` documents the command queue: the refresh route on the
//! panel, the query and ack routes on the device API, the command object, its
//! states, the ack body and every response code of each route.

const REFRESH: &str = "POST /locations/{device}/refresh";
const QUERY: &str = "GET /commands/{device}";
const ACK: &str = "POST /commands/{device}/ack";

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

/// TC-030
#[test]
fn tc_030_every_command_route_has_a_readme_section() {
    let text = readme();

    let undocumented: Vec<&str> = [REFRESH, QUERY, ACK]
        .into_iter()
        .filter(|route| section(&text, route).is_empty())
        .collect();

    assert!(
        undocumented.is_empty(),
        "no README heading names {undocumented:?}"
    );
}

/// TC-030
#[test]
fn tc_030_the_readme_describes_the_command_object_and_its_states() {
    let text = format!(
        "{}\n{}",
        section(&readme(), REFRESH),
        section(&readme(), QUERY)
    );

    let absent = missing(
        &text,
        &[
            "id",
            "type",
            "status",
            "created_at",
            "REQUEST_LOCATION",
            "pending",
            "sent",
            "ok",
            "error",
        ],
    );

    assert!(absent.is_empty(), "the command sections lack {absent:?}");
}

/// TC-030
#[test]
fn tc_030_the_readme_describes_the_ack_body() {
    let text = section(&readme(), ACK);

    let absent = missing(&text, &["\"id\"", "\"status\"", "\"ok\"", "\"error\""]);

    assert!(absent.is_empty(), "the {ACK} section lacks {absent:?}");
}

/// TC-030
#[test]
fn tc_030_the_readme_lists_the_response_codes_of_every_route() {
    let text = readme();
    let expected: [(&str, &[&str]); 3] = [
        (REFRESH, &["200", "201", "404", "503"]),
        (QUERY, &["200", "401", "503"]),
        (ACK, &["200", "400", "401", "404", "409", "503"]),
    ];

    let gaps: Vec<(&str, Vec<&str>)> = expected
        .into_iter()
        .map(|(route, codes)| (route, missing(&section(&text, route), codes)))
        .filter(|(_, absent)| !absent.is_empty())
        .collect();

    assert!(
        gaps.is_empty(),
        "response codes missing per route: {gaps:?}"
    );
}

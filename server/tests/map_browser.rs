//! The map page in a real browser: the last position, its accuracy circle and
//! local time, the trace of the selected day, day changes and the messages of
//! every state. The server is the real binary on loopback ports; fixes reach
//! it only through `POST /telemetry/{device}` on the device listener.

mod browser;
mod common;

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use browser::{Browser, Rule, View, host_and_path};
use common::*;
use serde_json::json;
use tempfile::TempDir;

/// A fix of the test cases.
#[derive(Clone, Copy)]
struct Fix {
    lat: f64,
    lon: f64,
    acc: f64,
    ts: i64,
    prov: &'static str,
}

const fn fix(lat: f64, lon: f64, acc: f64, ts: i64, prov: &'static str) -> Fix {
    Fix {
        lat,
        lon,
        acc,
        ts,
        prov,
    }
}

// Data set DAYS (Europe/Madrid local times in the comments).
/// 2026-11-17 18:00:00.
const Y1: Fix = fix(0.0100, 0.0100, 30.0, 1794934800000, "gps");
/// 2026-11-17 19:45:10.
const Y2: Fix = fix(0.0110, 0.0120, 40.0, 1794941110000, "fused");
/// 2026-11-18 08:00:00.
const T1: Fix = fix(0.0010, 0.0010, 15.0, 1794985200000, "gps");
/// 2026-11-18 09:30:00.
const T2: Fix = fix(0.0020, 0.0015, 20.0, 1794990600000, "fused");
/// 2026-11-18 10:15:30 (09:15:30 UTC).
const T3: Fix = fix(0.0030, 0.0010, 25.0, 1794993330000, "network");

/// DAYS in reception order, which differs from `ts` order.
const DAYS: [Fix; 5] = [T2, Y2, T3, Y1, T1];

/// `from` of 2026-11-18 and of 2026-11-17 (local midnight).
const FROM_TODAY: &str = "from=1794956400000";
const FROM_YESTERDAY: &str = "from=1794870000000";

const EMPTY_TEXT: &str = "No hay fixes este día.";
const UNKNOWN_TEXT: &str = "El device no existe.";
const ERROR_TEXT: &str = "No se han podido cargar los fixes.";
const LOADING_TEXT: &str = "Cargando fixes…";
const ATTRIBUTION: &str = "© OpenStreetMap contributors";

/// The real server with `dev-a` enrolled with `FP_A` and `fixes` sent in
/// order through the device listener.
struct Panel {
    _dir: TempDir,
    _server: ServerProcess,
    panel_port: u16,
}

fn serve(fixes: &[Fix]) -> Panel {
    let dir = TempDir::new().unwrap();
    let (device_port, panel_port) = (free_port(), free_port());
    let cli = Cli::database(&dir.path().join("atalaya.db"))
        .env("ATALAYA_DEVICE_PORT", device_port.to_string())
        .env("ATALAYA_PANEL_PORT", panel_port.to_string());
    cli.enrol("dev-a", NAME, FP_A);
    let server = cli.start_server();
    assert!(server.start_line.is_some(), "the server starts");
    let device: SocketAddr = ([127, 0, 0, 1], device_port).into();
    for (n, fix) in fixes.iter().enumerate() {
        let body = fixes_only(&[json!({
            "id": format!("fix-{n:04}"), "lat": fix.lat, "lon": fix.lon, "acc": fix.acc,
            "ts": fix.ts, "prov": fix.prov,
        })]);
        let (status, _) = exchange_over_tcp_blocking(
            device,
            "POST",
            "/telemetry/dev-a",
            &[(HEADER, FP_A), ("content-type", "application/json")],
            &body,
        );
        assert_eq!(status, "HTTP/1.1 200 OK", "the fix must be stored");
    }
    Panel {
        _dir: dir,
        _server: server,
        panel_port,
    }
}

/// The server with `fixes` and a browser on the panel, not yet navigated.
fn given(fixes: &[Fix]) -> (Panel, Browser) {
    let panel = serve(fixes);
    let browser = Browser::launch(panel.panel_port);
    (panel, browser)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn same_point(a: (f64, f64), b: (f64, f64)) -> bool {
    near(a.0, b.0) && near(a.1, b.1)
}

fn same_points(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_point(*x, *y))
}

fn at(fix: Fix) -> (f64, f64) {
    (fix.lat, fix.lon)
}

/// What a day with fixes looks like.
struct Day {
    date: &'static str,
    last: Fix,
    time: &'static str,
    acc: &'static str,
    /// `None` when the day has one fix and so no line.
    line: Option<Vec<Fix>>,
}

fn today() -> Day {
    Day {
        date: "2026-11-18",
        last: T3,
        time: "10:15:30",
        acc: "25 m",
        line: Some(vec![T1, T2, T3]),
    }
}

fn yesterday() -> Day {
    Day {
        date: "2026-11-17",
        last: Y2,
        time: "19:45:10",
        acc: "40 m",
        line: Some(vec![Y1, Y2]),
    }
}

/// How `view` differs from showing `day`.
fn day_problems(view: &View, day: &Day) -> Vec<String> {
    let mut problems = Vec::new();
    if !view.is("fixes") {
        problems.push(format!("state {:?}, expected fixes", view.state));
    }
    if view.day != day.date {
        problems.push(format!("selected day {}, expected {}", view.day, day.date));
    }
    if view.markers.len() != 1 || !same_point(view.markers[0], at(day.last)) {
        problems.push(format!(
            "markers {:?}, expected one at {:?}",
            view.markers,
            at(day.last)
        ));
    }
    let circle_ok = view.circles.len() == 1
        && same_point((view.circles[0].lat, view.circles[0].lon), at(day.last))
        && near(view.circles[0].radius, day.last.acc);
    if !circle_ok {
        problems.push(format!(
            "circles {:?}, expected one at {:?} with radius {}",
            view.circles,
            at(day.last),
            day.last.acc
        ));
    }
    if view.last_time != day.time || !view.shown("last-time") {
        problems.push(format!(
            "time {:?} shown {}, expected {}",
            view.last_time,
            view.shown("last-time"),
            day.time
        ));
    }
    if view.last_acc != day.acc || !view.shown("last-acc") {
        problems.push(format!(
            "accuracy {:?} shown {}, expected {}",
            view.last_acc,
            view.shown("last-acc"),
            day.acc
        ));
    }
    let expected_lines: Vec<Vec<(f64, f64)>> = day
        .line
        .iter()
        .map(|fixes| fixes.iter().copied().map(at).collect())
        .collect();
    let lines_ok = view.lines.len() == expected_lines.len()
        && view
            .lines
            .iter()
            .zip(&expected_lines)
            .all(|(a, b)| same_points(a, b));
    if !lines_ok {
        problems.push(format!(
            "lines {:?}, expected {expected_lines:?}",
            view.lines
        ));
    }
    if !view.attribution.contains(ATTRIBUTION) {
        problems.push(format!("attribution {:?}", view.attribution));
    }
    problems
}

/// How `view` differs from showing the message of `state` with nothing
/// drawn, next to the map.
fn message_problems(view: &View, state: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if !view.is(state) || view.status_text != text || !view.shown("status") {
        problems.push(format!(
            "status {:?} {:?} shown {}, expected {state} {text:?}",
            view.state,
            view.status_text,
            view.shown("status")
        ));
    }
    if !view.draws_nothing() {
        problems.push(format!(
            "drawn: markers {:?}, circles {:?}, lines {:?}, time {:?} shown {}, accuracy {:?} shown {}",
            view.markers,
            view.circles,
            view.lines,
            view.last_time,
            view.shown("last-time"),
            view.last_acc,
            view.shown("last-acc")
        ));
    }
    if !view.shown("map") {
        problems.push("the map is not shown".into());
    }
    problems
}

fn check(problems: Vec<String>, view: &View) {
    assert!(problems.is_empty(), "{problems:#?}\nview: {view:#?}");
}

/// TC-001
#[test]
fn tc_001_feature_path_today_previous_day_empty_day_and_back() {
    let (_panel, mut browser) = given(&DAYS);
    let mut problems = Vec::new();

    browser.open("/map/dev-a");
    let opened = browser.wait_loaded();
    problems.extend(
        day_problems(&opened, &today())
            .into_iter()
            .map(|p| format!("open: {p}")),
    );

    browser.click("prev");
    let previous = browser.wait_loaded();
    problems.extend(
        day_problems(&previous, &yesterday())
            .into_iter()
            .map(|p| format!("previous day: {p}")),
    );

    browser.pick("2026-11-10");
    let empty = browser.wait_loaded();
    problems.extend(
        message_problems(&empty, "empty", EMPTY_TEXT)
            .into_iter()
            .map(|p| format!("2026-11-10: {p}")),
    );

    browser.pick("2026-11-17");
    browser.wait_loaded();
    browser.click("next");
    let back = browser.wait_loaded();
    problems.extend(
        day_problems(&back, &today())
            .into_iter()
            .map(|p| format!("back: {p}")),
    );

    check(problems, &back);
}

/// TC-016
#[test]
fn tc_016_opening_shows_the_last_position_circle_local_time_trace_and_framing() {
    let (_panel, mut browser) = given(&DAYS);

    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    let mut problems = day_problems(&view, &today());
    match view.bounds {
        Some(bounds) if [T1, T2, T3].iter().all(|fix| bounds.contains(at(*fix))) => {}
        bounds => problems.push(format!("bounds {bounds:?} do not contain T1, T2, T3")),
    }
    if !view.circles.iter().all(|circle| circle.in_view) || view.circles.is_empty() {
        problems.push("the whole circle is not in view".into());
    }
    check(problems, &view);
}

/// TC-017
#[test]
fn tc_017_a_day_with_a_single_fix_has_no_line() {
    let only = fix(0.0040, 0.0040, 10.0, 1794981909000, "gps");
    let (_panel, mut browser) = given(&[only]);

    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    let day = Day {
        date: "2026-11-18",
        last: only,
        time: "07:05:09",
        acc: "10 m",
        line: None,
    };
    check(day_problems(&view, &day), &view);
}

/// TC-018
#[test]
fn tc_018_a_device_with_no_fixes_today_shows_the_empty_day_message() {
    let (_panel, mut browser) = given(&[]);

    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    check(message_problems(&view, "empty", EMPTY_TEXT), &view);
}

/// TC-018
#[test]
fn tc_018_picking_a_day_with_no_fixes_shows_the_empty_day_message() {
    let (_panel, mut browser) = given(&DAYS);
    browser.open("/map/dev-a");
    browser.wait_loaded();

    browser.pick("2026-11-10");
    let view = browser.wait_loaded();

    check(message_problems(&view, "empty", EMPTY_TEXT), &view);
}

/// How `view` differs from the loading indication.
fn loading_problems(view: &View) -> Vec<String> {
    if view.is("loading") && view.status_text == LOADING_TEXT && view.shown("status") {
        vec![]
    } else {
        vec![format!(
            "status {:?} {:?} shown {}, expected loading",
            view.state,
            view.status_text,
            view.shown("status")
        )]
    }
}

/// How `view` differs from a loaded day: no loading indication, one marker
/// and one line.
fn loaded_problems(view: &View) -> Vec<String> {
    if view.is("fixes") && !view.shown("status") && view.markers.len() == 1 && view.lines.len() == 1
    {
        vec![]
    } else {
        vec![format!(
            "state {:?} status shown {}, markers {:?}, lines {:?}",
            view.state,
            view.shown("status"),
            view.markers,
            view.lines
        )]
    }
}

/// TC-019
#[test]
fn tc_019_the_page_shows_that_it_is_loading_until_the_fixes_arrive() {
    let (_panel, mut browser) = given(&DAYS);
    let mut problems = Vec::new();

    browser.rule = Rule::Hold;
    browser.open("/map/dev-a");
    browser.wait_held(2);
    let held = browser.wait_until("a state", |view| view.state.is_some());
    problems.extend(
        loading_problems(&held)
            .into_iter()
            .map(|p| format!("open, held: {p}")),
    );
    browser.release(FROM_TODAY);
    let loaded = browser.wait_loaded();
    problems.extend(
        loaded_problems(&loaded)
            .into_iter()
            .map(|p| format!("open, released: {p}")),
    );

    browser.click("prev");
    browser.wait_held(2);
    let held = browser.view().expect("the page is loaded");
    problems.extend(
        loading_problems(&held)
            .into_iter()
            .map(|p| format!("previous, held: {p}")),
    );
    browser.release(FROM_YESTERDAY);
    let loaded = browser.wait_loaded();
    problems.extend(
        loaded_problems(&loaded)
            .into_iter()
            .map(|p| format!("previous, released: {p}")),
    );

    check(problems, &loaded);
}

/// TC-020
#[test]
fn tc_020_an_unknown_device_shows_the_unknown_device_message() {
    let (_panel, mut browser) = given(&DAYS);

    browser.open("/map/nobody");
    let view = browser.wait_loaded();

    check(
        message_problems(&view, "unknown-device", UNKNOWN_TEXT),
        &view,
    );
}

/// Opens today, then uses the previous-day control with `rule` applied to
/// its fixes request.
fn previous_day_with(rule: Rule) -> View {
    let (_panel, mut browser) = given(&DAYS);
    browser.open("/map/dev-a");
    let opened = browser.wait_loaded();
    assert!(day_problems(&opened, &today()).is_empty(), "{opened:#?}");

    browser.rule = rule;
    browser.click("prev");
    browser.wait_loaded()
}

/// TC-021
#[test]
fn tc_021_a_503_on_a_day_change_shows_the_error_and_no_fixes() {
    let view = previous_day_with(Rule::Status(503));

    check(message_problems(&view, "error", ERROR_TEXT), &view);
}

/// TC-021
#[test]
fn tc_021_a_network_failure_on_a_day_change_shows_the_error_and_no_fixes() {
    let view = previous_day_with(Rule::Fail);

    check(message_problems(&view, "error", ERROR_TEXT), &view);
}

/// TC-021
#[test]
fn tc_021_a_failed_first_load_shows_the_error() {
    let (_panel, mut browser) = given(&DAYS);
    browser.rule = Rule::Status(503);

    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    check(message_problems(&view, "error", ERROR_TEXT), &view);
}

/// TC-022
#[test]
fn tc_022_the_day_is_the_local_calendar_day_including_23_and_25_hour_days() {
    // 2026-03-28 23:59:59, 03-29 00:00:00, 03-29 23:59:59, 03-30 00:00:00.
    let march = [
        fix(0.0101, 0.0100, 10.0, 1774738799000, "gps"),
        fix(0.0102, 0.0100, 11.0, 1774738800000, "gps"),
        fix(0.0103, 0.0100, 12.0, 1774821599000, "gps"),
        fix(0.0104, 0.0100, 13.0, 1774821600000, "gps"),
    ];
    // 2026-10-25 00:00:00, 10-25 23:59:59, 10-26 00:00:00.
    let october = [
        fix(0.0201, 0.0100, 21.0, 1792879200000, "gps"),
        fix(0.0202, 0.0100, 22.0, 1792969199000, "gps"),
        fix(0.0203, 0.0100, 23.0, 1792969200000, "gps"),
    ];
    let all: Vec<Fix> = march.iter().chain(&october).copied().collect();
    let (_panel, mut browser) = given(&all);
    browser.open("/map/dev-a");
    browser.wait_loaded();
    let mut problems = Vec::new();

    browser.pick("2026-03-29");
    let short = browser.wait_loaded();
    let short_day = Day {
        date: "2026-03-29",
        last: march[2],
        time: "23:59:59",
        acc: "12 m",
        line: Some(vec![march[1], march[2]]),
    };
    problems.extend(
        day_problems(&short, &short_day)
            .into_iter()
            .map(|p| format!("2026-03-29: {p}")),
    );

    browser.pick("2026-10-25");
    let long = browser.wait_loaded();
    let long_day = Day {
        date: "2026-10-25",
        last: october[1],
        time: "23:59:59",
        acc: "22 m",
        line: Some(vec![october[0], october[1]]),
    };
    problems.extend(
        day_problems(&long, &long_day)
            .into_iter()
            .map(|p| format!("2026-10-25: {p}")),
    );

    check(problems, &long);
}

fn is_tile_request(url: &str, resource_type: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let (host, path) = host_and_path(rest);
    let host_ok = [
        "tile.openstreetmap.org",
        "a.tile.openstreetmap.org",
        "b.tile.openstreetmap.org",
        "c.tile.openstreetmap.org",
    ]
    .contains(&host);
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let path_ok = !path.contains('?')
        && parts.len() == 3
        && digits(parts[0])
        && digits(parts[1])
        && parts[2].strip_suffix(".png").is_some_and(digits);
    resource_type == "Image" && host_ok && path_ok
}

/// TC-023
#[test]
fn tc_023_only_keyless_openstreetmap_tiles_are_requested_from_another_host() {
    let (_panel, mut browser) = given(&DAYS);
    browser.open("/map/dev-a");
    let view = browser.wait_loaded();
    let deadline = Instant::now() + browser::PAGE_DEADLINE;
    while !browser
        .seen
        .iter()
        .any(|seen| is_tile_request(&seen.url, &seen.resource_type))
        && Instant::now() < deadline
    {
        browser.pump(Duration::from_millis(50));
    }

    let panel_host = browser.panel_host().to_string();
    let mut problems = Vec::new();
    let mut tiles = 0;
    for seen in &browser.seen {
        let (host, _) = host_and_path(&seen.url);
        let own = host == panel_host && seen.url.starts_with("http://");
        if matches!(seen.resource_type.as_str(), "Script" | "Stylesheet") && !own {
            problems.push(format!(
                "{} {} is not from the panel",
                seen.resource_type, seen.url
            ));
        }
        if !own {
            if is_tile_request(&seen.url, &seen.resource_type) {
                tiles += 1;
            } else {
                problems.push(format!("{} {} is not a tile", seen.resource_type, seen.url));
            }
        }
    }
    if tiles == 0 {
        problems.push("no tile was requested".into());
    }
    if !view.attribution.contains(ATTRIBUTION) {
        problems.push(format!("attribution {:?}", view.attribution));
    }

    check(problems, &view);
}

/// TC-024
#[test]
fn tc_024_framing_keeps_a_large_accuracy_circle_in_view() {
    let first = fix(0.0010, 0.0010, 10.0, 1794985200000, "gps");
    let last = fix(0.0012, 0.0010, 5000.0, 1794988800000, "gps");
    let (_panel, mut browser) = given(&[first, last]);

    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    let points = [
        at(first),
        at(last),
        (0.0452, 0.0010),
        (-0.0428, 0.0010),
        (0.0012, 0.0450),
        (0.0012, -0.0430),
    ];
    let outside: Vec<(f64, f64)> = points
        .into_iter()
        .filter(|point| !view.bounds.is_some_and(|bounds| bounds.contains(*point)))
        .collect();
    assert!(
        view.is("fixes") && outside.is_empty(),
        "outside the view: {outside:?}\nview: {view:#?}"
    );
}

/// TC-025
#[test]
fn tc_025_date_picker_and_keyboard_day_controls_on_a_narrow_screen() {
    let february = fix(0.0050, 0.0050, 7.0, 1772276400000, "gps");
    let march = fix(0.0060, 0.0060, 8.0, 1772362800000, "gps");
    let (_panel, mut browser) = given(&[february, march]);
    browser.viewport(360, 640);
    browser.open("/map/dev-a");
    browser.wait_loaded();
    let mut problems = Vec::new();
    let march_day = Day {
        date: "2026-03-01",
        last: march,
        time: "12:00:00",
        acc: "8 m",
        line: None,
    };

    browser.pick("2026-03-01");
    let picked = browser.wait_loaded();
    problems.extend(
        day_problems(&picked, &march_day)
            .into_iter()
            .map(|p| format!("pick: {p}")),
    );
    for id in ["map", "day", "prev", "next", "last-time", "last-acc"] {
        if !picked.in_view(id) {
            problems.push(format!("#{id} is not visible at 360 px"));
        }
    }
    if picked.scroll_width > picked.inner_width {
        problems.push(format!(
            "horizontal scrolling: {} > {}",
            picked.scroll_width, picked.inner_width
        ));
    }

    browser.press_with_keyboard("prev");
    let previous = browser.wait_loaded();
    let february_day = Day {
        date: "2026-02-28",
        last: february,
        time: "12:00:00",
        acc: "7 m",
        line: None,
    };
    problems.extend(
        day_problems(&previous, &february_day)
            .into_iter()
            .map(|p| format!("previous: {p}")),
    );

    browser.press_with_keyboard("next");
    let next = browser.wait_loaded();
    problems.extend(
        day_problems(&next, &march_day)
            .into_iter()
            .map(|p| format!("next: {p}")),
    );

    check(problems, &next);
}

/// TC-026
#[test]
fn tc_026_a_late_response_never_draws_another_day() {
    let (_panel, mut browser) = given(&DAYS);
    browser.open("/map/dev-a");
    browser.wait_loaded();

    browser.rule = Rule::Hold;
    browser.click("prev");
    browser.wait_held(2);
    browser.click("next");
    browser.wait_held(4);
    browser.release(FROM_TODAY);
    browser.release(FROM_YESTERDAY);
    let view = browser.view().expect("the page is loaded");

    check(day_problems(&view, &today()), &view);
}

/// TC-026
#[test]
fn tc_026_repeated_day_changes_end_on_the_right_day() {
    let (_panel, mut browser) = given(&DAYS);
    browser.open("/map/dev-a");
    browser.wait_loaded();

    for _ in 0..3 {
        browser.click("prev");
    }
    for _ in 0..2 {
        browser.click("next");
    }
    let view = browser.wait_loaded();

    check(day_problems(&view, &yesterday()), &view);
}

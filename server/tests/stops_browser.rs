//! Stops and point detail on the map page, in a real browser. The server is
//! the real binary on loopback ports; fixes reach it only through
//! `POST /telemetry/{device}` on the device listener, in the order given.

mod browser;
mod common;

use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use browser::{Browser, PAGE_DEADLINE, Rule, View};
use common::ws::{Event, WsClient};
use common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

/// A fix of the test cases.
#[derive(Clone, Copy)]
struct Fix {
    place: (f64, f64),
    acc: f64,
    ts: i64,
}

const fn fix(place: (f64, f64), ts: i64) -> Fix {
    Fix {
        place,
        acc: 20.0,
        ts,
    }
}

const fn fix_acc(place: (f64, f64), ts: i64, acc: f64) -> Fix {
    Fix { place, acc, ts }
}

const A: (f64, f64) = (0.01, 0.01);
const B: (f64, f64) = (0.05, 0.05);
const C: (f64, f64) = (0.02, 0.03);

// 2026-11-18, Europe/Madrid local times.
const T0805: i64 = 1794985500000;
const T0812: i64 = 1794985920000;
const T082045: i64 = 1794986445000;
const T1000: i64 = 1794992400000;
const T1005: i64 = 1794992700000;
const T1008: i64 = 1794992880000;
const T1012: i64 = 1794993120000;
const T1020: i64 = 1794993600000;
const T1100: i64 = 1794996000000;
const T110320: i64 = 1794996200000;
const T1108: i64 = 1794996480000;
// 2026-11-17.
const Y1800: i64 = 1794934800000;
const Y1815: i64 = 1794935700000;
const Y1830: i64 = 1794936600000;

/// Data set STOPS for `dev-a`, in sending order.
const STOPS: [Fix; 7] = [
    fix(A, T1000),
    fix(A, T1005),
    fix(A, T1012),
    fix(A, T1020),
    fix(B, T1100),
    fix_acc(B, T110320, 35.0),
    fix(B, T1108),
];

const EMPTY_TEXT: &str = "No hay fixes este día.";
const UNKNOWN_TEXT: &str = "El device no existe.";
const ERROR_TEXT: &str = "No se han podido cargar los fixes.";

/// The real server with `dev-a` enrolled with `FP_A`.
struct Panel {
    _dir: TempDir,
    _server: ServerProcess,
    panel_port: u16,
    device: SocketAddr,
    sent: usize,
}

impl Panel {
    fn post(&mut self, fix: Fix) {
        self.sent += 1;
        let body = fixes_only(&[json!({
            "id": format!("fix-{:04}", self.sent), "lat": fix.place.0, "lon": fix.place.1,
            "acc": fix.acc, "ts": fix.ts, "prov": "gps",
        })]);
        let (status, _) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            "/telemetry/dev-a",
            &[(HEADER, FP_A), ("content-type", "application/json")],
            &body,
        );
        assert_eq!(status, "HTTP/1.1 200 OK", "the fix must be stored");
    }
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
    let mut panel = Panel {
        _dir: dir,
        _server: server,
        panel_port,
        device: ([127, 0, 0, 1], device_port).into(),
        sent: 0,
    };
    for fix in fixes {
        panel.post(*fix);
    }
    panel
}

/// The server with `fixes` and a browser on the panel, not yet navigated.
fn given(fixes: &[Fix]) -> (Panel, Browser) {
    let panel = serve(fixes);
    let browser = Browser::launch(panel.panel_port);
    (panel, browser)
}

fn same_point(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

/// The points of the view as `(ts, lat, lon)`, sorted by `ts`.
fn points(view: &View) -> Vec<(Option<i64>, f64, f64)> {
    let mut points: Vec<_> = view.points.iter().map(|p| (p.ts, p.lat, p.lon)).collect();
    points.sort_by_key(|p| p.0);
    points
}

/// The points expected for `fixes`, sorted by `ts`.
fn points_of(fixes: &[Fix]) -> Vec<(Option<i64>, f64, f64)> {
    let mut points: Vec<_> = fixes
        .iter()
        .map(|f| (Some(f.ts), f.place.0, f.place.1))
        .collect();
    points.sort_by_key(|p| p.0);
    points
}

/// Nothing (stop, point or marker) is at `place`.
fn nothing_at(view: &View, place: (f64, f64)) -> bool {
    !view.stops.iter().any(|s| same_point(*s, place))
        && !view
            .points
            .iter()
            .any(|p| same_point((p.lat, p.lon), place))
        && !view.markers.iter().any(|m| same_point(*m, place))
}

/// How `view` differs from showing `text` in `state` with nothing drawn.
fn message_problems(view: &View, state: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if !view.is(state) || view.status_text != text {
        problems.push(format!(
            "status {:?} {:?}, expected {state} {text:?}",
            view.state, view.status_text
        ));
    }
    if !view.draws_nothing() {
        problems.push(format!(
            "drawn: stops {:?}, points {:?}, popup {:?}, markers {:?}",
            view.stops, view.points, view.popup, view.markers
        ));
    }
    problems
}

fn check(problems: Vec<String>, view: &View) {
    assert!(problems.is_empty(), "{problems:#?}\nview: {view:#?}");
}

/// TC-273
#[test]
fn tc_273_a_stop_has_its_own_marker_and_its_text() {
    let (_panel, mut browser) = given(&STOPS);
    browser.open("/map/dev-a");
    let opened = browser.wait_loaded();

    browser.click_stop(A.0, A.1);
    let clicked = browser.view().expect("the page is loaded");

    let mut problems = Vec::new();
    if opened.stops.len() != 1 || !same_point(opened.stops[0], A) {
        problems.push(format!("stops {:?}, expected one at A", opened.stops));
    }
    if opened.markers.len() != 1 || !same_point(opened.markers[0], B) {
        problems.push(format!(
            "markers {:?}, expected only the last position at B",
            opened.markers
        ));
    }
    if clicked.popup != "parado de 10:00 a 10:20" {
        problems.push(format!("popup {:?}", clicked.popup));
    }
    check(problems, &clicked);
}

/// TC-274
#[test]
fn tc_274_every_fix_is_a_clickable_point_with_its_time_and_accuracy() {
    let (_panel, mut browser) = given(&STOPS);
    browser.open("/map/dev-a");
    let opened = browser.wait_loaded();

    browser.click_point(T110320);
    let clicked = browser.view().expect("the page is loaded");

    assert_eq!(
        (points(&opened), clicked.popup.as_str()),
        (points_of(&STOPS), "11:03:20 · ±35 m")
    );
}

/// TC-275
#[test]
fn tc_275_two_stops_and_point_texts_with_padding_truncation_and_rounding() {
    let fixes = [
        fix_acc(A, T0805, 12.4),
        fix(A, T0812),
        fix(A, T082045),
        fix(B, T1000),
        fix(B, T1012),
        fix_acc(B, T1020, 34.6),
    ];
    let (_panel, mut browser) = given(&fixes);
    browser.open("/map/dev-a");
    let opened = browser.wait_loaded();

    let mut texts = Vec::new();
    browser.click_stop(A.0, A.1);
    texts.push(browser.view().expect("loaded").popup);
    browser.click_stop(B.0, B.1);
    texts.push(browser.view().expect("loaded").popup);
    browser.click_point(T0805);
    texts.push(browser.view().expect("loaded").popup);
    browser.click_point(T1020);
    texts.push(browser.view().expect("loaded").popup);

    let mut stops = opened.stops.clone();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(
        (stops, texts),
        (
            vec![A, B],
            vec![
                "parado de 08:05 a 08:20".to_string(),
                "parado de 10:00 a 10:20".to_string(),
                "08:05:00 · ±12 m".to_string(),
                "10:20:00 · ±35 m".to_string(),
            ]
        )
    );
}

/// TC-276
#[test]
fn tc_276_a_day_with_fixes_and_no_stops_has_no_stop_marker() {
    let fixes = [fix(A, T1000), fix(A, T1008)];
    let (_panel, mut browser) = given(&fixes);
    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    assert_eq!(
        (
            view.state.as_deref(),
            view.lines.len(),
            view.markers.clone(),
            points(&view),
            view.stops.len()
        ),
        (Some("fixes"), 1, vec![A], points_of(&fixes), 0)
    );
}

/// TC-277
#[test]
fn tc_277_an_empty_day_has_no_stop_marker_and_no_point() {
    let (_panel, mut browser) = given(&[]);
    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    check(message_problems(&view, "empty", EMPTY_TEXT), &view);
}

/// TC-278
#[test]
fn tc_278_an_unknown_device_has_no_stop_marker_and_no_point() {
    let (_panel, mut browser) = given(&[]);
    browser.open("/map/nobody");
    let view = browser.wait_loaded();

    check(
        message_problems(&view, "unknown-device", UNKNOWN_TEXT),
        &view,
    );
}

/// Opens the map of `dev-a` with STOPS after `prepare` and returns the
/// loaded view.
fn open_with(prepare: impl FnOnce(&mut Browser)) -> View {
    let (_panel, mut browser) = given(&STOPS);
    prepare(&mut browser);
    browser.open("/map/dev-a");
    browser.wait_loaded()
}

/// TC-279
#[test]
fn tc_279_a_503_on_the_stops_request_shows_the_load_error() {
    let view = open_with(|browser| browser.route("/locations/dev-a/stops", Rule::Status(503)));

    check(message_problems(&view, "error", ERROR_TEXT), &view);
}

/// TC-279
#[test]
fn tc_279_a_network_failure_of_the_stops_request_shows_the_load_error() {
    let view = open_with(|browser| browser.route("/locations/dev-a/stops", Rule::Fail));

    check(message_problems(&view, "error", ERROR_TEXT), &view);
}

/// TC-279
#[test]
fn tc_279_a_503_on_the_fixes_request_shows_the_load_error() {
    let view = open_with(|browser| browser.route("/locations/dev-a?", Rule::Status(503)));

    check(message_problems(&view, "error", ERROR_TEXT), &view);
}

/// TC-279
#[test]
fn tc_279_an_offline_browser_shows_the_load_error() {
    let (_panel, mut browser) = given(&STOPS);
    browser.open("/map/dev-a");
    browser.wait_loaded();

    browser.set_offline(true);
    browser.click("prev");
    let view = browser.wait_until("the load error", |view| view.is("error"));

    check(message_problems(&view, "error", ERROR_TEXT), &view);
}

/// TC-280
#[test]
fn tc_280_changing_day_shows_only_that_days_stops_and_points() {
    let mut fixes = STOPS.to_vec();
    fixes.extend([fix(C, Y1800), fix(C, Y1815), fix(C, Y1830)]);
    let (_panel, mut browser) = given(&fixes);
    browser.open("/map/dev-a");
    browser.wait_loaded();
    let mut problems = Vec::new();

    browser.click("prev");
    let previous = browser.wait_until("the previous day", |view| {
        view.day == "2026-11-17" && view.is("fixes")
    });
    browser.click_stop(C.0, C.1);
    let clicked = browser.view().expect("loaded");
    if points(&previous) != points_of(&fixes[7..]) {
        problems.push(format!("previous points {:?}", previous.points));
    }
    if previous.stops.len() != 1 || !same_point(previous.stops[0], C) {
        problems.push(format!("previous stops {:?}", previous.stops));
    }
    if !nothing_at(&previous, A) || !nothing_at(&previous, B) {
        problems.push("something of today stays on the previous day".into());
    }
    if clicked.popup != "parado de 18:00 a 18:30" {
        problems.push(format!("previous popup {:?}", clicked.popup));
    }

    browser.click("next");
    let back = browser.wait_until("today", |view| view.day == "2026-11-18" && view.is("fixes"));
    if points(&back) != points_of(&STOPS) {
        problems.push(format!("today points {:?}", back.points));
    }
    if back.stops.len() != 1 || !same_point(back.stops[0], A) {
        problems.push(format!("today stops {:?}", back.stops));
    }
    if !nothing_at(&back, C) {
        problems.push("something of yesterday stays on today".into());
    }

    check(problems, &back);
}

/// TC-281
#[test]
fn tc_281_changing_to_an_empty_day_leaves_nothing_of_the_previous_one() {
    let (_panel, mut browser) = given(&STOPS);
    browser.open("/map/dev-a");
    browser.wait_loaded();
    browser.click_stop(A.0, A.1);

    browser.click("prev");
    let view = browser.wait_until("the empty day", |view| {
        view.day == "2026-11-17" && view.is("empty")
    });

    let mut problems = message_problems(&view, "empty", EMPTY_TEXT);
    if !nothing_at(&view, A) || !nothing_at(&view, B) {
        problems.push("something of today stays".into());
    }
    check(problems, &view);
}

/// TC-281
#[test]
fn tc_281_a_failed_stops_load_on_a_day_change_leaves_nothing_of_the_previous_day() {
    let (_panel, mut browser) = given(&STOPS);
    browser.open("/map/dev-a");
    browser.wait_loaded();
    browser.click_stop(A.0, A.1);

    browser.route("/locations/dev-a/stops", Rule::Status(503));
    browser.click("prev");
    let view = browser.wait_until("the load error", |view| {
        view.day == "2026-11-17" && view.is("error")
    });

    let mut problems = message_problems(&view, "error", ERROR_TEXT);
    if !nothing_at(&view, A) || !nothing_at(&view, B) {
        problems.push("something of today stays".into());
    }
    check(problems, &view);
}

/// The device side of the command connection: reports every command it
/// receives and acks on order.
struct Script {
    commands: mpsc::Receiver<Value>,
    acks: tokio::sync::mpsc::UnboundedSender<i64>,
}

impl Script {
    fn connect(runtime: &tokio::runtime::Runtime, device: SocketAddr) -> Self {
        let mut client = runtime
            .block_on(WsClient::connect(device, "dev-a", Some(FP_A)))
            .unwrap_or_else(|refused| panic!("the device connects: {refused:?}"));
        let (report, commands) = mpsc::channel();
        let (acks, mut pending) = tokio::sync::mpsc::unbounded_channel::<i64>();
        runtime.spawn(async move {
            loop {
                while let Ok(id) = pending.try_recv() {
                    client.send_text(&ack_body(id, "ok")).await;
                }
                match client.next_message(Duration::from_millis(50)).await {
                    Event::Text(text) => {
                        if let Ok(command) = serde_json::from_str::<Value>(&text) {
                            let _ = report.send(command);
                        }
                    }
                    Event::Closed => return,
                    _ => {}
                }
            }
        });
        Self { commands, acks }
    }

    /// The next command, while the browser keeps running.
    fn command(&self, browser: &mut Browser) -> Value {
        let deadline = Instant::now() + PAGE_DEADLINE;
        while Instant::now() < deadline {
            if let Ok(command) = self.commands.try_recv() {
                return command;
            }
            browser.pump(Duration::from_millis(50));
        }
        panic!("the device never got a command");
    }
}

/// TC-282
#[test]
fn tc_282_a_refreshed_fix_lengthens_the_stop_in_progress() {
    let (mut panel, mut browser) = given(&[fix(A, T1000), fix(A, T1005), fix(A, T1012)]);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let script = Script::connect(&runtime, panel.device);
    browser.open("/map/dev-a");
    let before = browser.wait_loaded();
    browser.click_stop(A.0, A.1);
    let before_text = browser.view().expect("loaded").popup;

    browser.click("refresh");
    let command = script.command(&mut browser);
    panel.post(fix(A, T1100));
    let _ = script.acks.send(command["id"].as_i64().unwrap_or_default());
    let after = browser.wait_until("the new fix", |view| view.points.len() == 4);
    browser.click_stop(A.0, A.1);
    let after_text = browser.view().expect("loaded").popup;
    browser.click_point(T1100);
    let point_text = browser.view().expect("loaded").popup;

    assert_eq!(
        (
            before_text,
            before.points.len(),
            after_text,
            points(&after),
            after.stops.len(),
            point_text
        ),
        (
            "parado de 10:00 a 10:12".to_string(),
            3,
            "parado de 10:00 a 11:00".to_string(),
            points_of(&[fix(A, T1000), fix(A, T1005), fix(A, T1012), fix(A, T1100)]),
            1,
            "11:00:00 · ±20 m".to_string()
        )
    );
}

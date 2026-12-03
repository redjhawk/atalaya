//! Today's map live, in a real browser: the periodic poll every 30 s with the
//! tab visible, its pauses (tab hidden, another day, unknown device) and what
//! it shows. The server is the real binary on loopback ports; a script acts
//! as the device with `POST /telemetry/{device}` and the command connection.
//! The page's clock, its timers and the tab visibility are the test's
//! (`Browser::launch_manual`): "30 s pass" is 30 s of page time.

mod browser;
mod common;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use browser::{Browser, NOW_MS, PAGE_DEADLINE, Rule, View};
use common::ws::{Event, WsClient};
use common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEVICE: &str = EJEMPLO;
const REFRESH_PATH: &str = "/locations/device-ejemplo/refresh";
const LATEST_PATH: &str = "/locations/device-ejemplo/latest";
/// Every day load and every periodic request starts with this.
const RANGE_PREFIX: &str = "/locations/device-ejemplo?from=";

/// 2026-11-18 00:00:00 Europe/Madrid.
const START_OF_TODAY: i64 = 1_794_956_400_000;
/// 2026-11-19 00:00:00 Europe/Madrid.
const END_OF_TODAY: i64 = 1_795_042_800_000;
/// 2026-11-17 00:00:00 Europe/Madrid.
const START_OF_YESTERDAY: i64 = 1_794_870_000_000;

const NO_FIXES: &str = "No hay fixes este día.";
const LOAD_FAILED: &str = "No se han podido cargar los fixes.";
const UNKNOWN: &str = "El device no existe.";
const SENT: &str = "Petición enviada al device. Esperando el fix nuevo…";
const FAILED: &str = "No se ha podido pedir la actualización.";

/// A fix the script sends.
#[derive(Clone, Copy, Debug)]
struct Fix {
    lat: f64,
    lon: f64,
    acc: f64,
    ts: i64,
}

/// 07:00:00 today, before `EARLIER`.
const LATE: Fix = Fix {
    lat: 9.99,
    lon: 19.99,
    acc: 30.0,
    ts: 1_794_981_600_000,
};

/// 08:00:00 today, on the server before the page opens.
const EARLIER: Fix = Fix {
    lat: 10.0,
    lon: 20.0,
    acc: 15.0,
    ts: 1_794_985_200_000,
};

/// 09:00:00 today.
const NEW: Fix = Fix {
    lat: 10.01,
    lon: 20.01,
    acc: 8.0,
    ts: 1_794_988_800_000,
};

/// 10:00:00 today.
const NEWER: Fix = Fix {
    lat: 10.02,
    lon: 20.02,
    acc: 5.0,
    ts: 1_794_992_400_000,
};

/// 2026-11-17 08:00:00.
const YESTERDAY: Fix = Fix {
    lat: 11.0,
    lon: 21.0,
    acc: 12.0,
    ts: 1_794_898_800_000,
};

fn at(fix: Fix) -> (f64, f64) {
    (fix.lat, fix.lon)
}

fn same_point(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

/// The marker is exactly one, at `fix`.
fn marker_at(view: &View, fix: Fix) -> bool {
    view.markers.len() == 1 && same_point(view.markers[0], at(fix))
}

/// The circle is exactly one, centred at `fix` with radius `acc`.
fn circle_at(view: &View, fix: Fix) -> bool {
    view.circles.len() == 1
        && same_point((view.circles[0].lat, view.circles[0].lon), at(fix))
        && (view.circles[0].radius - fix.acc).abs() < 1e-9
}

/// There is exactly one line, through `fixes` in order.
fn line_through(view: &View, fixes: &[Fix]) -> bool {
    view.lines.len() == 1
        && view.lines[0].len() == fixes.len()
        && view.lines[0]
            .iter()
            .zip(fixes)
            .all(|(point, fix)| same_point(*point, at(*fix)))
}

/// The path of a range request of today from `from`.
fn today_from(from: i64) -> String {
    format!("{RANGE_PREFIX}{from}&to={END_OF_TODAY}")
}

/// The path of the periodic request after `fix` is the last shown.
fn poll_after(fix: Fix) -> String {
    today_from(fix.ts + 1)
}

fn yesterday_load() -> String {
    format!("{RANGE_PREFIX}{START_OF_YESTERDAY}&to={START_OF_TODAY}")
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

static FIX_IDS: AtomicUsize = AtomicUsize::new(0);

/// The real server with `device-ejemplo` enrolled with `FP_A`, and a runtime
/// for the device script.
struct Live {
    _dir: TempDir,
    _server: ServerProcess,
    panel_port: u16,
    device: SocketAddr,
    runtime: tokio::runtime::Runtime,
}

impl Live {
    /// The server holding `fixes`.
    fn start(fixes: &[Fix]) -> Self {
        let dir = TempDir::new().unwrap();
        let (device_port, panel_port) = (free_port(), free_port());
        let cli = Cli::database(&dir.path().join("atalaya.db"))
            .env("ATALAYA_DEVICE_PORT", device_port.to_string())
            .env("ATALAYA_PANEL_PORT", panel_port.to_string());
        cli.enrol(DEVICE, NAME, FP_A);
        let server = cli.start_server();
        assert!(server.start_line.is_some(), "the server starts");
        let live = Self {
            _dir: dir,
            _server: server,
            panel_port,
            device: ([127, 0, 0, 1], device_port).into(),
            runtime: tokio::runtime::Runtime::new().unwrap(),
        };
        for fix in fixes {
            live.post(*fix);
        }
        live
    }

    /// Sends `fix` as the device and fails unless it is stored.
    fn post(&self, fix: Fix) {
        let n = FIX_IDS.fetch_add(1, Ordering::SeqCst);
        let body = fixes_only(&[json!({
            "id": format!("fix-{n:04}"), "lat": fix.lat, "lon": fix.lon, "acc": fix.acc,
            "ts": fix.ts, "prov": "gps",
        })]);
        let (status, _) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            "/telemetry/device-ejemplo",
            &[(HEADER, FP_A), ("content-type", "application/json")],
            &body,
        );
        assert_eq!(status, "HTTP/1.1 200 OK", "the fix must be stored");
    }

    /// Opens the command connection as the device.
    fn connect(&self) -> Script {
        let client = self
            .runtime
            .block_on(WsClient::connect(self.device, DEVICE, Some(FP_A)))
            .unwrap_or_else(|refused| panic!("the device connects: {refused:?}"));
        Script::run(&self.runtime, client)
    }

    /// A browser with the manual clock at `now`, on the map of the device,
    /// loaded.
    fn open(&self, now: i64) -> (Browser, View) {
        let mut browser = Browser::launch_manual(self.panel_port, now);
        browser.open("/map/device-ejemplo");
        let view = browser.wait_loaded();
        browser.quiet();
        (browser, view)
    }
}

/// The device script: reads its connection all the time (so it answers every
/// ping) and reports each command it receives.
struct Script {
    commands: mpsc::Receiver<Value>,
}

impl Script {
    fn run(runtime: &tokio::runtime::Runtime, mut client: WsClient) -> Self {
        let (report, commands) = mpsc::channel();
        runtime.spawn(async move {
            loop {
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
        Self { commands }
    }

    /// The next command the device receives, while the browser keeps
    /// running; `None` within `PAGE_DEADLINE`.
    fn command(&self, browser: &mut Browser) -> Option<Value> {
        let deadline = Instant::now() + PAGE_DEADLINE;
        while Instant::now() < deadline {
            if let Ok(command) = self.commands.try_recv() {
                return Some(command);
            }
            browser.pump(Duration::from_millis(50));
        }
        None
    }
}

/// The server with `fixes` and the map open on today showing `EARLIER`.
fn given_with(fixes: &[Fix]) -> (Live, Browser) {
    let live = Live::start(fixes);
    let (browser, view) = live.open(NOW_MS);
    assert!(
        view.is("fixes") && marker_at(&view, EARLIER),
        "the map shows the earlier fix: {view:#?}"
    );
    (live, browser)
}

fn given() -> (Live, Browser) {
    given_with(&[EARLIER])
}

/// The requests the page made with exactly `path`.
fn count(browser: &Browser, path: &str) -> usize {
    browser.requests("GET", path).len()
}

/// The range requests (`?from=`) the page made: day loads and polls.
fn ranges(browser: &Browser) -> usize {
    browser.requests_to(RANGE_PREFIX)
}

fn view(browser: &mut Browser) -> View {
    browser.view().expect("the page is loaded")
}

/// Waits until Leaflet's fit animation leaves both fixes in the bounds.
fn fitted(browser: &mut Browser, a: Fix, b: Fix) -> View {
    browser.wait_until("the map fitted to both fixes", |view| {
        matches!(view.bounds, Some(bounds) if bounds.contains(at(a)) && bounds.contains(at(b)))
    })
}

/// TC-127
#[test]
fn tc_127_the_first_periodic_request_comes_30_s_after_the_load_and_asks_after_the_last_fix() {
    let (_live, mut browser) = given();

    browser.advance(secs(29));
    let polls_at_29 = ranges(&browser) - 1;
    browser.advance(secs(1));
    let polls_at_30 = ranges(&browser) - 1;

    assert_eq!(
        (
            polls_at_29,
            polls_at_30,
            count(&browser, &poll_after(EARLIER))
        ),
        (0, 1, 1)
    );
}

/// TC-128
#[test]
fn tc_128_with_nothing_new_the_poll_repeats_every_30_s_from_the_same_fix() {
    let (_live, mut browser) = given();

    browser.advance(secs(95));

    assert_eq!(
        (ranges(&browser) - 1, count(&browser, &poll_after(EARLIER))),
        (3, 3)
    );
}

/// TC-129
#[test]
fn tc_129_no_second_poll_starts_while_one_is_in_flight_even_when_the_tab_comes_back() {
    let (_live, mut browser) = given();
    browser.route(&poll_after(EARLIER), Rule::Hold);

    browser.advance(secs(30));
    browser.wait_held(1);
    browser.advance(secs(90));
    browser.set_visible(false);
    browser.set_visible(true);

    assert_eq!(ranges(&browser) - 1, 1);
}

/// TC-129
#[test]
fn tc_129_the_next_poll_comes_30_s_after_the_previous_one_ends() {
    let (_live, mut browser) = given();
    browser.route(&poll_after(EARLIER), Rule::Hold);
    browser.advance(secs(30));
    browser.wait_held(1);
    browser.advance(secs(90));
    browser.set_visible(false);
    browser.set_visible(true);

    browser.route(&poll_after(EARLIER), Rule::Continue);
    browser.release(&poll_after(EARLIER));
    browser.advance(secs(29));
    let after_29 = ranges(&browser) - 1;
    browser.advance(secs(1));
    let after_30 = ranges(&browser) - 1;

    assert_eq!((after_29, after_30), (1, 2));
}

/// TC-130: the feature path.
#[test]
fn tc_130_a_fix_sent_through_the_device_api_appears_without_reloading() {
    let (live, mut browser) = given();
    browser.eval("window.__noReload = true");

    live.post(NEW);
    browser.advance(secs(30));
    let view = fitted(&mut browser, EARLIER, NEW);
    let no_reload = browser.eval("window.__noReload === true");

    let mut problems = Vec::new();
    if !marker_at(&view, NEW) {
        problems.push(format!("markers {:?}", view.markers));
    }
    if !circle_at(&view, NEW) {
        problems.push(format!("circles {:?}", view.circles));
    }
    if (view.last_time.as_str(), view.last_acc.as_str()) != ("09:00:00", "8 m") {
        problems.push(format!("time {:?} acc {:?}", view.last_time, view.last_acc));
    }
    if !line_through(&view, &[EARLIER, NEW]) {
        problems.push(format!("lines {:?}", view.lines));
    }
    if !view.circles.iter().all(|circle| circle.in_view) {
        problems.push("the circle is outside the map bounds".into());
    }
    if no_reload != Some(Value::Bool(true)) {
        problems.push("the page was reloaded".into());
    }
    assert!(problems.is_empty(), "{problems:#?}\n{view:#?}");
}

/// TC-131
#[test]
fn tc_131_several_fixes_in_one_answer_extend_the_line_and_the_highest_ts_is_the_last_position() {
    let (live, mut browser) = given();
    live.post(NEWER);
    live.post(NEW);

    browser.advance(secs(30));
    let view = fitted(&mut browser, EARLIER, NEWER);

    assert_eq!(
        (
            marker_at(&view, NEWER),
            view.last_time.as_str(),
            view.last_acc.as_str(),
            line_through(&view, &[EARLIER, NEW, NEWER])
        ),
        (true, "10:00:00", "5 m", true),
        "{view:#?}"
    );
}

/// TC-131
#[test]
fn tc_131_the_next_poll_asks_after_the_new_last_position() {
    let (live, mut browser) = given();
    live.post(NEWER);
    live.post(NEW);
    browser.advance(secs(30));

    browser.advance(secs(30));

    assert_eq!(count(&browser, &poll_after(NEWER)), 1);
}

/// TC-132
#[test]
fn tc_132_an_empty_answer_keeps_the_track_the_last_position_and_the_persons_framing() {
    let (_live, mut browser) = given();
    browser.eval("window.atalayaMap.setView([40.0, -3.0], 5, { animate: false }), true");

    browser.advance(secs(30));
    let framing: Option<Vec<f64>> = browser
        .eval(
            "(() => { const c = window.atalayaMap.getCenter(); \
             return [c.lat, c.lng, window.atalayaMap.getZoom()]; })()",
        )
        .and_then(|value| serde_json::from_value(value).ok());
    let view = view(&mut browser);

    assert_eq!(
        (
            count(&browser, &poll_after(EARLIER)),
            framing,
            marker_at(&view, EARLIER),
            view.last_time.as_str(),
            view.last_acc.as_str(),
            view.lines.len()
        ),
        (1, Some(vec![40.0, -3.0, 5.0]), true, "08:00:00", "15 m", 0)
    );
}

/// TC-133
#[test]
fn tc_133_an_empty_day_polls_the_whole_day() {
    let live = Live::start(&[YESTERDAY]);
    let (mut browser, loaded) = live.open(NOW_MS);
    assert_eq!(loaded.status_text, NO_FIXES, "{loaded:#?}");

    browser.advance(secs(30));

    assert_eq!(
        (
            ranges(&browser),
            count(&browser, &today_from(START_OF_TODAY))
        ),
        (2, 2)
    );
}

/// TC-133
#[test]
fn tc_133_the_first_fix_of_the_day_replaces_the_empty_message() {
    let live = Live::start(&[YESTERDAY]);
    let (mut browser, loaded) = live.open(NOW_MS);
    assert_eq!(loaded.status_text, NO_FIXES, "{loaded:#?}");
    browser.advance(secs(30));

    live.post(NEW);
    browser.advance(secs(30));
    let view = view(&mut browser);

    assert_eq!(
        (
            view.shown("status"),
            marker_at(&view, NEW),
            circle_at(&view, NEW),
            view.last_time.as_str(),
            view.last_acc.as_str(),
            view.lines.len()
        ),
        (false, true, true, "09:00:00", "8 m", 0),
        "{view:#?}"
    );
}

/// TC-134: the day's load answered `503`.
fn after_a_failed_load() -> (Live, Browser) {
    let live = Live::start(&[EARLIER]);
    let mut browser = Browser::launch_manual(live.panel_port, NOW_MS);
    browser.rule = Rule::Status(503);
    browser.open("/map/device-ejemplo");
    let view = browser.wait_loaded();
    browser.quiet();
    assert_eq!(view.status_text, LOAD_FAILED, "{view:#?}");
    browser.rule = Rule::Continue;
    (live, browser)
}

/// TC-134
#[test]
fn tc_134_after_a_failed_load_the_poll_asks_the_whole_day() {
    let (_live, mut browser) = after_a_failed_load();

    browser.advance(secs(30));

    assert_eq!(
        (
            ranges(&browser),
            count(&browser, &today_from(START_OF_TODAY))
        ),
        (2, 2)
    );
}

/// TC-134
#[test]
fn tc_134_after_a_failed_load_the_poll_replaces_the_error_with_the_fixes() {
    let (_live, mut browser) = after_a_failed_load();

    browser.advance(secs(30));
    let view = view(&mut browser);

    assert_eq!(
        (
            view.shown("status"),
            marker_at(&view, EARLIER),
            view.last_time.as_str()
        ),
        (false, true, "08:00:00"),
        "{view:#?}"
    );
}

/// TC-135
#[test]
fn tc_135_after_a_network_failure_an_empty_poll_shows_the_empty_day_message() {
    let live = Live::start(&[YESTERDAY]);
    let mut browser = Browser::launch_manual(live.panel_port, NOW_MS);
    browser.rule = Rule::Fail;
    browser.open("/map/device-ejemplo");
    let loaded = browser.wait_loaded();
    browser.quiet();
    assert_eq!(loaded.status_text, LOAD_FAILED, "{loaded:#?}");
    browser.rule = Rule::Continue;

    browser.advance(secs(30));
    let view = view(&mut browser);

    assert_eq!(
        (
            view.shown("status"),
            view.status_text.as_str(),
            view.markers.len()
        ),
        (true, NO_FIXES, 0),
        "{view:#?}"
    );
}

/// TC-136
#[test]
fn tc_136_a_poll_in_flight_shows_no_loading_indicator() {
    let (_live, mut browser) = given();
    browser.route(&poll_after(EARLIER), Rule::Hold);

    browser.advance(secs(30));
    browser.wait_held(1);
    let view = view(&mut browser);

    assert_eq!(
        (
            view.shown("status"),
            view.is("loading"),
            marker_at(&view, EARLIER)
        ),
        (false, false, true),
        "{view:#?}"
    );
}

/// How a periodic request fails in TC-137.
#[derive(Clone, Copy)]
enum Failure {
    Status503,
    Status404,
    EmptyBody,
    Network,
}

impl Failure {
    fn rule(self) -> Rule {
        match self {
            Failure::Status503 => Rule::Status(503),
            Failure::Status404 => Rule::Status(404),
            Failure::EmptyBody => Rule::Status(200),
            Failure::Network => Rule::Fail,
        }
    }
}

/// What a failed poll must not change: the last position, the status
/// element and the «Actualizar ahora» indicator.
type Shown = (bool, String, String, bool, String, Option<String>, String);

fn shown(browser: &mut Browser) -> Shown {
    let view = view(browser);
    let refresh = browser.refresh_view().expect("the page is loaded");
    (
        marker_at(&view, EARLIER),
        view.last_time,
        view.last_acc,
        view.boxes.get("status").is_some_and(|b| b.shown),
        view.status_text,
        refresh.state,
        refresh.text,
    )
}

/// TC-137: a poll failing as `failure` leaves the page as it was.
fn a_failed_poll_changes_nothing(failure: Failure) {
    let (_live, mut browser) = given();
    let before = shown(&mut browser);
    browser.route(&poll_after(EARLIER), failure.rule());

    browser.advance(secs(30));
    let after = shown(&mut browser);

    assert_eq!((count(&browser, &poll_after(EARLIER)), after), (1, before));
}

/// TC-137: after a poll failing as `failure`, the next one asks from the
/// same fix and shows the new one.
fn the_poll_after_a_failure_retries(failure: Failure) {
    let (live, mut browser) = given();
    browser.route(&poll_after(EARLIER), failure.rule());
    browser.advance(secs(30));

    live.post(NEW);
    browser.route(&poll_after(EARLIER), Rule::Continue);
    browser.advance(secs(30));
    let view = view(&mut browser);

    assert_eq!(
        (count(&browser, &poll_after(EARLIER)), marker_at(&view, NEW)),
        (2, true),
        "{view:#?}"
    );
}

/// TC-137
#[test]
fn tc_137_a_poll_answered_503_changes_nothing() {
    a_failed_poll_changes_nothing(Failure::Status503);
}

/// TC-137
#[test]
fn tc_137_a_poll_answered_404_changes_nothing() {
    a_failed_poll_changes_nothing(Failure::Status404);
}

/// TC-137
#[test]
fn tc_137_a_poll_with_an_invalid_body_changes_nothing() {
    a_failed_poll_changes_nothing(Failure::EmptyBody);
}

/// TC-137
#[test]
fn tc_137_a_poll_failed_at_the_network_changes_nothing() {
    a_failed_poll_changes_nothing(Failure::Network);
}

/// TC-137
#[test]
fn tc_137_after_a_503_poll_the_next_one_retries_and_shows_the_new_fix() {
    the_poll_after_a_failure_retries(Failure::Status503);
}

/// TC-137
#[test]
fn tc_137_after_a_404_poll_the_next_one_retries_and_shows_the_new_fix() {
    the_poll_after_a_failure_retries(Failure::Status404);
}

/// TC-137
#[test]
fn tc_137_after_an_invalid_body_the_next_poll_retries_and_shows_the_new_fix() {
    the_poll_after_a_failure_retries(Failure::EmptyBody);
}

/// TC-137
#[test]
fn tc_137_after_a_network_failure_the_next_poll_retries_and_shows_the_new_fix() {
    the_poll_after_a_failure_retries(Failure::Network);
}

/// TC-138
#[test]
fn tc_138_a_tab_hidden_for_5_minutes_makes_no_request_to_locations() {
    let (_live, mut browser) = given();
    browser.advance(secs(5));
    browser.set_visible(false);
    let before = browser.requests_to("/locations/");

    browser.advance(secs(300));

    assert_eq!(browser.requests_to("/locations/") - before, 0);
}

/// TC-139: `NEW` on the server, a poll held, the tab hidden.
fn hidden_with_a_poll_in_flight() -> (Live, Browser) {
    let (live, mut browser) = given();
    live.post(NEW);
    browser.route(&poll_after(EARLIER), Rule::Hold);
    browser.advance(secs(30));
    browser.wait_held(1);
    browser.set_visible(false);
    browser.route(&poll_after(EARLIER), Rule::Continue);
    browser.release(&poll_after(EARLIER));
    (live, browser)
}

/// TC-139
#[test]
fn tc_139_a_poll_in_flight_when_hiding_still_shows_its_answer() {
    let (_live, mut browser) = hidden_with_a_poll_in_flight();

    let view = browser.wait_until("the new fix", |view| marker_at(view, NEW));

    assert!(marker_at(&view, NEW));
}

/// TC-139
#[test]
fn tc_139_no_poll_starts_while_hidden_after_one_in_flight_ends() {
    let (_live, mut browser) = hidden_with_a_poll_in_flight();
    browser.quiet();
    let before = browser.requests_to("/locations/");

    browser.advance(secs(120));

    assert_eq!(browser.requests_to("/locations/") - before, 0);
}

/// TC-140: the tab hidden 2 minutes while the device sends `NEW`, then
/// visible again.
fn back_after_two_minutes_hidden() -> (Live, Browser) {
    let (live, mut browser) = given();
    browser.set_visible(false);
    browser.advance(secs(120));
    live.post(NEW);
    browser.set_visible(true);
    (live, browser)
}

/// TC-140
#[test]
fn tc_140_coming_back_polls_at_once_and_shows_the_new_fix() {
    let (_live, mut browser) = back_after_two_minutes_hidden();

    browser.advance(Duration::ZERO);
    let view = view(&mut browser);

    assert_eq!(
        (count(&browser, &poll_after(EARLIER)), marker_at(&view, NEW)),
        (1, true),
        "{view:#?}"
    );
}

/// TC-140
#[test]
fn tc_140_after_coming_back_the_next_poll_is_30_s_after_that_one() {
    let (_live, mut browser) = back_after_two_minutes_hidden();
    browser.advance(Duration::ZERO);
    let ranges_back = ranges(&browser);

    browser.advance(secs(29));
    let after_29 = ranges(&browser) - ranges_back;
    browser.advance(secs(1));
    let after_30 = count(&browser, &poll_after(NEW));

    assert_eq!((after_29, after_30), (0, 1));
}

/// TC-141: the map on today, then the previous day selected.
fn on_the_previous_day() -> (Live, Browser) {
    let (live, mut browser) = given_with(&[EARLIER, YESTERDAY]);
    browser.click("prev");
    browser.wait_until("yesterday's fix", |view| {
        view.is("fixes") && marker_at(view, YESTERDAY)
    });
    browser.quiet();
    (live, browser)
}

/// TC-141
#[test]
fn tc_141_the_previous_day_is_loaded_once() {
    let (_live, mut browser) = on_the_previous_day();
    let view = view(&mut browser);

    assert_eq!(
        (
            count(&browser, &yesterday_load()),
            marker_at(&view, YESTERDAY)
        ),
        (1, true)
    );
}

/// TC-141
#[test]
fn tc_141_on_the_previous_day_no_request_comes_with_time_or_visibility() {
    let (_live, mut browser) = on_the_previous_day();
    let before = browser.requests_to("/locations/");

    browser.advance(secs(300));
    browser.set_visible(false);
    browser.set_visible(true);
    browser.advance(secs(60));

    assert_eq!(browser.requests_to("/locations/") - before, 0);
}

/// TC-142
#[test]
fn tc_142_back_to_today_the_poll_restarts_30_s_after_that_load() {
    let (_live, mut browser) = on_the_previous_day();

    browser.pick("2026-11-18");
    browser.wait_until("today's fix", |view| {
        view.is("fixes") && marker_at(view, EARLIER)
    });
    browser.quiet();
    let loads = count(&browser, &today_from(START_OF_TODAY));
    browser.advance(secs(29));
    let after_29 = count(&browser, &poll_after(EARLIER));
    browser.advance(secs(1));
    let after_30 = count(&browser, &poll_after(EARLIER));

    assert_eq!((loads, after_29, after_30), (2, 0, 1));
}

/// TC-143
#[test]
fn tc_143_at_midnight_the_day_stays_and_the_poll_stops() {
    let live = Live::start(&[EARLIER]);
    let (mut browser, loaded) = live.open(1_795_042_790_000);
    assert!(marker_at(&loaded, EARLIER), "{loaded:#?}");

    browser.advance(secs(60));
    let view = view(&mut browser);

    assert_eq!((view.day.as_str(), ranges(&browser) - 1), ("2026-11-18", 0));
}

/// TC-144
#[test]
fn tc_144_an_unknown_device_never_polls() {
    let live = Live::start(&[]);
    let mut browser = Browser::launch_manual(live.panel_port, NOW_MS);
    browser.open("/map/device-inexistente");
    browser.wait_loaded();
    browser.quiet();

    browser.advance(secs(120));
    let view = view(&mut browser);

    assert_eq!(
        (
            view.status_text.as_str(),
            browser.requests_to("/locations/device-inexistente?")
        ),
        (UNKNOWN, 1)
    );
}

/// TC-145
#[test]
fn tc_145_a_poll_answer_after_a_day_change_is_ignored() {
    let (live, mut browser) = given_with(&[EARLIER, YESTERDAY]);
    live.post(NEW);
    browser.route(&poll_after(EARLIER), Rule::Hold);
    browser.advance(secs(30));
    browser.wait_held(1);

    browser.click("prev");
    browser.wait_until("yesterday's fix", |view| {
        view.is("fixes") && marker_at(view, YESTERDAY)
    });
    browser.route(&poll_after(EARLIER), Rule::Continue);
    browser.release(&poll_after(EARLIER));
    browser.quiet();
    let view = view(&mut browser);

    assert_eq!(
        (
            marker_at(&view, YESTERDAY),
            view.last_time.as_str(),
            view.last_acc.as_str(),
            view.day.as_str()
        ),
        (true, "08:00:00", "12 m", "2026-11-17"),
        "{view:#?}"
    );
}

/// TC-146: «Actualizar ahora» pressed with the device connected, then the
/// tab hidden.
fn waiting_while_hidden() -> (Live, Browser, Script) {
    let (live, mut browser) = given();
    let script = live.connect();
    browser.click("refresh");
    let refresh = browser.wait_refresh("sent");
    assert_eq!(refresh.text, SENT);
    script
        .command(&mut browser)
        .expect("the device gets REQUEST_LOCATION");
    browser.set_visible(false);
    (live, browser, script)
}

/// TC-146
#[test]
fn tc_146_the_refresh_wait_keeps_checking_while_hidden_and_the_poll_stops() {
    let (_live, mut browser, _script) = waiting_while_hidden();
    let (checks, polls) = (count(&browser, LATEST_PATH), ranges(&browser));

    browser.advance(secs(10));

    let new_checks = count(&browser, LATEST_PATH) - checks;
    assert_eq!(
        (new_checks >= 3, ranges(&browser) - polls),
        (true, 0),
        "{new_checks} checks"
    );
}

/// TC-146
#[test]
fn tc_146_the_new_fix_arrives_while_hidden() {
    let (live, mut browser, _script) = waiting_while_hidden();

    live.post(NEW);
    browser.advance(secs(4));
    let refresh = browser.wait_refresh("arrived");
    let view = view(&mut browser);

    assert_eq!(
        (refresh.text.as_str(), marker_at(&view, NEW)),
        ("Fix nuevo recibido a las 09:00:00.", true),
        "{view:#?}"
    );
}

/// TC-147
#[test]
fn tc_147_a_refresh_from_another_day_switches_to_today_and_the_poll_resumes() {
    let (live, mut browser) = given();
    let script = live.connect();
    browser.click("prev");
    browser.wait_until("the previous day", |view| view.day == "2026-11-17");
    browser.quiet();
    browser.click("refresh");
    browser.wait_refresh("sent");
    script
        .command(&mut browser)
        .expect("the device gets REQUEST_LOCATION");

    live.post(NEW);
    browser.advance(secs(2));
    let refresh = browser.wait_refresh("arrived");
    let day = view(&mut browser).day;
    browser.advance(secs(30));

    assert_eq!(
        (
            day.as_str(),
            refresh.text.as_str(),
            count(&browser, &poll_after(NEW))
        ),
        ("2026-11-18", "Fix nuevo recibido a las 09:00:00.", 1)
    );
}

/// TC-148
#[test]
fn tc_148_polls_never_touch_the_refresh_indicator() {
    let (live, mut browser) = given();
    browser.route(REFRESH_PATH, Rule::Status(503));
    browser.click("refresh");
    browser.wait_refresh("failed");

    live.post(NEW);
    browser.advance(secs(30));
    let brought = marker_at(&view(&mut browser), NEW);
    browser.route(&poll_after(NEW), Rule::Status(503));
    browser.advance(secs(30));
    let refresh = browser.refresh_view().expect("the page is loaded");

    assert_eq!(
        (
            brought,
            count(&browser, &poll_after(NEW)),
            refresh.state.as_deref(),
            refresh.text.as_str()
        ),
        (true, 1, Some("failed"), FAILED)
    );
}

/// TC-149: the refresh wait works as before beside the poll (the cases
/// TC-040 to TC-051 of `refresh_browser.rs` cover the rest).
#[test]
fn tc_149_the_refresh_wait_still_shows_the_new_fix_with_the_poll_running() {
    let (live, mut browser) = given();
    let script = live.connect();
    browser.click("refresh");
    browser.wait_refresh("sent");
    script
        .command(&mut browser)
        .expect("the device gets REQUEST_LOCATION");

    live.post(NEW);
    browser.advance(secs(2));
    let refresh = browser.wait_refresh("arrived");

    assert_eq!(refresh.text, "Fix nuevo recibido a las 09:00:00.");
}

/// TC-150
#[test]
fn tc_150_a_late_fix_is_not_asked_by_the_poll() {
    let (live, mut browser) = given();

    live.post(LATE);
    browser.advance(secs(30));
    let view = view(&mut browser);

    assert_eq!(
        (
            count(&browser, &poll_after(EARLIER)),
            marker_at(&view, EARLIER),
            view.lines.len()
        ),
        (1, true, 0)
    );
}

/// TC-150
#[test]
fn tc_150_a_late_fix_appears_when_the_day_is_loaded_again() {
    let (live, mut browser) = given();
    live.post(LATE);
    browser.advance(secs(30));

    browser.click("prev");
    browser.wait_until("the previous day", |view| view.day == "2026-11-17");
    browser.click("next");
    let view = browser.wait_until("today's line", |view| {
        view.day == "2026-11-18" && view.is("fixes") && !view.lines.is_empty()
    });

    assert!(line_through(&view, &[LATE, EARLIER]), "{view:#?}");
}

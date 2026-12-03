//! «Actualizar ahora» on the map page, in a real browser: the button, the
//! indicator of the request, and the wait for the new fix. The server is the
//! real binary on loopback ports; a script acts as the device with the
//! command connection and `POST /telemetry/{device}`.

mod browser;
mod common;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use browser::{Browser, NOW_MS, PAGE_DEADLINE, RefreshView, Rule, View};
use common::ws::{Event, WsClient};
use common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEVICE: &str = EJEMPLO;
const REFRESH_PATH: &str = "/locations/device-ejemplo/refresh";
const LATEST_PATH: &str = "/locations/device-ejemplo/latest";

const SENDING: &str = "Enviando la petición…";
const SENT: &str = "Petición enviada al device. Esperando el fix nuevo…";
const PENDING: &str = "El device no está conectado: la petición queda pendiente y se le enviará cuando se conecte. Esperando el fix nuevo…";
const FAILED: &str = "No se ha podido pedir la actualización.";

/// A fix the script sends.
#[derive(Clone, Copy)]
struct Fix {
    lat: f64,
    lon: f64,
    acc: f64,
    ts: i64,
}

/// Today's earlier fix: 2026-11-18 08:00:00 Europe/Madrid.
const EARLIER: Fix = Fix {
    lat: 10.0,
    lon: 20.0,
    acc: 15.0,
    ts: 1_794_985_200_000,
};

/// The new fix: 2026-11-18 12:00:00 Europe/Madrid.
const NEW: Fix = Fix {
    lat: 10.01,
    lon: 20.01,
    acc: 8.0,
    ts: 1_794_999_600_000,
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

static FIX_IDS: AtomicUsize = AtomicUsize::new(0);

/// The real server with `device-ejemplo` enrolled with `FP_A` and holding
/// today's earlier fix, and a runtime for the device script.
struct Live {
    _dir: TempDir,
    _server: ServerProcess,
    panel_port: u16,
    device: SocketAddr,
    runtime: tokio::runtime::Runtime,
}

impl Live {
    fn start() -> Self {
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
        live.post(EARLIER);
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
}

/// What the test asks of the device script.
enum Order {
    Ack(i64, &'static str),
    Close(mpsc::Sender<()>),
}

/// The device script: reads its connection all the time (so it answers every
/// ping), reports each command it receives, and acks or closes on order.
struct Script {
    commands: mpsc::Receiver<Value>,
    orders: tokio::sync::mpsc::UnboundedSender<Order>,
}

impl Script {
    fn run(runtime: &tokio::runtime::Runtime, mut client: WsClient) -> Self {
        let (report, commands) = mpsc::channel();
        let (orders, mut pending) = tokio::sync::mpsc::unbounded_channel::<Order>();
        runtime.spawn(async move {
            loop {
                while let Ok(order) = pending.try_recv() {
                    match order {
                        Order::Ack(id, status) => client.send_text(&ack_body(id, status)).await,
                        Order::Close(done) => {
                            client.close().await;
                            let _ = done.send(());
                            return;
                        }
                    }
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
        Self { commands, orders }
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

    fn ack(&self, id: i64, status: &'static str) {
        let _ = self.orders.send(Order::Ack(id, status));
    }

    /// Closes the connection and returns once the server has answered the
    /// close (or 1 s has passed).
    fn close(self) {
        let (done, closed) = mpsc::channel();
        let _ = self.orders.send(Order::Close(done));
        let _ = closed.recv_timeout(Duration::from_secs(2));
    }
}

/// The server with the earlier fix and a browser on the map of the device,
/// loaded on today.
fn given() -> (Live, Browser) {
    let live = Live::start();
    let mut browser = Browser::launch(live.panel_port);
    browser.open("/map/device-ejemplo");
    let view = browser.wait_loaded();
    assert!(
        view.is("fixes") && marker_at(&view, EARLIER),
        "the map shows the earlier fix: {view:#?}"
    );
    (live, browser)
}

fn refresh_now(browser: &mut Browser) -> RefreshView {
    browser
        .refresh_view()
        .expect("the page has the refresh elements")
}

/// `(state, text, usable)` of the indicator.
fn indicator(view: &RefreshView) -> (Option<String>, String, bool) {
    (view.state.clone(), view.text.clone(), view.usable())
}

fn expected(state: &str, text: &str) -> (Option<String>, String, bool) {
    (Some(state.to_string()), text.to_string(), true)
}

fn arrived_text(time: &str) -> String {
    format!("Fix nuevo recibido a las {time}.")
}

/// TC-040
#[test]
fn tc_040_the_button_appears_on_the_map_of_an_existing_device_on_any_day() {
    let (_live, mut browser) = given();
    let today = refresh_now(&mut browser);

    browser.click("prev");
    browser.wait_loaded();
    let yesterday = refresh_now(&mut browser);

    assert_eq!(
        [
            (today.button_shown, today.button_text),
            (yesterday.button_shown, yesterday.button_text)
        ],
        [
            (true, "Actualizar ahora".to_string()),
            (true, "Actualizar ahora".to_string())
        ]
    );
}

/// TC-040
#[test]
fn tc_040_an_unknown_device_has_no_button() {
    let live = Live::start();
    let mut browser = Browser::launch(live.panel_port);

    browser.open("/map/device-inexistente");
    let view = browser.wait_loaded();
    let refresh = refresh_now(&mut browser);

    assert_eq!(
        (view.state, refresh.button_shown),
        (Some("unknown-device".to_string()), false)
    );
}

/// TC-040
#[test]
fn tc_040_the_button_is_usable_on_a_narrow_screen() {
    let live = Live::start();
    let mut browser = Browser::launch(live.panel_port);
    browser.viewport(360, 740);
    browser.open("/map/device-ejemplo");
    browser.wait_loaded();

    let view = refresh_now(&mut browser);

    assert_eq!(
        (
            view.button_in_view,
            view.button_disabled,
            view.scroll_width <= view.inner_width
        ),
        (true, false, true),
        "{view:#?}"
    );
}

/// TC-040
#[test]
fn tc_040_the_button_is_reached_with_tab_and_activated_with_enter_and_space() {
    let (_live, mut browser) = given();

    browser.tab_to("refresh");
    browser.press_enter();
    let after_enter = requests_within(&mut browser, 1);
    browser.wait_refresh("pending");
    browser.tab_to("refresh");
    browser.press_space();
    let after_space = requests_within(&mut browser, 2);

    assert_eq!((after_enter, after_space), (1, 2));
}

/// The number of refresh requests once there are `count`, or after
/// `PAGE_DEADLINE`.
fn requests_within(browser: &mut Browser, count: usize) -> usize {
    let deadline = Instant::now() + PAGE_DEADLINE;
    loop {
        let seen = browser.requests("POST", REFRESH_PATH).len();
        if seen >= count || Instant::now() >= deadline {
            return seen;
        }
        browser.pump(Duration::from_millis(50));
    }
}

/// TC-041
#[test]
fn tc_041_while_the_request_is_in_flight_the_button_is_disabled_and_says_sending() {
    let (_live, mut browser) = given();
    browser.route(REFRESH_PATH, Rule::Hold);

    browser.tab_to("refresh");
    browser.press_enter();
    browser.wait_held(1);
    let first = refresh_now(&mut browser);
    browser.click("refresh");
    browser.click("refresh");
    browser.press_enter();
    browser.pump(Duration::from_secs(3));
    let later = refresh_now(&mut browser);
    browser.route(REFRESH_PATH, Rule::Continue);
    browser.release(REFRESH_PATH);
    browser.wait_refresh("pending");

    let during = |view: &RefreshView| (view.button_disabled, view.state.clone(), view.text.clone());
    let sending = (true, Some("sending".to_string()), SENDING.to_string());
    assert_eq!(
        (
            during(&first),
            during(&later),
            browser.requests("POST", REFRESH_PATH).len()
        ),
        (sending.clone(), sending, 1)
    );
}

/// TC-042
#[test]
fn tc_042_device_connected_the_page_says_the_request_was_sent() {
    let (live, mut browser) = given();
    let _script = live.connect();

    browser.click("refresh");
    let view = browser.wait_refresh("sent");

    assert_eq!(indicator(&view), expected("sent", SENT));
}

/// TC-042
#[test]
fn tc_042_device_connected_the_device_receives_request_location_sent() {
    let (live, mut browser) = given();
    let script = live.connect();

    browser.click("refresh");
    let command = script.command(&mut browser);

    assert_eq!(
        command.map(|c| (c["type"].clone(), c["status"].clone())),
        Some((Value::from("REQUEST_LOCATION"), Value::from("sent")))
    );
}

/// TC-043
#[test]
fn tc_043_device_disconnected_the_page_says_the_request_stays_pending() {
    let (_live, mut browser) = given();

    browser.click("refresh");
    let view = browser.wait_refresh("pending");

    assert_eq!(indicator(&view), expected("pending", PENDING));
}

/// TC-044: presses the button with the refresh failing as `fail` sets up,
/// then lets the device send a fix and watches the page for 15 s. The
/// periodic poll of today's map (#87) keeps running and may show the new fix:
/// the failed request starts no wait, so the indicator stays as it is and no
/// fix is checked for.
fn failed_request(fail: impl FnOnce(&mut Browser), recover: impl FnOnce(&mut Browser)) {
    let (live, mut browser) = given();
    fail(&mut browser);

    browser.click("refresh");
    let view = browser.wait_refresh("failed");
    recover(&mut browser);
    live.post(NEW);
    let checks_before = browser.requests("GET", LATEST_PATH).len();
    let watched = browser.watch(Duration::from_secs(15));

    let moved: Vec<&(View, RefreshView)> = watched
        .iter()
        .filter(|(view, refresh)| {
            !(marker_at(view, EARLIER) || marker_at(view, NEW))
                || indicator(refresh) != expected("failed", FAILED)
        })
        .collect();
    assert_eq!(
        (
            indicator(&view),
            moved.len(),
            browser.requests("GET", LATEST_PATH).len() - checks_before
        ),
        (expected("failed", FAILED), 0, 0),
        "{moved:#?}"
    );
}

/// TC-044
#[test]
fn tc_044_a_404_refresh_is_reported_and_the_map_does_not_change() {
    failed_request(
        |browser| browser.route(REFRESH_PATH, Rule::Status(404)),
        |_| {},
    );
}

/// TC-044
#[test]
fn tc_044_a_503_refresh_is_reported_and_the_map_does_not_change() {
    failed_request(
        |browser| browser.route(REFRESH_PATH, Rule::Status(503)),
        |_| {},
    );
}

/// TC-044
#[test]
fn tc_044_a_refresh_failed_offline_is_reported_and_the_map_does_not_change() {
    failed_request(
        |browser| browser.set_offline(true),
        |browser| browser.set_offline(false),
    );
}

/// TC-045
#[test]
fn tc_045_a_new_press_replaces_the_indicator() {
    let (live, mut browser) = given();
    let script = live.connect();
    browser.click("refresh");
    browser.wait_refresh("sent");
    script
        .command(&mut browser)
        .expect("the device gets the command");

    script.close();
    browser.click("refresh");
    let view = browser.wait_refresh("pending");
    let page_text = browser
        .eval("document.body.innerText")
        .and_then(|text| text.as_str().map(str::to_string))
        .unwrap_or_default();

    assert_eq!(
        (indicator(&view), page_text.contains(SENT)),
        (expected("pending", PENDING), false)
    );
}

/// How `view` differs from showing `fix` as the last position of today after
/// `EARLIER`.
fn new_fix_problems(view: &View, fix: Fix, time: &str, acc: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if view.day != "2026-11-18" {
        problems.push(format!("day {}", view.day));
    }
    if !marker_at(view, fix) {
        problems.push(format!("markers {:?}", view.markers));
    }
    let circle_ok = view.circles.len() == 1
        && same_point((view.circles[0].lat, view.circles[0].lon), at(fix))
        && (view.circles[0].radius - fix.acc).abs() < 1e-9;
    if !circle_ok {
        problems.push(format!("circles {:?}", view.circles));
    }
    if view.last_time != time || view.last_acc != acc {
        problems.push(format!("time {:?} acc {:?}", view.last_time, view.last_acc));
    }
    let line_ok = view.lines.len() == 1
        && view.lines[0].len() == 2
        && same_point(view.lines[0][0], at(EARLIER))
        && same_point(view.lines[0][1], at(fix));
    if !line_ok {
        problems.push(format!("lines {:?}", view.lines));
    }
    match view.bounds {
        Some(bounds) if bounds.contains(at(EARLIER)) && bounds.contains(at(fix)) => {}
        bounds => problems.push(format!("bounds {bounds:?}")),
    }
    problems
}

/// TC-046
#[test]
fn tc_046_device_connected_the_new_fix_appears_without_reloading() {
    let (live, mut browser) = given();
    let script = live.connect();

    browser.click("refresh");
    let command = script
        .command(&mut browser)
        .expect("the device gets REQUEST_LOCATION");
    live.post(NEW);
    script.ack(command["id"].as_i64().unwrap_or_default(), "ok");
    let refresh = browser.wait_refresh("arrived");
    // Leaflet animates `fitBounds`: wait for the map to settle on both fixes
    // instead of reading its bounds mid-animation.
    let view = browser.wait_until(
        "the map fitted to both fixes",
        |view| matches!(view.bounds, Some(b) if b.contains(at(EARLIER)) && b.contains(at(NEW))),
    );

    let mut problems = new_fix_problems(&view, NEW, "12:00:00", "8 m");
    if refresh.text != arrived_text("12:00:00") {
        problems.push(format!("indicator {:?}", refresh.text));
    }
    if browser.requests("GET", "/map/device-ejemplo").len() != 1 {
        problems.push("the page was reloaded".into());
    }
    assert!(problems.is_empty(), "{problems:#?}\n{view:#?}");
}

/// TC-046
#[test]
fn tc_046_after_the_new_fix_arrives_the_page_stops_checking() {
    let (live, mut browser) = given();
    let script = live.connect();
    browser.click("refresh");
    script
        .command(&mut browser)
        .expect("the device gets REQUEST_LOCATION");
    live.post(NEW);
    browser.wait_refresh("arrived");
    browser.settle();

    let checks = browser.requests("GET", LATEST_PATH).len();
    browser.pump(Duration::from_secs(6));

    assert_eq!(browser.requests("GET", LATEST_PATH).len(), checks);
}

/// TC-047
#[test]
fn tc_047_device_disconnected_the_fix_appears_when_the_device_connects_later() {
    let (live, mut browser) = given();
    browser.click("refresh");
    browser.wait_refresh("pending");

    browser.pump(Duration::from_secs(120));
    let waiting = refresh_now(&mut browser);
    let script = live.connect();
    let command = script.command(&mut browser);
    live.post(NEW);
    let refresh = browser.wait_refresh_for("arrived", PAGE_DEADLINE, |view| view.is("arrived"));
    let view = browser.view().expect("the page is loaded");

    assert_eq!(
        (
            waiting.state,
            command.map(|c| c["type"].clone()),
            refresh.text,
            marker_at(&view, NEW)
        ),
        (
            Some("pending".to_string()),
            Some(Value::from("REQUEST_LOCATION")),
            arrived_text("12:00:00"),
            true
        )
    );
}

/// TC-048
#[test]
fn tc_048_viewing_another_day_the_page_switches_to_today_when_the_fix_arrives() {
    let (live, mut browser) = given();
    let script = live.connect();
    browser.click("prev");
    browser.wait_loaded();

    browser.click("refresh");
    script
        .command(&mut browser)
        .expect("the device gets REQUEST_LOCATION");
    live.post(NEW);
    browser.wait_refresh("arrived");
    let view = browser.wait_until("today with the new fix", |view| {
        view.is("fixes") && marker_at(view, NEW)
    });

    assert_eq!(view.day, "2026-11-18");
}

/// TC-048
#[test]
fn tc_048_choosing_another_day_after_pressing_still_switches_to_today() {
    let (live, mut browser) = given();
    let script = live.connect();

    browser.click("refresh");
    script
        .command(&mut browser)
        .expect("the device gets REQUEST_LOCATION");
    browser.click("prev");
    browser.wait_loaded();
    live.post(NEW);
    browser.wait_refresh("arrived");
    let view = browser.wait_until("today with the new fix", |view| {
        view.is("fixes") && marker_at(view, NEW)
    });

    assert_eq!(view.day, "2026-11-18");
}

/// TC-049
#[test]
fn tc_049_a_fix_received_before_the_press_does_not_count() {
    let (live, mut browser) = given();
    live.post(Fix {
        lat: 10.005,
        lon: 20.005,
        acc: 10.0,
        ts: 1_794_996_000_000,
    });

    browser.click("refresh");
    browser.wait_refresh("pending");
    let watched = browser.watch(Duration::from_secs(20));

    let not_waiting: Vec<&RefreshView> = watched
        .iter()
        .map(|(_, refresh)| refresh)
        .filter(|refresh| !refresh.is("pending"))
        .collect();
    assert!(not_waiting.is_empty(), "{not_waiting:#?}");
}

/// TC-049
#[test]
fn tc_049_a_fix_received_after_the_press_counts_even_with_the_device_clock_behind() {
    let (live, mut browser) = given();
    browser.click("refresh");
    browser.wait_refresh("pending");

    // 2 minutes before the press on the page's clock: 11:58:00.
    live.post(Fix {
        lat: 10.02,
        lon: 20.02,
        acc: 5.0,
        ts: NOW_MS - 120_000,
    });
    let view = browser.wait_refresh("arrived");

    assert_eq!(view.text, arrived_text("11:58:00"));
}

/// TC-050: the checks fail as `fail` sets up for 30 s while the device sends
/// the new fix, then work again. The periodic poll of today's map (#87) keeps
/// running and may show the new fix meanwhile, but only a working check ends
/// the wait.
fn failing_checks(fail: impl FnOnce(&mut Browser), recover: impl FnOnce(&mut Browser)) {
    let (live, mut browser) = given();
    browser.click("refresh");
    browser.wait_refresh("pending");

    fail(&mut browser);
    live.post(NEW);
    let watched = browser.watch(Duration::from_secs(30));
    recover(&mut browser);
    let refresh = browser.wait_refresh("arrived");
    let view = browser.view().expect("the page is loaded");

    let changed: Vec<&(View, RefreshView)> = watched
        .iter()
        .filter(|(view, refresh)| {
            !(marker_at(view, EARLIER) || marker_at(view, NEW)) || !refresh.is("pending")
        })
        .collect();
    assert_eq!(
        (changed.len(), refresh.is("arrived"), marker_at(&view, NEW)),
        (0, true, true),
        "{changed:#?}"
    );
}

/// TC-050
#[test]
fn tc_050_checks_answering_503_keep_the_map_and_keep_waiting() {
    failing_checks(
        |browser| browser.route(LATEST_PATH, Rule::Status(503)),
        |browser| browser.route(LATEST_PATH, Rule::Continue),
    );
}

/// TC-050
#[test]
fn tc_050_checks_failing_offline_keep_the_map_and_keep_waiting() {
    failing_checks(
        |browser| browser.set_offline(true),
        |browser| browser.set_offline(false),
    );
}

/// TC-051
#[test]
fn tc_051_reloading_stops_waiting() {
    let (_live, mut browser) = given();
    browser.click("refresh");
    browser.wait_refresh("pending");

    browser.reload();
    browser.wait_loaded();
    let view = refresh_now(&mut browser);

    assert_eq!(
        (view.state, view.status_shown),
        (Some("idle".to_string()), false)
    );
}

/// TC-051
#[test]
fn tc_051_after_a_reload_the_command_stays_on_the_server() {
    let (live, mut browser) = given();
    browser.click("refresh");
    browser.wait_refresh("pending");
    browser.reload();
    browser.wait_loaded();

    let script = live.connect();
    let command = script.command(&mut browser);

    assert_eq!(
        command.map(|c| c["type"].clone()),
        Some(Value::from("REQUEST_LOCATION"))
    );
}

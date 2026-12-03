//! The device status block of the map page in a real browser: battery,
//! network and "última vez visto" next to the map, and the message of every
//! other state. The server is the real binary on loopback ports; telemetry
//! reaches it only through `POST /telemetry/{device}` on the device listener.
//!
//! Most cases freeze the browser clock at `L + Δ`, where `L` is the last
//! contact the panel reports before the page is opened.

mod browser;
mod common;

use std::net::SocketAddr;

use browser::{Browser, Rule, StatusView};
use common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV_1: &str = "dev-ejemplo-1";
const DEV_2: &str = "dev-ejemplo-2";
/// 64 × `a`, enrolled for `dev-ejemplo-1`.
const FP_1: &str = FP_A;
/// 64 × `b`, enrolled for `dev-ejemplo-2`.
const FP_2: &str = FP_B;

const LOADING_TEXT: &str = "Cargando estado…";
const NO_SAMPLES_TEXT: &str = "No hay datos de batería ni de red.";
const NEVER_TEXT: &str = "El device no ha reportado nunca.";
const ERROR_TEXT: &str = "No se ha podido cargar el estado.";
/// The unknown-device message of the map (#14).
const UNKNOWN_TEXT: &str = "El device no existe.";

/// Texts that only a battery, network or last-seen value contains.
const VALUE_TEXTS: [&str; 9] = [
    "%",
    "cargando",
    "sin cargar",
    "WiFi",
    "Datos móviles",
    "Sin red",
    "dBm",
    "señal desconocida",
    "hace ",
];

/// The texts `S_NEW` shows.
const S_NEW_TEXTS: [&str; 4] = ["72 %", "sin cargar", "Datos móviles", "-90 dBm"];

/// Sample `S_OLD` of the test cases.
fn s_old() -> Value {
    json!({
        "id": "sample-0001", "ts": 1700000000000_i64,
        "battery": {"level": 90, "charging": true},
        "network": {"type": "wifi", "signal": -50},
    })
}

/// Sample `S_NEW` of the test cases.
fn s_new() -> Value {
    json!({
        "id": "sample-0002", "ts": 1700000060000_i64,
        "battery": {"level": 72, "charging": false},
        "network": {"type": "mobile", "signal": -90},
    })
}

/// Fix `F1` of the test cases.
fn f1() -> Value {
    json!({"id": "fix-0001", "lat": 0.001, "lon": 0.001, "acc": 15, "ts": 1700000030000_i64, "prov": "gps"})
}

/// One sample with `battery` and `network`.
fn sample_with(battery: Value, network: Value) -> Value {
    json!({"id": "sample-0001", "ts": 1700000000000_i64, "battery": battery, "network": network})
}

/// A fix near `0, 0` at `ts`.
fn fix_at(ts: i64) -> Value {
    json!({"id": "fix-0001", "lat": 0.001, "lon": 0.001, "acc": 15, "ts": ts, "prov": "gps"})
}

/// The real server on a temporary database.
struct Panel {
    _dir: TempDir,
    _server: ServerProcess,
    device: SocketAddr,
    panel: SocketAddr,
}

impl Panel {
    /// Enrols every `(device, fingerprint)` of `enrolled`, then starts the
    /// server.
    fn new(enrolled: &[(&str, &str)]) -> Self {
        let dir = TempDir::new().unwrap();
        let (device_port, panel_port) = (free_port(), free_port());
        let cli = Cli::database(&dir.path().join("atalaya.db"))
            .env("ATALAYA_DEVICE_PORT", device_port.to_string())
            .env("ATALAYA_PANEL_PORT", panel_port.to_string());
        for (device, fingerprint) in enrolled {
            cli.enrol(device, NAME, fingerprint);
        }
        let server = cli.start_server();
        assert!(server.start_line.is_some(), "the server starts");
        Self {
            _dir: dir,
            _server: server,
            device: ([127, 0, 0, 1], device_port).into(),
            panel: ([127, 0, 0, 1], panel_port).into(),
        }
    }

    fn panel_port(&self) -> u16 {
        self.panel.port()
    }

    /// Sends `body` for `device` with `fingerprint`; it must be accepted.
    fn send(&self, device: &str, fingerprint: &str, body: &str) {
        let (status, reply) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            &format!("/telemetry/{device}"),
            &[(HEADER, fingerprint), ("content-type", "application/json")],
            body,
        );
        assert_eq!(
            status,
            "HTTP/1.1 200 OK",
            "the batch must be accepted: {}",
            String::from_utf8_lossy(&reply)
        );
    }

    /// `L`: the last contact of `device` as `GET /status/{device}` reports
    /// it.
    fn last_contact(&self, device: &str) -> i64 {
        let (status, body) =
            exchange_over_tcp_blocking(self.panel, "GET", &format!("/status/{device}"), &[], "");
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        body["last_contact"]
            .as_i64()
            .unwrap_or_else(|| panic!("the status of {device} has a last contact: {status} {body}"))
    }
}

/// The server with `dev-ejemplo-1` enrolled and `body` accepted for it.
fn reported(body: &str) -> Panel {
    let panel = Panel::new(&[(DEV_1, FP_1)]);
    panel.send(DEV_1, FP_1, body);
    panel
}

/// A browser on `panel` with its clock frozen at `L + delta`, `L` being the
/// last contact of `dev-ejemplo-1`.
fn browser_at(panel: &Panel, delta: i64) -> (Browser, i64) {
    let l = panel.last_contact(DEV_1);
    (Browser::launch_frozen(panel.panel_port(), l + delta), l)
}

/// Opens the map of `device` and waits for the status to load.
fn open(browser: &mut Browser, device: &str) -> StatusView {
    browser.open(&format!("/map/{device}"));
    browser.wait_status_loaded()
}

/// How `view` differs from showing every `visible` text in the status block
/// and none of the `hidden` texts anywhere on the page.
fn text_problems(view: &StatusView, visible: &[&str], hidden: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    for text in visible {
        if !view.text.contains(text) {
            problems.push(format!("{text:?} is not visible in the status block"));
        }
    }
    for text in hidden {
        if view.page_text.contains(text) {
            problems.push(format!("{text:?} is visible"));
        }
    }
    problems
}

/// How `view` differs from the `ok` state with the texts of `S_NEW` and
/// `last_seen`.
fn s_new_problems(view: &StatusView, last_seen: &str) -> Vec<String> {
    let mut problems = text_problems(view, &S_NEW_TEXTS, &["90 %", "WiFi", "15 %", "Sin red"]);
    if !view.is("ok") {
        problems.push(format!("state {:?}, expected ok", view.state));
    }
    if view.last_seen != last_seen {
        problems.push(format!(
            "last seen {:?}, expected {last_seen:?}",
            view.last_seen
        ));
    }
    problems
}

/// How `view` differs from showing only the message `text` of `state`,
/// with no battery, network or last-seen value.
fn message_problems(view: &StatusView, state: &str, text: &str) -> Vec<String> {
    let mut problems = text_problems(view, &[], &VALUE_TEXTS);
    if !view.is(state) || view.message != text {
        problems.push(format!(
            "state {:?} message {:?}, expected {state} {text:?}",
            view.state, view.message
        ));
    }
    problems
}

fn check(problems: Vec<String>, view: &StatusView) {
    assert!(problems.is_empty(), "{problems:#?}\nview: {view:#?}");
}

fn tagged(problems: Vec<String>, tag: &str) -> Vec<String> {
    problems
        .into_iter()
        .map(|problem| format!("{tag}: {problem}"))
        .collect()
}

// ---------------------------------------------------------------------------
// TC-001
// ---------------------------------------------------------------------------

/// TC-001
#[test]
fn tc_001_feature_path_reported_and_never_reported_devices() {
    let panel = Panel::new(&[(DEV_1, FP_1), (DEV_2, FP_2)]);
    panel.send(
        DEV_1,
        FP_1,
        &batch(&[fix_at(now_ms())], &[s_new(), s_old()]),
    );
    let start = now_ms();
    let mut browser = Browser::launch_frozen(panel.panel_port(), start);
    let mut problems = Vec::new();

    browser.route("/status/", Rule::Hold);
    browser.open(&format!("/map/{DEV_1}"));
    browser.wait_held(1);
    let held = browser.wait_status_for("a state", browser::PAGE_DEADLINE, |view| {
        view.state.is_some()
    });
    if !held.is("loading") || held.message != LOADING_TEXT {
        problems.push(format!(
            "held: state {:?} message {:?}, expected loading",
            held.state, held.message
        ));
    }
    browser.route("/status/", Rule::Continue);
    browser.release("/status/");
    let opened = browser.wait_status_loaded();
    problems.extend(tagged(
        s_new_problems(&opened, "hace menos de 1 min"),
        "opened",
    ));

    browser.set_clock(start + 121_000);
    let later = browser.wait_status_for("a later last seen", browser::PAGE_DEADLINE, |view| {
        view.last_seen != "hace menos de 1 min"
    });
    problems.extend(tagged(s_new_problems(&later, "hace 2 min"), "121 s later"));
    let requests = browser.requests_to(&format!("/status/{DEV_1}"));
    if requests != 1 {
        problems.push(format!("{requests} status requests, expected 1"));
    }

    browser.click("prev");
    browser.wait_loaded();
    let previous = browser.status_view().expect("the page is loaded");
    problems.extend(tagged(
        s_new_problems(&previous, "hace 2 min"),
        "previous day",
    ));

    let never = open(&mut browser, DEV_2);
    problems.extend(tagged(message_problems(&never, "never", NEVER_TEXT), DEV_2));

    check(problems, &never);
}

// ---------------------------------------------------------------------------
// TC-018
// ---------------------------------------------------------------------------

/// The status texts of one accepted sample, with the clock at `L + 10 s`.
fn texts_of_one_sample(battery: Value, network: Value, visible: &[&str], hidden: &[&str]) {
    let panel = reported(&samples_only(&[sample_with(battery, network)]));
    let (mut browser, _) = browser_at(&panel, 10_000);

    let view = open(&mut browser, DEV_1);

    let mut problems = text_problems(&view, visible, hidden);
    if view.last_seen != "hace menos de 1 min" {
        problems.push(format!("last seen {:?}", view.last_seen));
    }
    check(problems, &view);
}

/// TC-018, row a
#[test]
fn tc_018_wifi_with_signal_while_charging() {
    texts_of_one_sample(
        json!({"level": 90, "charging": true}),
        json!({"type": "wifi", "signal": -50}),
        &["90 %", "cargando", "WiFi", "-50 dBm"],
        &["sin cargar", "señal desconocida"],
    );
}

/// TC-018, row b
#[test]
fn tc_018_mobile_with_signal_not_charging() {
    texts_of_one_sample(
        json!({"level": 72, "charging": false}),
        json!({"type": "mobile", "signal": -90}),
        &["72 %", "sin cargar", "Datos móviles", "-90 dBm"],
        &["señal desconocida"],
    );
}

/// TC-018, row c
#[test]
fn tc_018_mobile_without_signal_shows_unknown_signal() {
    texts_of_one_sample(
        json!({"level": 0, "charging": false}),
        json!({"type": "mobile"}),
        &["0 %", "Datos móviles", "señal desconocida"],
        &["dBm"],
    );
}

/// TC-018, row d
#[test]
fn tc_018_wifi_without_signal_shows_unknown_signal() {
    texts_of_one_sample(
        json!({"level": 100, "charging": true}),
        json!({"type": "wifi"}),
        &["100 %", "cargando", "WiFi", "señal desconocida"],
        &["dBm"],
    );
}

/// TC-018, row e
#[test]
fn tc_018_no_network_shows_no_signal_at_all() {
    texts_of_one_sample(
        json!({"level": 15, "charging": false}),
        json!({"type": "none"}),
        &["15 %", "Sin red"],
        &["dBm", "señal desconocida"],
    );
}

/// TC-018, row f
#[test]
fn tc_018_a_signal_of_zero_is_shown() {
    texts_of_one_sample(
        json!({"level": 50, "charging": false}),
        json!({"type": "wifi", "signal": 0}),
        &["WiFi", "0 dBm"],
        &["señal desconocida"],
    );
}

// ---------------------------------------------------------------------------
// TC-019
// ---------------------------------------------------------------------------

/// TC-019
#[test]
fn tc_019_last_seen_rounds_down_and_switches_unit_at_each_threshold() {
    let panel = reported(&samples_only(&[s_new()]));
    let (mut browser, l) = browser_at(&panel, 0);
    let rows: [(i64, &str); 10] = [
        (0, "hace menos de 1 min"),
        (59_999, "hace menos de 1 min"),
        (60_000, "hace 1 min"),
        (119_999, "hace 1 min"),
        (3_599_999, "hace 59 min"),
        (3_600_000, "hace 1 h"),
        (86_399_999, "hace 23 h"),
        (86_400_000, "hace 1 d"),
        (864_000_000, "hace 10 d"),
        (-60_000, "hace menos de 1 min"),
    ];

    let mut problems = Vec::new();
    let mut last = None;
    for (delta, expected) in rows {
        browser.set_clock(l + delta);
        let view = open(&mut browser, DEV_1);
        if view.last_seen != expected {
            problems.push(format!(
                "Δ {delta}: last seen {:?}, expected {expected:?}",
                view.last_seen
            ));
        }
        last = Some(view);
    }

    check(problems, &last.expect("every row opened the page"));
}

/// TC-019, row "3 h"
#[test]
fn tc_019_three_hours_with_no_network() {
    let panel = reported(&samples_only(&[sample_with(
        json!({"level": 72, "charging": false}),
        json!({"type": "none"}),
    )]));
    let (mut browser, _) = browser_at(&panel, 10_800_000);

    let view = open(&mut browser, DEV_1);

    let mut problems = text_problems(&view, &["Sin red"], &[]);
    if view.last_seen != "hace 3 h" {
        problems.push(format!("last seen {:?}", view.last_seen));
    }
    check(problems, &view);
}

// ---------------------------------------------------------------------------
// TC-020
// ---------------------------------------------------------------------------

/// TC-020
#[test]
fn tc_020_elapsed_time_updates_without_asking_the_server_again() {
    let panel = reported(&samples_only(&[s_new()]));
    let (mut browser, l) = browser_at(&panel, 30_000);
    let mut problems = Vec::new();

    let opened = open(&mut browser, DEV_1);
    if opened.last_seen != "hace menos de 1 min" {
        problems.push(format!("opened: last seen {:?}", opened.last_seen));
    }
    browser.set_clock(l + 90_000);
    browser.wait_last_seen("hace 1 min");
    browser.set_clock(l + 3_690_000);
    let last = browser.wait_last_seen("hace 1 h");
    let requests = browser.requests_to(&format!("/status/{DEV_1}"));
    if requests != 1 {
        problems.push(format!("{requests} status requests, expected 1"));
    }

    check(problems, &last);
}

// ---------------------------------------------------------------------------
// TC-021
// ---------------------------------------------------------------------------

/// TC-021
#[test]
fn tc_021_a_never_reported_device_shows_the_never_reported_message() {
    let panel = Panel::new(&[(DEV_1, FP_1), (DEV_2, FP_2)]);
    panel.send(DEV_1, FP_1, &samples_only(&[s_new()]));
    let mut browser = Browser::launch_frozen(panel.panel_port(), now_ms());

    let view = open(&mut browser, DEV_2);

    check(message_problems(&view, "never", NEVER_TEXT), &view);
}

// ---------------------------------------------------------------------------
// TC-022
// ---------------------------------------------------------------------------

/// TC-022
#[test]
fn tc_022_a_contact_without_samples_shows_last_seen_and_no_battery_or_network_data() {
    let panel = reported(&fixes_only(&[f1()]));
    let (mut browser, _) = browser_at(&panel, 300_000);

    let view = open(&mut browser, DEV_1);

    let mut problems = text_problems(
        &view,
        &[],
        &[
            "%",
            "WiFi",
            "Datos móviles",
            "Sin red",
            "dBm",
            "señal desconocida",
        ],
    );
    if !view.is("no-samples") || view.message != NO_SAMPLES_TEXT {
        problems.push(format!(
            "state {:?} message {:?}, expected no-samples",
            view.state, view.message
        ));
    }
    if view.last_seen != "hace 5 min" {
        problems.push(format!("last seen {:?}", view.last_seen));
    }
    check(problems, &view);
}

// ---------------------------------------------------------------------------
// TC-023
// ---------------------------------------------------------------------------

/// TC-023
#[test]
fn tc_023_changing_day_does_not_change_the_status() {
    let panel = reported(&samples_only(&[s_new()]));
    let (mut browser, _) = browser_at(&panel, 300_000);
    let opened = open(&mut browser, DEV_1);
    assert!(
        s_new_problems(&opened, "hace 5 min").is_empty(),
        "{opened:#?}"
    );
    panel.send(
        DEV_1,
        FP_1,
        &samples_only(&[json!({
            "id": "sample-0003", "ts": 1700000999000_i64,
            "battery": {"level": 15, "charging": false}, "network": {"type": "none"},
        })]),
    );
    let mut problems = Vec::new();
    let mut last = opened;

    for (step, action) in [
        ("first previous day", "prev"),
        ("second previous day", "prev"),
        ("picked date", "2026-01-15"),
        ("next day", "next"),
    ] {
        if action.starts_with("2026") {
            browser.pick(action);
        } else {
            browser.click(action);
        }
        browser.wait_loaded();
        last = browser.status_view().expect("the page is loaded");
        problems.extend(tagged(s_new_problems(&last, "hace 5 min"), step));
    }
    let requests = browser.requests_to("/status/");
    if requests != 1 {
        problems.push(format!("{requests} status requests, expected 1"));
    }

    check(problems, &last);
}

// ---------------------------------------------------------------------------
// TC-024
// ---------------------------------------------------------------------------

/// How `view` differs from the loading indication with no value shown.
fn loading_problems(view: &StatusView) -> Vec<String> {
    let mut problems = text_problems(
        view,
        &[],
        &["%", "WiFi", "Datos móviles", "Sin red", "hace "],
    );
    if !view.is("loading") || view.message != LOADING_TEXT {
        problems.push(format!(
            "state {:?} message {:?}, expected loading",
            view.state, view.message
        ));
    }
    problems
}

/// How `view` differs from a loaded status that shows `72 %` and no
/// loading indication.
fn loaded_problems(view: &StatusView) -> Vec<String> {
    let mut problems = text_problems(view, &["72 %"], &[LOADING_TEXT]);
    if !view.is("ok") {
        problems.push(format!("state {:?}, expected ok", view.state));
    }
    problems
}

/// TC-024
#[test]
fn tc_024_the_page_shows_that_the_status_is_loading() {
    let panel = reported(&samples_only(&[s_new()]));
    let mut browser = Browser::launch_frozen(panel.panel_port(), now_ms());
    browser.route("/status/", Rule::Hold);
    let mut problems = Vec::new();

    browser.open(&format!("/map/{DEV_1}"));
    browser.wait_held(1);
    let held = browser.wait_status_for("a state", browser::PAGE_DEADLINE, |view| {
        view.state.is_some()
    });
    problems.extend(tagged(loading_problems(&held), "held"));
    browser.route("/status/", Rule::Continue);
    browser.release("/status/");
    let loaded = browser.wait_status_loaded();
    problems.extend(tagged(loaded_problems(&loaded), "released"));

    check(problems, &loaded);
}

/// TC-024, corner case
#[test]
fn tc_024_the_status_keeps_loading_while_the_trace_is_shown() {
    let panel = reported(&batch(&[fix_at(now_ms())], &[s_new()]));
    let mut browser = Browser::launch_frozen(panel.panel_port(), now_ms());
    browser.route("/status/", Rule::Hold);
    browser.rule = Rule::Hold;
    let mut problems = Vec::new();

    browser.open(&format!("/map/{DEV_1}"));
    browser.wait_held(2);
    browser.rule = Rule::Continue;
    browser.release("/locations/");
    let map = browser.wait_loaded();
    if !map.is("fixes") || map.markers.len() != 1 {
        problems.push(format!(
            "map state {:?} markers {:?}, expected the trace",
            map.state, map.markers
        ));
    }
    let held = browser.status_view().expect("the page is loaded");
    problems.extend(tagged(loading_problems(&held), "fixes shown, status held"));
    browser.route("/status/", Rule::Continue);
    browser.release("/status/");
    let loaded = browser.wait_status_loaded();
    problems.extend(tagged(loaded_problems(&loaded), "released"));

    check(problems, &loaded);
}

// ---------------------------------------------------------------------------
// TC-025
// ---------------------------------------------------------------------------

/// Opens the map with the status request answered by `rule` and the
/// advancing clock of #14 (2026-11-18 12:00:00 Europe/Madrid).
fn status_failing_with(rule: Rule) {
    let panel = reported(&batch(
        &[json!({
            "id": "fix-0001", "lat": 0.0030, "lon": 0.0010, "acc": 25,
            "ts": 1794993330000_i64, "prov": "network",
        })],
        &[s_new()],
    ));
    let mut browser = Browser::launch(panel.panel_port());
    browser.route("/status/", rule);

    browser.open(&format!("/map/{DEV_1}"));
    let map = browser.wait_loaded();
    let status = browser.wait_status_loaded();

    let mut problems = message_problems(&status, "error", ERROR_TEXT);
    let marker_ok = map.markers.len() == 1
        && (map.markers[0].0 - 0.0030).abs() < 1e-9
        && (map.markers[0].1 - 0.0010).abs() < 1e-9;
    if !map.is("fixes") || !marker_ok || map.last_time != "10:15:30" {
        problems.push(format!(
            "map state {:?} markers {:?} time {:?}, expected the marker at 0.0030, 0.0010 \
             with 10:15:30",
            map.state, map.markers, map.last_time
        ));
    }
    browser.click("prev");
    let previous = browser.wait_loaded();
    if previous.day != "2026-11-17" || !previous.is("empty") {
        problems.push(format!(
            "previous day: day {:?} state {:?}, expected 2026-11-17 empty",
            previous.day, previous.state
        ));
    }

    check(problems, &status);
}

/// TC-025, run 1
#[test]
fn tc_025_a_503_status_shows_the_error_and_the_map_keeps_working() {
    status_failing_with(Rule::Status(503));
}

/// TC-025, run 2
#[test]
fn tc_025_a_500_status_shows_the_error_and_the_map_keeps_working() {
    status_failing_with(Rule::Status(500));
}

/// TC-025, run 3
#[test]
fn tc_025_a_network_failure_shows_the_error_and_the_map_keeps_working() {
    status_failing_with(Rule::Fail);
}

// ---------------------------------------------------------------------------
// TC-026
// ---------------------------------------------------------------------------

/// TC-026
#[test]
fn tc_026_an_unknown_device_shows_the_unknown_device_message_and_no_status() {
    let panel = reported(&samples_only(&[s_new()]));
    let mut browser = Browser::launch_frozen(panel.panel_port(), now_ms());

    browser.open("/map/dev-no-existe");
    let map = browser.wait_loaded();
    let status = browser.wait_status_loaded();

    let mut hidden: Vec<&str> = VALUE_TEXTS.to_vec();
    hidden.extend([NEVER_TEXT, ERROR_TEXT, LOADING_TEXT, NO_SAMPLES_TEXT]);
    let mut problems = text_problems(&status, &[], &hidden);
    if !map.is("unknown-device") || map.status_text != UNKNOWN_TEXT || !map.shown("status") {
        problems.push(format!(
            "map state {:?} text {:?} shown {}, expected {UNKNOWN_TEXT:?}",
            map.state,
            map.status_text,
            map.shown("status")
        ));
    }
    if status.shown("device-status") {
        problems.push("the status block is shown".into());
    }
    check(problems, &status);
}

// ---------------------------------------------------------------------------
// TC-027
// ---------------------------------------------------------------------------

/// The map and the status texts are visible together at `width` ×
/// `height`, without scrolling sideways and without any click.
fn visible_next_to_the_map(width: u32, height: u32) {
    let panel = reported(&samples_only(&[s_new()]));
    let (mut browser, _) = browser_at(&panel, 10_000);
    browser.viewport(width, height);

    let view = open(&mut browser, DEV_1);

    let mut problems = s_new_problems(&view, "hace menos de 1 min");
    for id in [
        "map",
        "battery-level",
        "battery-charging",
        "network-type",
        "network-signal",
        "last-seen-text",
    ] {
        if !view.in_view(id) {
            problems.push(format!("#{id} is not visible at {width} × {height}"));
        }
    }
    if view.scroll_width > view.inner_width {
        problems.push(format!(
            "horizontal scrolling: {} > {}",
            view.scroll_width, view.inner_width
        ));
    }
    check(problems, &view);
}

/// TC-027
#[test]
fn tc_027_status_visible_next_to_the_map_on_a_narrow_screen() {
    visible_next_to_the_map(360, 640);
}

/// TC-027
#[test]
fn tc_027_status_visible_next_to_the_map_on_a_wide_screen() {
    visible_next_to_the_map(1280, 800);
}

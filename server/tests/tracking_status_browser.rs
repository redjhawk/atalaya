//! The «Rastreo: …» line of the device status block in a real browser
//! (issue #86). The server is the real binary on loopback ports; telemetry
//! reaches it only through `POST /telemetry/{device}` on the device listener.
//! The browser runs in the `Europe/Madrid` time zone.

mod browser;
mod common;

use std::net::SocketAddr;

use browser::{Browser, Rule, StatusView};
use common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV_1: &str = "dev-ejemplo-1";
const DEV_2: &str = "dev-ejemplo-2";

const L_MOV: &str = "Rastreo: en movimiento";
const L_RED: &str = "Rastreo: reducido (batería baja)";
const L_NOP: &str = "Rastreo: sin permiso de ubicación";

/// 2023-11-14 10:05 CET.
const SINCE_1005: i64 = 1_699_952_700_000;
/// 2023-11-14 09:30 CET.
const SINCE_0930: i64 = 1_699_950_600_000;
/// 2023-11-14 00:07 CET.
const SINCE_0007: i64 = 1_699_916_820_000;
/// 2023-07-01 10:05 CEST.
const SINCE_SUMMER: i64 = 1_688_198_700_000;

/// `S(id, ts)` of the test cases.
fn s(id: &str, ts: i64) -> Value {
    json!({
        "id": id, "ts": ts,
        "battery": {"level": 12, "charging": false},
        "network": {"type": "mobile"},
    })
}

/// `S(id, ts) + T`.
fn st(id: &str, ts: i64, tracking: Value) -> Value {
    set(s(id, ts), "tracking", tracking)
}

fn still_since(since: i64) -> Value {
    json!({"state": "still", "since": since})
}

/// The real server on a temporary database with `dev-ejemplo-1` and
/// `dev-ejemplo-2` enrolled.
struct Panel {
    _dir: TempDir,
    _server: ServerProcess,
    device: SocketAddr,
    panel: SocketAddr,
}

impl Panel {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let (device_port, panel_port) = (free_port(), free_port());
        let cli = Cli::database(&dir.path().join("atalaya.db"))
            .env("ATALAYA_DEVICE_PORT", device_port.to_string())
            .env("ATALAYA_PANEL_PORT", panel_port.to_string());
        cli.enrol(DEV_1, NAME, FP_A);
        cli.enrol(DEV_2, NAME, FP_B);
        let server = cli.start_server();
        assert!(server.start_line.is_some(), "the server starts");
        Self {
            _dir: dir,
            _server: server,
            device: ([127, 0, 0, 1], device_port).into(),
            panel: ([127, 0, 0, 1], panel_port).into(),
        }
    }

    /// Sends `body` for `dev-ejemplo-1`; it must be accepted.
    fn send(&self, body: &str) {
        let (status, reply) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            &format!("/telemetry/{DEV_1}"),
            &[(HEADER, FP_A), ("content-type", "application/json")],
            body,
        );
        assert_eq!(
            status,
            "HTTP/1.1 200 OK",
            "the batch must be accepted: {}",
            String::from_utf8_lossy(&reply)
        );
    }

    fn send_sample(&self, sample: Value) {
        self.send(&samples_only(&[sample]));
    }

    fn browser(&self) -> Browser {
        Browser::launch_frozen(self.panel.port(), now_ms())
    }
}

/// Opens the map of `device` and waits for the status to load.
fn open(browser: &mut Browser, device: &str) -> StatusView {
    browser.open(&format!("/map/{device}"));
    browser.wait_status_loaded()
}

/// The status block of a fresh page after the samples were sent.
fn shown_after(samples: &[Value]) -> StatusView {
    let panel = Panel::new();
    for sample in samples {
        panel.send_sample(sample.clone());
    }
    let mut browser = panel.browser();
    open(&mut browser, DEV_1)
}

/// How many times «Rastreo» is visible on the page.
fn rastreo_count(view: &StatusView) -> usize {
    view.page_text.matches("Rastreo").count()
}

/// TC-260
#[test]
fn tc_260_a_still_device_shows_stopped_since_the_local_time() {
    let view = shown_after(&[st("sample-0001", 1700000000000, still_since(SINCE_1005))]);

    let shown = (
        view.text.contains("12 %") && view.text.contains("Datos móviles"),
        view.tracking.as_str(),
        rastreo_count(&view),
    );

    assert_eq!(shown, (true, "Rastreo: parado desde 10:05", 1), "{view:#?}");
}

/// TC-261
#[test]
fn tc_261_the_stop_time_is_padded_and_follows_summer_time() {
    let lines: Vec<String> = [SINCE_0930, SINCE_0007, SINCE_SUMMER]
        .into_iter()
        .map(|since| shown_after(&[st("sample-0001", 1700000000000, still_since(since))]).tracking)
        .collect();

    assert_eq!(
        lines,
        [
            "Rastreo: parado desde 09:30",
            "Rastreo: parado desde 00:07",
            "Rastreo: parado desde 10:05",
        ]
    );
}

/// TC-262
#[test]
fn tc_262_each_state_shows_its_line() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    let mut lines = Vec::new();

    for (n, tracking) in [
        json!({"state": "moving"}),
        json!({"state": "reduced"}),
        json!({"state": "no_permission"}),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("sample-000{}", n + 1);
        panel.send_sample(st(&id, 1700000000000 + 60_000 * n as i64, tracking));
        lines.push(open(&mut browser, DEV_1).tracking);
    }

    assert_eq!(lines, [L_MOV, L_RED, L_NOP]);
}

/// TC-263
#[test]
fn tc_263_a_latest_sample_without_tracking_shows_no_tracking_line() {
    let view = shown_after(&[
        st("sample-0001", 1700000000000, json!({"state": "reduced"})),
        s("sample-0002", 1700000060000),
    ]);

    let shown = (
        view.is("ok") && view.text.contains("12 %") && view.text.contains("Datos móviles"),
        view.shown("last-seen"),
        rastreo_count(&view),
    );

    assert_eq!(shown, (true, true, 0), "{view:#?}");
}

/// TC-264
#[test]
fn tc_264_only_a_fix_shows_no_tracking_line() {
    let panel = Panel::new();
    panel.send(&fixes_only(&[fix_at("fix-0001", 1700000000000)]));
    let mut browser = panel.browser();

    let view = open(&mut browser, DEV_1);

    assert_eq!(
        (view.message.as_str(), rastreo_count(&view)),
        ("No hay datos de batería ni de red.", 0),
        "{view:#?}"
    );
}

/// TC-264
#[test]
fn tc_264_a_device_that_never_reported_shows_no_tracking_line() {
    let panel = Panel::new();
    let mut browser = panel.browser();

    let view = open(&mut browser, DEV_2);

    assert_eq!(
        (view.message.as_str(), rastreo_count(&view)),
        ("El device no ha reportado nunca.", 0),
        "{view:#?}"
    );
}

/// TC-264
#[test]
fn tc_264_a_loading_status_shows_no_tracking_line() {
    let panel = Panel::new();
    panel.send_sample(st("sample-0001", 1700000000000, json!({"state": "moving"})));
    let mut browser = panel.browser();
    browser.route("/status/", Rule::Hold);

    browser.open(&format!("/map/{DEV_1}"));
    browser.wait_held(1);
    let view = browser.wait_status_for("a state", browser::PAGE_DEADLINE, |view| {
        view.state.is_some()
    });

    assert_eq!(
        (view.message.as_str(), rastreo_count(&view)),
        ("Cargando estado…", 0),
        "{view:#?}"
    );
}

/// TC-264
#[test]
fn tc_264_a_failed_status_shows_no_tracking_line() {
    let panel = Panel::new();
    panel.send_sample(st("sample-0001", 1700000000000, json!({"state": "moving"})));
    let mut browser = panel.browser();
    browser.route("/status/", Rule::Status(503));

    let view = open(&mut browser, DEV_1);

    assert_eq!(
        (view.message.as_str(), rastreo_count(&view)),
        ("No se ha podido cargar el estado.", 0),
        "{view:#?}"
    );
}

/// The page loaded showing `L_MOV`, then the day changed and a newer
/// `reduced` sample arrived without a reload.
fn tc_265_after_day_change() -> (Panel, Browser, StatusView) {
    let panel = Panel::new();
    panel.send_sample(st("sample-0001", 1700000000000, json!({"state": "moving"})));
    let mut browser = panel.browser();
    let opened = open(&mut browser, DEV_1);
    assert_eq!(opened.tracking, L_MOV, "{opened:#?}");

    browser.click("prev");
    browser.wait_loaded();
    panel.send_sample(st(
        "sample-0002",
        1700000060000,
        json!({"state": "reduced"}),
    ));
    browser.pump(std::time::Duration::from_secs(2));
    let view = browser.status_view().expect("the page is loaded");
    (panel, browser, view)
}

/// TC-265
#[test]
fn tc_265_the_line_does_not_refresh_by_itself() {
    let (_panel, browser, view) = tc_265_after_day_change();

    let seen = (
        view.tracking.as_str(),
        browser.requests_to(&format!("/status/{DEV_1}")),
    );

    assert_eq!(seen, (L_MOV, 1), "{view:#?}");
}

/// TC-265
#[test]
fn tc_265_a_reload_shows_the_newer_state() {
    let (_panel, mut browser, _) = tc_265_after_day_change();

    browser.reload();
    let view = browser.wait_status_for("the reduced line", browser::PAGE_DEADLINE, |view| {
        view.tracking == L_RED
    });

    assert_eq!(view.tracking, L_RED);
}

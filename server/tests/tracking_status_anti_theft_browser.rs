//! The anti-theft tracking in the map page, in a real browser (#238, part of
//! #146): the «Rastreo: antirrobo» line and the high-frequency fixes at one
//! place. The server is the real binary on loopback ports; telemetry reaches
//! it only through `POST /telemetry/{device}` on the device listener.
//! TC-021, TC-022.
//!
//! The status block loads once per page (FR-TRKSTATUS-009, TC-265), so the
//! newer state of TC-021 is read after a reload.

mod browser;
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use browser::{Browser, NOW_MS, PAGE_DEADLINE, StatusView, View};
use common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV: &str = "dev-ejemplo-1";

const L_ANTI_THEFT: &str = "Rastreo: antirrobo";
const L_MOV: &str = "Rastreo: en movimiento";

/// 2026-11-18 08:00:00 Europe/Madrid, today for `NOW_MS`.
const AT_0800: i64 = 1_794_985_200_000;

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
        cli.enrol(DEV, NAME, FP_A);
        let server = cli.start_server();
        assert!(server.start_line.is_some(), "the server starts");
        Self {
            _dir: dir,
            _server: server,
            device: ([127, 0, 0, 1], device_port).into(),
            panel: ([127, 0, 0, 1], panel_port).into(),
        }
    }

    /// Sends `body` as the device; it must be accepted.
    fn send(&self, body: &str) {
        let (status, reply) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            &format!("/telemetry/{DEV}"),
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
}

fn tracked(id: &str, ts: i64, state: &str) -> Value {
    json!({
        "id": id, "ts": ts,
        "battery": {"level": 80, "charging": false},
        "network": {"type": "wifi", "signal": -60},
        "tracking": {"state": state},
    })
}

/// A fix at the one place of these cases.
fn here(id: &str, ts: i64) -> Value {
    json!({"id": id, "lat": 10.0, "lon": 20.0, "acc": 5.0, "ts": ts, "prov": "gps"})
}

fn open_status(browser: &mut Browser) -> StatusView {
    browser.open(&format!("/map/{DEV}"));
    browser.wait_status_loaded()
}

/// TC-021
#[test]
fn tc_021_an_anti_theft_sample_shows_the_antirrobo_line() {
    let panel = Panel::new();
    panel.send(&samples_only(&[tracked("sm-1", AT_0800, "anti_theft")]));
    let mut browser = Browser::launch_frozen(panel.panel.port(), NOW_MS);

    let view = open_status(&mut browser);

    assert_eq!(
        (
            view.tracking.as_str(),
            view.page_text.matches("Rastreo").count()
        ),
        (L_ANTI_THEFT, 1),
        "{view:#?}"
    );
}

/// TC-021
#[test]
fn tc_021_a_later_moving_sample_replaces_the_antirrobo_line() {
    let panel = Panel::new();
    panel.send(&samples_only(&[tracked("sm-1", AT_0800, "anti_theft")]));
    let mut browser = Browser::launch_frozen(panel.panel.port(), NOW_MS);
    let first = open_status(&mut browser);
    assert_eq!(first.tracking, L_ANTI_THEFT, "{first:#?}");

    panel.send(&samples_only(&[tracked(
        "sm-2",
        AT_0800 + 60_000,
        "moving",
    )]));
    browser.reload();
    let view = browser.wait_status_for("the moving line", PAGE_DEADLINE, |view| {
        view.tracking == L_MOV
    });

    assert_eq!(
        (
            view.tracking.as_str(),
            view.page_text.contains(L_ANTI_THEFT)
        ),
        (L_MOV, false)
    );
}

/// TC-021
#[test]
fn tc_021_a_later_sample_without_tracking_shows_no_line() {
    let panel = Panel::new();
    panel.send(&samples_only(&[
        tracked("sm-1", AT_0800, "anti_theft"),
        json!({
            "id": "sm-2", "ts": AT_0800 + 60_000,
            "battery": {"level": 79, "charging": false},
            "network": {"type": "wifi", "signal": -60},
        }),
    ]));
    let mut browser = Browser::launch_frozen(panel.panel.port(), NOW_MS);

    let view = open_status(&mut browser);

    assert_eq!(view.page_text.matches("Rastreo").count(), 0, "{view:#?}");
}

fn line_lengths(view: &View) -> Vec<usize> {
    view.lines.iter().map(Vec::len).collect()
}

/// The server with four fixes at one place, 30 s apart, and the map of
/// today open with the manual clock.
fn four_at_one_place() -> (Panel, Browser, View) {
    let panel = Panel::new();
    let fixes: Vec<Value> = (0..4)
        .map(|n| here(&format!("fx-hf-{n}"), AT_0800 + 30_000 * n))
        .collect();
    panel.send(&fixes_only(&fixes));
    let mut browser = Browser::launch_manual(panel.panel.port(), NOW_MS);
    browser.open(&format!("/map/{DEV}"));
    let view = browser.wait_loaded();
    browser.quiet();
    (panel, browser, view)
}

/// TC-022
#[test]
fn tc_022_four_fixes_at_one_place_are_four_points_of_the_trace() {
    let (_panel, _browser, view) = four_at_one_place();

    assert_eq!(line_lengths(&view), vec![4], "{view:#?}");
}

/// TC-022
#[test]
fn tc_022_a_new_fix_at_the_same_place_appears_after_the_periodic_poll() {
    let (panel, mut browser, _) = four_at_one_place();

    panel.send(&fixes_only(&[here("fx-hf-4", AT_0800 + 120_000)]));
    browser.advance(Duration::from_secs(30));
    let view = browser.wait_until("five points in the trace", |view| {
        line_lengths(view) == vec![5]
    });

    assert_eq!(line_lengths(&view), vec![5]);
}

//! The block «Información del device» of the anti-theft mode page in a real
//! browser (#263, server part of #204): visibility of «Pedir información»,
//! the request state, the last information, safe text, the button's
//! request and errors, the 10 s refresh and the whole flow with a simulated
//! device. TC-054..TC-061, TC-065.
//!
//! The server runs in process on loopback ports with a manual clock and
//! serves the page. Except in the flow, the reads of the page (`GET
//! /anti-theft/{device}`, `…/alert-numbers`, `…/alerts`, `…/device-info`) are
//! faked by the browser with fixed answers. The browser uses the manual
//! clock and visibility of `browser/mod.rs` at 2026-11-18 10:30 Madrid
//! (09:30 UTC).
//!
//! The page elements the tests read and use: `#device-info` (the block),
//! `#device-info-request` («Pedir información»), and `#activate`, `#renew`,
//! `#deactivate`, `#state` of the existing page.

mod browser;
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use atalaya_server::retention::Clock;
use browser::{Browser, NOW_MS, PAGE_DEADLINE, Rule};
use common::{Cli, FP_A, HEADER, NAME, RunningServer, exchange_over_tcp_blocking};
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV: &str = "dev-test";
const PAGE: &str = "/anti-theft-mode/dev-test";
const STATE_PATH: &str = "/anti-theft/dev-test";
const NUMBERS_PATH: &str = "/anti-theft/dev-test/alert-numbers";
const ALERTS_PATH: &str = "/anti-theft/dev-test/alerts";
const INFO_PATH: &str = "/anti-theft/dev-test/device-info";
const ASK_PATH: &str = "/anti-theft/dev-test/device-info/request";

/// 2026-11-18 10:30 Madrid, 09:30 UTC: the page's "now".
const PAGE_NOW: i64 = NOW_MS - 5_400_000;
/// 2026-11-18 09:28:35 UTC: the reception of the example reply.
const RECEIVED: i64 = PAGE_NOW - 85_000;
/// One minute in ms.
const MIN: i64 = 60_000;

const NO_ALERTS: &str = r#"{"activation_id":null,"events":[]}"#;
const NO_NUMBERS: &str = r#"{"numbers":[]}"#;

// ---------------------------------------------------------------------------
// The server and the fake answers
// ---------------------------------------------------------------------------

struct Lab {
    _rt: tokio::runtime::Runtime,
    _dir: TempDir,
    _server: RunningServer,
    panel: SocketAddr,
    device: SocketAddr,
}

impl Lab {
    /// `dev-test` enrolled with `FP_A`.
    fn new() -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("atalaya.db");
        Cli::database(&path).enrol(DEV, NAME, FP_A);
        let (server, _) = rt.block_on(RunningServer::start_with(
            &path,
            &[],
            Clock::manual(PAGE_NOW),
        ));
        Self {
            panel: server.panel,
            device: server.device,
            _rt: rt,
            _dir: dir,
            _server: server,
        }
    }

    fn browser(&self) -> Browser {
        Browser::launch_manual(self.panel.port(), PAGE_NOW)
    }

    /// The current request id the panel shows.
    fn current_request(&self) -> i64 {
        let (_, body) = exchange_over_tcp_blocking(self.panel, "GET", INFO_PATH, &[], "");
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        body["request"]["id"].as_i64().unwrap_or_default()
    }

    /// The simulated device replies to the current request with `body`
    /// (without its `request_id`); the status line.
    fn device_replies(&self, mut body: Value) -> String {
        body["request_id"] = json!(self.current_request());
        let (status, _) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            "/device-info/dev-test/replies",
            &[(HEADER, FP_A), ("content-type", "application/json")],
            &body.to_string(),
        );
        status
    }
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// The panel's `GET /anti-theft/{device}` with an activation vigente until
/// `ends_at`, or with none.
fn state_body(ends_at: Option<i64>) -> &'static str {
    let body = match ends_at {
        Some(ends_at) => json!({ "activation": activation(ends_at) }),
        None => json!({ "activation": null }),
    };
    leak(body.to_string())
}

fn activation(ends_at: i64) -> Value {
    json!({
        "id": 7, "started_at": ends_at - 3_600_000, "ends_at": ends_at,
        "ended_at": null, "end_reason": null,
        "events": [{ "type": "ACTIVATED", "by": "panel", "at": ends_at - 3_600_000 }],
    })
}

/// A request literal in `status`.
fn request(status: &str) -> Value {
    let ended_at = if status == "pending" {
        Value::Null
    } else {
        json!(RECEIVED)
    };
    json!({
        "id": 9, "status": status, "requested_by": "server",
        "requested_at": RECEIVED - MIN, "ended_at": ended_at,
    })
}

/// The full example reply.
fn full_reply() -> Value {
    json!({
        "id": 4, "request_id": 9, "activation_id": 7, "received_at": RECEIVED,
        "battery": {"level": 57, "charging": true},
        "network": {"type": "mobile", "generation": "4G"},
        "operator": "Operador de ejemplo",
        "sim": {"inserted": true, "iccid": "8900000000000000000", "number": "+15555550101"},
        "imei": "000000000000000",
    })
}

/// A reply that gave nothing.
fn null_reply() -> Value {
    json!({
        "id": 4, "request_id": 9, "activation_id": null, "received_at": RECEIVED,
        "battery": {"level": null, "charging": null},
        "network": {"type": null, "generation": null},
        "operator": null,
        "sim": {"inserted": null, "iccid": null, "number": null},
        "imei": null,
    })
}

/// `{"request": …, "reply": …}`.
fn info_body(request: Value, reply: Value) -> &'static str {
    leak(json!({ "request": request, "reply": reply }).to_string())
}

/// Answers the four reads of the page with fixed bodies.
fn fake(browser: &mut Browser, state: &'static str, info: &'static str) {
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, state));
    browser.route_method_exact("GET", NUMBERS_PATH, Rule::Json(200, NO_NUMBERS));
    browser.route_method_exact("GET", ALERTS_PATH, Rule::Json(200, NO_ALERTS));
    browser.route_method_exact("GET", INFO_PATH, Rule::Json(200, info));
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

const SNAPSHOT: &str = r#"(() => {
  const shown = el => {
    if (!el) return false;
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return !el.closest('[hidden]') && style.display !== 'none' &&
      style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
  };
  const text = root => {
    if (!shown(root)) return '';
    const parts = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      const t = node.textContent.trim();
      if (t && shown(node.parentElement)) parts.push(t);
    }
    return parts.join(' ');
  };
  const block = document.getElementById('device-info');
  const button = document.getElementById('device-info-request');
  const state = document.getElementById('state');
  const loading = document.getElementById('loading');
  const root = document.documentElement;
  return {
    page: text(document.body),
    block_shown: shown(block),
    block: text(block),
    button_shown: shown(button),
    button_disabled: !!(button && button.disabled),
    bold: block ? block.querySelectorAll('b').length : 0,
    injected: typeof window.__x !== 'undefined',
    overflow: root.scrollWidth > root.clientWidth,
    state: text(state),
    loaded: !shown(loading) && text(state) !== '',
    focus: document.activeElement ? document.activeElement.id || '' : '',
  };
})()"#;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Snap {
    page: String,
    block_shown: bool,
    block: String,
    button_shown: bool,
    button_disabled: bool,
    bold: u32,
    injected: bool,
    overflow: bool,
    state: String,
    loaded: bool,
    focus: String,
}

fn norm(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Snap {
    fn block(&self) -> String {
        norm(&self.block)
    }

    fn page(&self) -> String {
        norm(&self.page)
    }

    fn button_usable(&self) -> bool {
        self.button_shown && !self.button_disabled
    }
}

fn snap(browser: &mut Browser) -> Option<Snap> {
    let value = browser.eval(SNAPSHOT)?;
    serde_json::from_value(value).ok()
}

fn wait(browser: &mut Browser, what: &str, done: impl Fn(&Snap) -> bool) -> Snap {
    let deadline = std::time::Instant::now() + PAGE_DEADLINE;
    let mut last = None;
    loop {
        if let Some(view) = snap(browser) {
            if done(&view) {
                return view;
            }
            last = Some(view);
        }
        if std::time::Instant::now() >= deadline {
            panic!("the page never showed {what}; last view: {last:#?}");
        }
        browser.pump(Duration::from_millis(50));
    }
}

fn now(browser: &mut Browser) -> Snap {
    browser.quiet();
    wait(browser, "a view", |_| true)
}

/// A browser on the page with the fixed answers, loaded.
fn open_with(lab: &Lab, state: &'static str, info: &'static str) -> Browser {
    let mut browser = lab.browser();
    fake(&mut browser, state, info);
    browser.open(PAGE);
    wait(&mut browser, "the loaded page", |s| s.loaded);
    browser.quiet();
    browser
}

/// The same, in the UTC zone.
fn open_utc(lab: &Lab, state: &'static str, info: &'static str) -> Browser {
    let mut browser = lab.browser();
    browser.set_timezone("UTC");
    fake(&mut browser, state, info);
    browser.open(PAGE);
    wait(&mut browser, "the loaded page", |s| s.loaded);
    browser.quiet();
    browser
}

fn click(browser: &mut Browser, id: &str) {
    browser.click(id);
    browser.settle();
}

fn count(browser: &Browser, method: &str, path: &str) -> usize {
    browser.requests(method, path).len()
}

/// The positions of `words` in `text` are increasing.
fn in_order(text: &str, words: &[&str]) -> bool {
    let mut from = 0;
    for word in words {
        match text[from..].find(word) {
            Some(at) => from += at + word.len(),
            None => return false,
        }
    }
    true
}

fn active() -> &'static str {
    state_body(Some(PAGE_NOW + 50 * MIN))
}

// ---------------------------------------------------------------------------
// TC-054: the block and its button
// ---------------------------------------------------------------------------

/// TC-054
#[test]
fn tc_054_with_the_mode_active_the_block_has_pedir_informacion() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, active(), info_body(request("answered"), full_reply()));

    let view = now(&mut browser);

    assert_eq!(
        (
            view.block_shown,
            view.block().contains("Información del device"),
            view.button_usable(),
            view.block().contains("Pedir información")
        ),
        (true, true, true, true)
    );
}

/// TC-054
#[test]
fn tc_054_with_the_mode_inactive_the_block_is_shown_without_the_button() {
    let lab = Lab::new();
    let mut browser = open_with(
        &lab,
        state_body(None),
        info_body(request("answered"), full_reply()),
    );

    let view = now(&mut browser);

    assert_eq!(
        (
            view.block_shown,
            view.block().contains("Información del device"),
            view.button_shown
        ),
        (true, true, false)
    );
}

/// TC-054
#[test]
fn tc_054_after_deactivating_from_the_page_the_button_disappears() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, active(), info_body(request("answered"), full_reply()));
    let mut closed = activation(PAGE_NOW + 50 * MIN);
    closed["ended_at"] = json!(PAGE_NOW);
    closed["end_reason"] = json!("DEACTIVATED");
    browser.route_method_exact(
        "POST",
        "/anti-theft/dev-test/deactivate",
        Rule::Json(200, leak(closed.to_string())),
    );
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, state_body(None)));

    click(&mut browser, "deactivate");
    let view = wait(&mut browser, "the inactive state", |s| {
        s.state == "Inactivo"
    });
    let view = if view.button_shown {
        now(&mut browser)
    } else {
        view
    };

    assert_eq!((view.block_shown, view.button_shown), (true, false));
}

// ---------------------------------------------------------------------------
// TC-055: the request state
// ---------------------------------------------------------------------------

fn request_text(state: &'static str, request: Value, reply: Value) -> String {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state, info_body(request, reply));
    now(&mut browser).block()
}

/// TC-055
#[test]
fn tc_055_no_request_shows_sin_pedir() {
    let text = request_text(active(), Value::Null, Value::Null);

    assert!(text.contains("Información: sin pedir"), "{text}");
}

/// TC-055
#[test]
fn tc_055_a_pending_request_shows_pendiente() {
    let text = request_text(active(), request("pending"), Value::Null);

    assert!(text.contains("Información: pendiente"), "{text}");
}

/// TC-055
#[test]
fn tc_055_an_answered_request_shows_recibida() {
    let text = request_text(active(), request("answered"), full_reply());

    assert!(text.contains("Información: recibida"), "{text}");
}

/// TC-055
#[test]
fn tc_055_a_request_in_error_shows_that_the_device_could_not_give_it() {
    let text = request_text(active(), request("error"), Value::Null);

    assert!(
        text.contains("Información: el device no pudo darla"),
        "{text}"
    );
}

/// TC-055
#[test]
fn tc_055_the_state_is_shown_with_the_mode_inactive_too() {
    let text = request_text(state_body(None), request("pending"), Value::Null);

    assert!(text.contains("Información: pendiente"), "{text}");
}

// ---------------------------------------------------------------------------
// TC-056 to TC-058: the last information
// ---------------------------------------------------------------------------

/// TC-056
#[test]
fn tc_056_no_reply_shows_sin_informacion_recibida() {
    let text = request_text(active(), request("pending"), Value::Null);

    assert!(text.contains("Sin información recibida"), "{text}");
}

/// TC-056
#[test]
fn tc_056_a_full_reply_shows_its_date_and_every_datum_complete() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), full_reply()));

    let text = now(&mut browser).block();

    assert!(
        in_order(
            &text,
            &[
                "Recibida el 18/11/2026 a las 09:28:35",
                "Batería: 57 %",
                "Cargando: sí",
                "Red: datos móviles",
                "Tipo de red: 4G",
                "Operador: Operador de ejemplo",
                "SIM: insertada",
                "ICCID: 8900000000000000000",
                "Número: +15555550101",
                "IMEI: 000000000000000",
            ]
        ),
        "{text}"
    );
}

/// TC-056
#[test]
fn tc_056_wifi_not_charging_and_no_sim_have_their_texts() {
    let lab = Lab::new();
    let mut reply = full_reply();
    reply["battery"]["charging"] = json!(false);
    reply["network"] = json!({"type": "wifi", "generation": null});
    reply["sim"] = json!({"inserted": false, "iccid": null, "number": null});
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), reply));

    let text = now(&mut browser).block();

    assert!(
        in_order(&text, &["Cargando: no", "Red: wifi", "SIM: no insertada"]),
        "{text}"
    );
}

/// TC-056
#[test]
fn tc_056_the_last_information_is_shown_while_a_new_request_is_pending_or_failed() {
    let mut seen = Vec::new();
    for status in ["pending", "error"] {
        let lab = Lab::new();
        let mut browser = open_utc(&lab, active(), info_body(request(status), full_reply()));
        let text = now(&mut browser).block();
        seen.push(text.contains("Batería: 57 %") && text.contains("Recibida el 18/11/2026"));
    }

    assert_eq!(seen, vec![true, true]);
}

/// TC-057
#[test]
fn tc_057_every_null_datum_shows_no_disponible() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), null_reply()));

    let text = now(&mut browser).block();

    assert!(
        in_order(
            &text,
            &[
                "Batería: no disponible",
                "Cargando: no disponible",
                "Red: no disponible",
                "Tipo de red: no disponible",
                "Operador: no disponible",
                "SIM: no disponible",
                "ICCID: no disponible",
                "Número: no disponible",
                "IMEI: no disponible",
            ]
        ),
        "{text}"
    );
}

/// TC-057
#[test]
fn tc_057_a_reply_without_iccid_shows_only_it_as_no_disponible() {
    let lab = Lab::new();
    let mut reply = full_reply();
    reply["sim"]["iccid"] = Value::Null;
    reply["battery"]["level"] = json!(0);
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), reply));

    let text = now(&mut browser).block();

    assert!(
        in_order(
            &text,
            &[
                "Batería: 0 %",
                "SIM: insertada",
                "ICCID: no disponible",
                "Número: +15555550101",
                "IMEI: 000000000000000",
            ]
        ),
        "{text}"
    );
}

/// TC-058
#[test]
fn tc_058_an_operator_with_markup_is_shown_as_text() {
    let lab = Lab::new();
    let mut reply = full_reply();
    reply["operator"] = json!("<b>x</b><script>window.__x=1</script>");
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), reply));

    let view = now(&mut browser);

    assert_eq!(
        (
            view.block()
                .contains("Operador: <b>x</b><script>window.__x=1</script>"),
            view.bold,
            view.injected
        ),
        (true, 0, false)
    );
}

// ---------------------------------------------------------------------------
// TC-059: the button
// ---------------------------------------------------------------------------

/// TC-059
#[test]
fn tc_059_the_button_is_disabled_while_its_request_is_on_the_way_and_sends_one() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), full_reply()));
    browser.route_method_exact("POST", ASK_PATH, Rule::Hold);

    click(&mut browser, "device-info-request");
    browser.wait_held(1);
    let held = now(&mut browser);
    browser.click("device-info-request");
    browser.settle();
    let posts = count(&browser, "POST", ASK_PATH);

    assert_eq!((held.button_disabled, posts), (true, 1));
}

/// TC-059
#[test]
fn tc_059_a_created_request_shows_pendiente_with_the_previous_information() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), full_reply()));
    let mut created = request("pending");
    created["id"] = json!(10);
    created["requested_by"] = json!("panel");
    browser.route_method_exact("POST", ASK_PATH, Rule::Json(201, leak(created.to_string())));

    click(&mut browser, "device-info-request");
    let view = wait(&mut browser, "the pending request", |s| {
        s.block().contains("Información: pendiente")
    });

    assert_eq!(
        (
            view.block().contains("Batería: 57 %"),
            view.block()
                .contains("Recibida el 18/11/2026 a las 09:28:35"),
            view.button_usable()
        ),
        (true, true, true)
    );
}

/// TC-059
#[test]
fn tc_059_a_second_click_answered_200_keeps_the_same_state() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("pending"), full_reply()));
    browser.route_method_exact(
        "POST",
        ASK_PATH,
        Rule::Json(200, leak(request("pending").to_string())),
    );
    let before = now(&mut browser).block();

    click(&mut browser, "device-info-request");
    let view = now(&mut browser);

    assert_eq!(
        (count(&browser, "POST", ASK_PATH), view.block()),
        (1, before)
    );
}

/// TC-059
#[test]
fn tc_059_a_409_shows_its_text_and_keeps_the_state() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), full_reply()));
    browser.route_method_exact(
        "POST",
        ASK_PATH,
        Rule::Json(409, "el modo antirrobo no está activo\n"),
    );

    click(&mut browser, "device-info-request");
    let view = wait(&mut browser, "the 409 text", |s| {
        s.page().contains("el modo antirrobo no está activo")
    });

    assert!(
        view.block().contains("Información: recibida") && view.block().contains("Batería: 57 %"),
        "{}",
        view.block()
    );
}

/// TC-059
#[test]
fn tc_059_a_503_says_it_could_not_ask_and_keeps_the_state() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), full_reply()));
    browser.route_method_exact("POST", ASK_PATH, Rule::Status(503));

    click(&mut browser, "device-info-request");
    let view = wait(&mut browser, "the failure text", |s| {
        s.page().contains("No se pudo pedir la información")
    });

    assert!(
        view.block().contains("Información: recibida") && view.button_usable(),
        "{}",
        view.block()
    );
}

/// TC-059
#[test]
fn tc_059_the_button_works_with_the_keyboard() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), full_reply()));
    browser.route_method_exact(
        "POST",
        ASK_PATH,
        Rule::Json(201, leak(request("pending").to_string())),
    );

    browser.tab_to("device-info-request");
    browser.press_enter();
    browser.settle();
    let view = wait(&mut browser, "the pending request", |s| {
        s.block().contains("Información: pendiente")
    });

    assert_eq!(
        (count(&browser, "POST", ASK_PATH), view.focus),
        (1, "device-info-request".to_string())
    );
}

/// TC-059
#[test]
fn tc_059_the_block_fits_360_px_without_horizontal_scroll() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.viewport(360, 800);
    fake(
        &mut browser,
        active(),
        info_body(request("answered"), full_reply()),
    );
    browser.open(PAGE);
    wait(&mut browser, "the loaded page", |s| s.loaded);

    let view = now(&mut browser);

    assert_eq!((view.block_shown, view.overflow), (true, false));
}

// ---------------------------------------------------------------------------
// TC-060, TC-061: refresh and load errors
// ---------------------------------------------------------------------------

/// TC-060
#[test]
fn tc_060_a_new_reply_appears_after_10_s_without_reloading() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("pending"), Value::Null));
    browser.route_method_exact(
        "GET",
        INFO_PATH,
        Rule::Json(200, info_body(request("answered"), full_reply())),
    );

    browser.advance(Duration::from_secs(10));
    let view = now(&mut browser);

    assert!(
        view.block().contains("Información: recibida") && view.block().contains("Batería: 57 %"),
        "{}",
        view.block()
    );
}

/// TC-060
#[test]
fn tc_060_a_hidden_tab_does_not_read_the_information() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("pending"), Value::Null));
    browser.set_visible(false);
    let hidden = count(&browser, "GET", INFO_PATH);

    browser.advance(Duration::from_secs(30));

    assert_eq!(count(&browser, "GET", INFO_PATH), hidden);
}

/// TC-060
#[test]
fn tc_060_activating_from_the_page_shows_pendiente() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, state_body(None), info_body(Value::Null, Value::Null));
    browser.route_method_exact(
        "POST",
        "/anti-theft/dev-test/activate",
        Rule::Json(201, leak(activation(PAGE_NOW + 60 * MIN).to_string())),
    );
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, active()));
    browser.route_method_exact(
        "GET",
        INFO_PATH,
        Rule::Json(200, info_body(request("pending"), Value::Null)),
    );

    click(&mut browser, "activate");
    let view = wait(&mut browser, "the pending request", |s| {
        s.block().contains("Información: pendiente")
    });

    assert!(view.button_usable(), "{view:#?}");
}

/// TC-060
#[test]
fn tc_060_renewing_leaves_the_block_as_before() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, active(), info_body(request("answered"), full_reply()));
    let before = now(&mut browser).block();
    browser.route_method_exact(
        "POST",
        "/anti-theft/dev-test/renew",
        Rule::Json(200, leak(activation(PAGE_NOW + 60 * MIN).to_string())),
    );
    browser.route_method_exact(
        "GET",
        STATE_PATH,
        Rule::Json(200, state_body(Some(PAGE_NOW + 60 * MIN))),
    );

    click(&mut browser, "renew");
    wait(&mut browser, "the renewed state", |s| {
        s.state.contains("11:30")
    });
    let after = now(&mut browser).block();

    assert_eq!(after, before);
}

/// TC-060
#[test]
fn tc_060_deactivating_keeps_the_last_information() {
    let lab = Lab::new();
    let mut browser = open_utc(&lab, active(), info_body(request("answered"), full_reply()));
    let mut closed = activation(PAGE_NOW + 50 * MIN);
    closed["ended_at"] = json!(PAGE_NOW);
    closed["end_reason"] = json!("DEACTIVATED");
    browser.route_method_exact(
        "POST",
        "/anti-theft/dev-test/deactivate",
        Rule::Json(200, leak(closed.to_string())),
    );
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, state_body(None)));

    click(&mut browser, "deactivate");
    wait(&mut browser, "the inactive state", |s| {
        s.state == "Inactivo"
    });
    let view = now(&mut browser);

    assert_eq!(
        (view.button_shown, view.block().contains("Batería: 57 %")),
        (false, true)
    );
}

/// TC-061
#[test]
fn tc_061_a_failing_information_load_says_so_and_the_rest_works() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    fake(&mut browser, active(), info_body(Value::Null, Value::Null));
    browser.route_method_exact("GET", INFO_PATH, Rule::Status(503));
    browser.open(PAGE);
    let view = wait(&mut browser, "the load error", |s| {
        s.page()
            .contains("No se pudo cargar la información del device")
    });

    assert_eq!(view.state, "Activo hasta 11:20");
}

/// TC-061
#[test]
fn tc_061_the_next_successful_load_clears_the_error() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    fake(&mut browser, active(), info_body(Value::Null, Value::Null));
    browser.route_method_exact("GET", INFO_PATH, Rule::Status(503));
    browser.open(PAGE);
    wait(&mut browser, "the load error", |s| {
        s.page()
            .contains("No se pudo cargar la información del device")
    });
    browser.route_method_exact(
        "GET",
        INFO_PATH,
        Rule::Json(200, info_body(request("pending"), Value::Null)),
    );

    browser.advance(Duration::from_secs(10));
    let view = now(&mut browser);

    assert_eq!(
        (
            view.page()
                .contains("No se pudo cargar la información del device"),
            view.block().contains("Información: pendiente")
        ),
        (false, true)
    );
}

// ---------------------------------------------------------------------------
// TC-065: the whole flow
// ---------------------------------------------------------------------------

/// TC-065
#[test]
fn tc_065_activate_reply_ask_reply_again_and_deactivate() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.set_timezone("UTC");
    browser.open(PAGE);
    wait(&mut browser, "the loaded page", |s| s.loaded);

    click(&mut browser, "activate");
    let activated = wait(&mut browser, "the pending request", |s| {
        s.block().contains("Información: pendiente")
    });
    let first = lab.device_replies(json!({"battery": {"level": 57, "charging": true}}));
    browser.advance(Duration::from_secs(10));
    let received = wait(&mut browser, "the first information", |s| {
        s.block().contains("Batería: 57 %")
    });
    click(&mut browser, "device-info-request");
    let asked = wait(&mut browser, "the new pending request", |s| {
        s.block().contains("Información: pendiente")
    });
    let second = lab.device_replies(json!({"battery": {"level": 30, "charging": false}}));
    browser.advance(Duration::from_secs(10));
    let renewed = wait(&mut browser, "the second information", |s| {
        s.block().contains("Batería: 30 %")
    });
    click(&mut browser, "deactivate");
    let off = wait(&mut browser, "the inactive state", |s| {
        s.state == "Inactivo"
    });

    assert_eq!(
        (
            activated.button_usable(),
            first.contains(" 201 "),
            received
                .block()
                .contains("Recibida el 18/11/2026 a las 09:30:00"),
            asked.block().contains("Batería: 57 %"),
            second.contains(" 201 "),
            off.button_shown,
            off.block().contains("Batería: 30 %")
        ),
        (true, true, true, true, true, false, true),
        "{renewed:#?}"
    );
}

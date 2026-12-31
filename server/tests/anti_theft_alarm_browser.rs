//! The «Alarma» block of the anti-theft mode page in a real browser (#259,
//! server part of #199): buttons by mode state, the texts of every alarm
//! state, the in-flight lock, the errors of the actions, the 10 s refresh
//! and its isolation from the rest of the page. TC-047..TC-052.
//!
//! The server runs in process on loopback ports with a manual clock and
//! serves the page; the device is simulated over TCP on the device listener
//! with `fp-a` (`FP_A`). Some cases fake `GET /anti-theft/dev-a/alarm` in
//! the browser to set exactly the alarm the page receives. The browser runs
//! in `Europe/Madrid` with the manual clock of `browser/mod.rs`; `T0`
//! (`1700000000000`) is 23:13 there.
//!
//! The page elements the tests read and use: `#alarm` (the block, its title
//! «Alarma» and its texts), `#alarm-sound` («Hacer sonar»), `#alarm-stop`
//! («Parar»), and the existing `#state`, `#activate`, `#deactivate`.

mod browser;
mod common;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;

use atalaya_server::retention::Clock;
use browser::{Browser, PAGE_DEADLINE, Rule};
use common::{Cli, FP_A, HEADER, NAME, RunningServer, exchange_over_tcp_blocking};
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV: &str = "dev-a";
const PAGE: &str = "/anti-theft-mode/dev-a";
const ALARM_PATH: &str = "/anti-theft/dev-a/alarm";
const SOUND_PATH: &str = "/anti-theft/dev-a/alarm/sound";
const STOP_PATH: &str = "/anti-theft/dev-a/alarm/stop";

/// `T0` of the test cases: 2023-11-14 23:13:20 Europe/Madrid.
const T0: i64 = 1_700_000_000_000;
/// 15 minutes in ms.
const Q: i64 = 900_000;
const MIN: i64 = 60_000;

// ---------------------------------------------------------------------------
// The server and the simulated device
// ---------------------------------------------------------------------------

struct Lab {
    _rt: tokio::runtime::Runtime,
    _dir: TempDir,
    _server: RunningServer,
    clock: Clock,
    panel: SocketAddr,
    device: SocketAddr,
}

fn code_of(status: &str) -> u16 {
    status
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_default()
}

fn as_json(body: &[u8]) -> Value {
    serde_json::from_slice(body)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(body).into_owned()))
}

impl Lab {
    /// `dev-a` enrolled with `FP_A`, the server clock at `T0`.
    fn new() -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("atalaya.db");
        Cli::database(&path).enrol(DEV, NAME, FP_A);
        let clock = Clock::manual(T0);
        let (server, _) = rt.block_on(RunningServer::start_with(&path, &[], clock.clone()));
        Self {
            panel: server.panel,
            device: server.device,
            clock,
            _rt: rt,
            _dir: dir,
            _server: server,
        }
    }

    /// `dev-a` enrolled and activated at `T0`.
    fn active() -> Self {
        let lab = Self::new();
        assert_eq!(lab.post("/anti-theft/dev-a/activate").0, 201, "activated");
        lab
    }

    fn at(&self, now: i64) {
        self.clock.set(now);
    }

    /// A panel `POST` with no body.
    fn post(&self, path: &str) -> (u16, Value) {
        let (status, body) = exchange_over_tcp_blocking(self.panel, "POST", path, &[], "");
        (code_of(&status), as_json(&body))
    }

    /// A panel `GET`.
    fn get(&self, path: &str) -> Value {
        let (_, body) = exchange_over_tcp_blocking(self.panel, "GET", path, &[], "");
        as_json(&body)
    }

    /// The device takes its commands; the id of the one of `kind`.
    fn take(&self, kind: &str) -> i64 {
        let (_, body) = exchange_over_tcp_blocking(
            self.device,
            "GET",
            "/commands/dev-a",
            &[(HEADER, FP_A)],
            "",
        );
        as_json(&body)["commands"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .find(|command| command["type"] == kind)
            .and_then(|command| command["id"].as_i64())
            .unwrap_or_else(|| panic!("a {kind} is delivered"))
    }

    /// The device acks command `id`.
    fn ack(&self, id: i64, status: &str) -> u16 {
        let body = json!({ "id": id, "status": status }).to_string();
        let (status, _) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            "/commands/dev-a/ack",
            &[(HEADER, FP_A), ("content-type", "application/json")],
            &body,
        );
        code_of(&status)
    }

    /// The device sends a report.
    fn report(&self, body: &str) -> u16 {
        let (status, _) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            "/anti-theft-alarm/dev-a/reports",
            &[(HEADER, FP_A), ("content-type", "application/json")],
            body,
        );
        code_of(&status)
    }

    /// Sound at `T0+1000` and the device acks it at `acked`; the alarm id.
    fn ringing(&self, acked: i64) -> i64 {
        self.at(T0 + 1_000);
        let (code, alarm) = self.post(SOUND_PATH);
        assert_eq!(code, 201, "sounded: {alarm}");
        let command = self.take("SOUND_ALARM");
        self.at(acked);
        assert_eq!(self.ack(command, "ok"), 200, "acked");
        alarm["id"].as_i64().unwrap_or_default()
    }

    fn browser(&self, now: i64) -> Browser {
        Browser::launch_manual(self.panel.port(), now)
    }
}

/// A `'static` text for the browser's fixed answers.
fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// An alarm object answer of `GET …/alarm`.
fn alarm_answer(alarm: Value) -> &'static str {
    leak(json!({ "alarm": alarm }).to_string())
}

/// An alarm with the given fields over a pending base.
fn alarm_with(fields: Value) -> Value {
    let mut alarm = json!({
        "id": 3, "activation_id": 7, "status": "pending", "requested_by": "panel",
        "requested_at": T0 - 60_000, "started_at": null, "ends_at": null, "ended_at": null,
        "stop_reason": null, "stop_request": null, "pin_failures": [],
    });
    for (key, value) in fields.as_object().cloned().unwrap_or_default() {
        alarm[key] = value;
    }
    alarm
}

/// A ringing alarm that started at `T0` (ends at `T0+Q`).
fn ringing_alarm() -> Value {
    alarm_with(json!({ "status": "ringing", "started_at": T0, "ends_at": T0 + Q }))
}

/// A stopped alarm ended at `T0` with `reason`.
fn stopped_alarm(reason: &str) -> Value {
    alarm_with(json!({
        "status": "stopped", "started_at": T0 - 30_000, "ends_at": T0 - 30_000 + Q,
        "ended_at": T0, "stop_reason": reason,
    }))
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

const IDS: [&str; 6] = [
    "alarm",
    "alarm-sound",
    "alarm-stop",
    "state",
    "activate",
    "deactivate",
];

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
  const ids = {};
  for (const id of IDS) {
    const el = document.getElementById(id);
    ids[id] = { shown: shown(el), text: text(el), disabled: !!(el && el.disabled) };
  }
  return { ids, path: location.pathname };
})()"#;

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct El {
    shown: bool,
    text: String,
    disabled: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Snap {
    ids: HashMap<String, El>,
    path: String,
}

fn norm(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Snap {
    fn el(&self, id: &str) -> El {
        self.ids.get(id).cloned().unwrap_or_default()
    }

    fn text(&self, id: &str) -> String {
        norm(&self.el(id).text)
    }

    fn shown(&self, id: &str) -> bool {
        self.el(id).shown
    }

    fn usable(&self, id: &str) -> bool {
        let el = self.el(id);
        el.shown && !el.disabled
    }

    /// The alarm block's text contains `part`.
    fn says(&self, part: &str) -> bool {
        self.text("alarm").contains(part)
    }

    /// Both alarm buttons are shown.
    fn buttons(&self) -> bool {
        self.shown("alarm-sound") && self.shown("alarm-stop")
    }

    /// Both alarm buttons are usable.
    fn buttons_usable(&self) -> bool {
        self.usable("alarm-sound") && self.usable("alarm-stop")
    }
}

fn snap(browser: &mut Browser) -> Option<Snap> {
    let ids = serde_json::to_string(&IDS).unwrap();
    let value = browser.eval(&SNAPSHOT.replace("IDS", &ids))?;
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

/// Opens the page and waits until the alarm block has loaded.
fn open(browser: &mut Browser) -> Snap {
    browser.open(PAGE);
    wait(browser, "the page", |s| s.path == PAGE);
    browser.quiet();
    wait(browser, "the alarm block", |s| {
        s.shown("alarm") && !s.text("alarm").is_empty()
    })
}

/// A browser at `now` on the page, with `GET …/alarm` answered `answer`.
fn open_faked(lab: &Lab, now: i64, answer: &'static str) -> (Browser, Snap) {
    let mut browser = lab.browser(now);
    browser.route_method_exact("GET", ALARM_PATH, Rule::Json(200, answer));
    let view = open(&mut browser);
    (browser, view)
}

fn click(browser: &mut Browser, id: &str) {
    browser.click(id);
    browser.settle();
}

// ---------------------------------------------------------------------------
// TC-047
// ---------------------------------------------------------------------------

/// TC-047
#[test]
fn tc_047_an_active_mode_shows_the_block_with_both_buttons_and_sin_alarma() {
    let lab = Lab::active();
    let mut browser = lab.browser(T0);

    let view = open(&mut browser);

    assert_eq!(
        (
            view.says("Alarma"),
            view.says("Sin alarma"),
            view.text("alarm-sound"),
            view.text("alarm-stop")
        ),
        (true, true, "Hacer sonar".to_string(), "Parar".to_string())
    );
}

/// TC-047
#[test]
fn tc_047_an_inactive_mode_shows_the_block_without_buttons() {
    let lab = Lab::new();
    let mut browser = lab.browser(T0);

    let view = open(&mut browser);

    assert_eq!(
        (
            view.says("Alarma"),
            view.shown("alarm-sound"),
            view.shown("alarm-stop")
        ),
        (true, false, false)
    );
}

// ---------------------------------------------------------------------------
// TC-048
// ---------------------------------------------------------------------------

/// TC-048
#[test]
fn tc_048_hacer_sonar_disables_both_buttons_while_in_flight_and_creates_one_alarm() {
    let lab = Lab::active();
    lab.at(T0 + 1_000);
    let mut browser = lab.browser(T0 + 1_000);
    open(&mut browser);
    browser.route_method_exact("POST", SOUND_PATH, Rule::Hold);

    click(&mut browser, "alarm-sound");
    browser.wait_held(1);
    let held = now(&mut browser);
    browser.click("alarm-sound");
    browser.settle();
    browser.route_method_exact("POST", SOUND_PATH, Rule::Continue);
    browser.release(SOUND_PATH);
    let done = wait(&mut browser, "the pending alarm", |s| {
        s.says("Pendiente: esperando a que el device la reciba")
    });
    let stored = lab.get("/anti-theft/dev-a/alarms")["alarms"]
        .as_array()
        .map(Vec::len)
        .unwrap_or_default();

    assert_eq!(
        (
            held.el("alarm-sound").disabled,
            held.el("alarm-stop").disabled,
            done.buttons_usable(),
            stored
        ),
        (true, true, true, 1)
    );
}

/// TC-048
#[test]
fn tc_048_after_the_ack_and_the_refresh_it_shows_sonando_quedan_15_min() {
    let lab = Lab::active();
    lab.at(T0 + 1_000);
    let mut browser = lab.browser(T0 + 1_000);
    open(&mut browser);
    click(&mut browser, "alarm-sound");
    wait(&mut browser, "the pending alarm", |s| s.says("Pendiente"));
    let command = lab.take("SOUND_ALARM");
    lab.at(T0 + 5_000);
    lab.ack(command, "ok");

    browser.advance(Duration::from_secs(10));
    let view = now(&mut browser);

    assert!(
        view.says("Sonando, quedan 15 min"),
        "{}",
        view.text("alarm")
    );
}

/// TC-048
#[test]
fn tc_048_parar_asks_the_device_then_shows_parada_desde_el_panel_with_its_time() {
    let lab = Lab::active();
    lab.ringing(T0 + 5_000);
    lab.at(T0 + 10_000);
    let mut browser = lab.browser(T0 + 10_000);
    open(&mut browser);

    click(&mut browser, "alarm-stop");
    let asked = wait(&mut browser, "the stop request", |s| {
        s.says("Parada pedida, esperando al device")
    });
    let command = lab.take("STOP_ALARM");
    lab.at(T0 + 20_000);
    lab.ack(command, "ok");
    browser.advance(Duration::from_secs(10));
    let view = now(&mut browser);

    assert_eq!(
        (
            asked.says("Sonando"),
            view.says("Parada: desde el panel"),
            view.says("23:13")
        ),
        (true, true, true)
    );
}

// ---------------------------------------------------------------------------
// TC-049
// ---------------------------------------------------------------------------

/// TC-049
#[test]
fn tc_049_one_minute_into_the_siren_it_shows_quedan_14_min() {
    let lab = Lab::active();
    let (_browser, view) = open_faked(&lab, T0 + MIN, alarm_answer(ringing_alarm()));

    assert!(
        view.says("Sonando, quedan 14 min"),
        "{}",
        view.text("alarm")
    );
}

/// TC-049
#[test]
fn tc_049_thirty_seconds_left_rounds_up_to_quedan_1_min() {
    let lab = Lab::active();
    let (_browser, view) = open_faked(&lab, T0 + 14 * MIN + 30_000, alarm_answer(ringing_alarm()));

    assert!(view.says("Sonando, quedan 1 min"), "{}", view.text("alarm"));
}

/// TC-049
#[test]
fn tc_049_past_its_end_it_shows_debia_pararse_at_the_end_time() {
    let lab = Lab::active();
    let (_browser, view) = open_faked(&lab, T0 + 16 * MIN, alarm_answer(ringing_alarm()));

    assert!(
        view.says("Sonando: debía pararse a las 23:28"),
        "{}",
        view.text("alarm")
    );
}

// ---------------------------------------------------------------------------
// TC-050
// ---------------------------------------------------------------------------

/// TC-050
#[test]
fn tc_050_every_stop_reason_has_its_text_and_the_end_time() {
    let lab = Lab::active();
    let cases = [
        ("timeout", "Parada: a los 15 minutos"),
        ("pin", "Parada: con el PIN en el móvil"),
        ("mode_ended", "Parada: por fin del modo"),
        ("panel", "Parada: desde el panel"),
        ("expired_undelivered", "Parada: caducada sin entregar"),
    ];

    let mut wrong = Vec::new();
    for (reason, expected) in cases {
        let (_browser, view) = open_faked(&lab, T0 + MIN, alarm_answer(stopped_alarm(reason)));
        if !(view.says(expected) && view.says("23:13")) {
            wrong.push((reason, view.text("alarm")));
        }
    }

    assert!(wrong.is_empty(), "wrong texts: {wrong:#?}");
}

/// TC-050
#[test]
fn tc_050_an_alarm_in_error_says_the_device_could_not_sound_it() {
    let lab = Lab::active();
    let error = alarm_with(json!({ "status": "error", "ended_at": T0 }));

    let (_browser, view) = open_faked(&lab, T0 + MIN, alarm_answer(error));

    assert!(
        view.says("Error: el device no pudo hacerla sonar"),
        "{}",
        view.text("alarm")
    );
}

/// TC-050
#[test]
fn tc_050_a_failed_stop_request_says_the_device_could_not_stop_it() {
    let lab = Lab::active();
    let mut alarm = ringing_alarm();
    alarm["stop_request"] = json!({ "by": "panel", "at": T0 + 30_000, "status": "error" });

    let (_browser, view) = open_faked(&lab, T0 + MIN, alarm_answer(alarm));

    assert_eq!(
        (view.says("Sonando"), view.says("El device no pudo pararla")),
        (true, true)
    );
}

/// TC-050
#[test]
fn tc_050_with_the_mode_inactive_the_current_alarm_is_shown_without_buttons() {
    let lab = Lab::new();

    let (_browser, view) = open_faked(&lab, T0 + MIN, alarm_answer(stopped_alarm("mode_ended")));

    assert_eq!(
        (view.says("Parada: por fin del modo"), view.buttons()),
        (true, false)
    );
}

// ---------------------------------------------------------------------------
// TC-051
// ---------------------------------------------------------------------------

/// Clicks `button` with its `POST` answered by `rule` on a page showing a
/// ringing alarm; returns the view once the block shows `message`.
fn failing(button: &str, path: &str, rule: Rule, message: &str) -> Snap {
    let lab = Lab::active();
    let (mut browser, _) = open_faked(&lab, T0 + MIN, alarm_answer(ringing_alarm()));
    browser.route_method_exact("POST", path, rule);

    click(&mut browser, button);
    wait(&mut browser, message, |s| s.says(message))
}

/// TC-051
#[test]
fn tc_051_a_409_on_hacer_sonar_shows_its_text_and_keeps_the_state() {
    let view = failing(
        "alarm-sound",
        SOUND_PATH,
        Rule::Json(409, "el modo antirrobo no está activo\n"),
        "el modo antirrobo no está activo",
    );

    assert_eq!(
        (view.says("Sonando, quedan 14 min"), view.buttons_usable()),
        (true, true)
    );
}

/// TC-051
#[test]
fn tc_051_a_409_on_parar_shows_its_text_and_keeps_the_state() {
    let view = failing(
        "alarm-stop",
        STOP_PATH,
        Rule::Json(409, "no hay alarma que parar\n"),
        "no hay alarma que parar",
    );

    assert_eq!(
        (view.says("Sonando, quedan 14 min"), view.buttons_usable()),
        (true, true)
    );
}

/// TC-051
#[test]
fn tc_051_a_503_on_hacer_sonar_says_no_se_pudo_hacer_sonar() {
    let view = failing(
        "alarm-sound",
        SOUND_PATH,
        Rule::Status(503),
        "No se pudo hacer sonar",
    );

    assert_eq!(
        (view.says("Sonando, quedan 14 min"), view.buttons_usable()),
        (true, true)
    );
}

/// TC-051
#[test]
fn tc_051_a_network_failure_on_parar_says_no_se_pudo_parar() {
    let view = failing("alarm-stop", STOP_PATH, Rule::Fail, "No se pudo parar");

    assert_eq!(
        (view.says("Sonando, quedan 14 min"), view.buttons_usable()),
        (true, true)
    );
}

// ---------------------------------------------------------------------------
// TC-052
// ---------------------------------------------------------------------------

/// TC-052
#[test]
fn tc_052_a_change_by_another_client_shows_within_10_s() {
    let lab = Lab::active();
    let id = lab.ringing(T0 + 5_000);
    lab.at(T0 + 10_000);
    let mut browser = lab.browser(T0 + 10_000);
    let before = open(&mut browser);
    lab.at(T0 + 15_000);
    let body = json!({ "type": "STOPPED", "alarm_id": id, "reason": "timeout" }).to_string();
    assert_eq!(lab.report(&body), 200, "reported");

    browser.advance(Duration::from_secs(10));
    let after = now(&mut browser);

    assert_eq!(
        (
            before.says("Sonando"),
            after.says("Parada: a los 15 minutos")
        ),
        (true, true)
    );
}

/// TC-052
#[test]
fn tc_052_a_hidden_tab_requests_no_alarm() {
    let lab = Lab::active();
    let mut browser = lab.browser(T0);
    open(&mut browser);
    browser.set_visible(false);
    let hidden = browser.requests("GET", ALARM_PATH).len();

    browser.advance(Duration::from_secs(30));

    assert_eq!(browser.requests("GET", ALARM_PATH).len(), hidden);
}

/// TC-052
#[test]
fn tc_052_deactivating_hides_the_buttons_and_activating_shows_them_again() {
    let lab = Lab::active();
    lab.ringing(T0 + 5_000);
    lab.at(T0 + 10_000);
    let mut browser = lab.browser(T0 + 10_000);
    let before = open(&mut browser);

    click(&mut browser, "deactivate");
    let deactivated = wait(&mut browser, "no alarm buttons", |s| !s.buttons());
    let command = lab.take("STOP_ALARM");
    lab.at(T0 + 20_000);
    lab.ack(command, "ok");
    browser.advance(Duration::from_secs(10));
    let stopped = now(&mut browser);
    lab.at(T0 + 30_000);
    click(&mut browser, "activate");
    let reactivated = wait(&mut browser, "the alarm buttons", Snap::buttons);

    assert_eq!(
        (
            before.buttons(),
            deactivated.buttons(),
            stopped.says("Parada: por fin del modo"),
            reactivated.buttons()
        ),
        (true, false, true, true)
    );
}

/// TC-052
#[test]
fn tc_052_a_failing_alarm_load_says_so_and_the_activation_controls_still_work() {
    let lab = Lab::active();
    let mut browser = lab.browser(T0);
    browser.route_method_exact("GET", ALARM_PATH, Rule::Status(500));
    browser.open(PAGE);
    let view = wait(&mut browser, "the alarm load error", |s| {
        s.says("No se pudo cargar la alarma")
    });

    click(&mut browser, "deactivate");
    let after = wait(&mut browser, "the inactive state", |s| {
        s.text("state") == "Inactivo"
    });

    assert_eq!(
        (
            view.text("state").starts_with("Activo hasta"),
            after.usable("activate")
        ),
        (true, true)
    );
}

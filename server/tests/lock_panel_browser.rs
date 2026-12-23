//! The lock page of the panel in a real browser (#130): schedules, manual
//! lock, lock state, policy status, last lock command, the 10 s refresh and
//! the links between the device list, the map and the lock page.
//! TC-018, TC-019, TC-024..TC-061.
//!
//! The server runs in process on loopback ports with a manual clock (the
//! times it stores are set by the test); the browser uses the manual clock
//! and visibility of `browser/mod.rs`, so the 10 s refresh only runs when
//! the test advances the page clock. The device side uses the device API with
//! the example fingerprint, or the command connection.
//!
//! The page elements the tests read and use:
//! - `#device` (the device id), `#map-link` («← Mapa»); on the map page
//!   `#lock-link` («Bloqueo»);
//! - `#schedules-status` (loading or load error of the schedules),
//!   `#schedule-list` (the saved schedules, one `li` each), `#editor` (one
//!   `.schedule` element per schedule, with day checkboxes
//!   `input[data-day="mon"]`…`"sun"`, `input[data-field="start"]`,
//!   `input[data-field="end"]`, `input[data-field="enabled"]` and a «Quitar»
//!   button), `#add-schedule`, `#save-schedules`, `#save-status`;
//! - `#lock-now`, `#unlock-now`, `#order-status`;
//! - `#state-status` (loading or load error of the state), `#state` (state,
//!   origin and since), `#desired`, `#policy`, `#last-command`,
//!   `#refresh-status` (a failed refresh).

mod browser;
mod common;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;

use atalaya_server::retention::Clock;
use browser::{Browser, NOW_MS, PAGE_DEADLINE, Rule};
use common::lock::at_utc;
use common::ws::WsClient;
use common::{Cli, FP_A, FP_B, HEADER, NAME, RunningServer, exchange_over_tcp_blocking};
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV: &str = "dev-test";
const OTHER: &str = "dev-otro";
const UNKNOWN: &str = "unknown-device";
const PAGE: &str = "/lock/dev-test";
const STATE_PATH: &str = "/policies/dev-test/lock-state";
const SCHEDULES_PATH: &str = "/policies/dev-test/lock-schedules";
const LOCK_PATH: &str = "/policies/dev-test/lock";
const UNLOCK_PATH: &str = "/policies/dev-test/unlock";

/// Mon 5 Jan 2026, 12:00 Madrid: the server clock at start.
const S0: &str = "2026-01-05T11:00:00Z";

const PENDING_TEXT: &str = "El device no está conectado; la orden se le enviará cuando se conecte.";
const SENT_TEXT: &str = "Orden enviada al device; espera su confirmación.";
const ORDER_FAILED: &str = "No se pudo enviar la orden.";
const SAVE_FAILED: &str = "No se pudieron guardar las franjas.";
const REJECTED: &str = "No se guardaron las franjas:";
const SAVED: &str = "Franjas guardadas";
const NO_SCHEDULES: &str = "Sin franjas de bloqueo";
const NO_COMMANDS: &str = "Sin comandos de bloqueo";
const NO_ACK: &str = "Sin ack todavía";
const NEVER_CONFIRMED: &str = "El device aún no ha confirmado ningún bloqueo.";

const NIGHT: &str =
    r#"{"days":["mon","tue","wed","thu","fri"],"start":"22:00","end":"07:00","enabled":true}"#;
const SATURDAY: &str = r#"{"days":["sat"],"start":"09:00","end":"11:30","enabled":false}"#;

fn set_of(schedules: &[&str]) -> String {
    format!(r#"{{"schedules":[{}]}}"#, schedules.join(","))
}

// ---------------------------------------------------------------------------
// The server
// ---------------------------------------------------------------------------

/// The server in process on a temporary database, with a manual clock.
struct Lab {
    rt: tokio::runtime::Runtime,
    _dir: TempDir,
    _server: RunningServer,
    clock: Clock,
    device: SocketAddr,
    panel: SocketAddr,
}

impl Lab {
    /// `dev-test` enrolled with `FP_A`.
    fn new() -> Self {
        Self::with(&[(DEV, FP_A)])
    }

    fn with(devices: &[(&str, &str)]) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("atalaya.db");
        let cli = Cli::database(&path);
        for (device, fingerprint) in devices {
            cli.enrol(device, NAME, fingerprint);
        }
        let clock = Clock::manual(at_utc(S0));
        let server = rt.block_on(RunningServer::start_with(&path, &[], clock.clone()));
        let server = server.0;
        Self {
            device: server.device,
            panel: server.panel,
            rt,
            _dir: dir,
            _server: server,
            clock,
        }
    }

    fn set_clock(&self, instant: &str) {
        self.clock.set(at_utc(instant));
    }

    /// A panel request; the status code and the body text.
    fn panel_call(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let headers: &[(&str, &str)] = if body.is_empty() {
            &[]
        } else {
            &[("content-type", "application/json")]
        };
        let (status, body) = exchange_over_tcp_blocking(self.panel, method, path, headers, body);
        (code(&status), String::from_utf8_lossy(&body).into_owned())
    }

    fn put_schedules(&self, body: &str) {
        let (code, text) = self.panel_call("PUT", SCHEDULES_PATH, body);
        assert_eq!(code, 200, "PUT {body} must succeed: {text}");
    }

    /// The panel `GET` of the schedules, as JSON.
    fn schedules(&self) -> Value {
        parse(&self.panel_call("GET", SCHEDULES_PATH, "").1)
    }

    fn lock(&self) -> Value {
        parse(&self.panel_call("POST", LOCK_PATH, "").1)
    }

    fn unlock(&self) -> Value {
        parse(&self.panel_call("POST", UNLOCK_PATH, "").1)
    }

    fn state(&self) -> Value {
        parse(&self.panel_call("GET", STATE_PATH, "").1)
    }

    /// `GET /commands/dev-test` with its fingerprint: the delivered commands.
    fn deliver(&self) -> Vec<Value> {
        let (_, body) = exchange_over_tcp_blocking(
            self.device,
            "GET",
            &format!("/commands/{DEV}"),
            &[(HEADER, FP_A)],
            "",
        );
        parse(&String::from_utf8_lossy(&body))["commands"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    fn ack(&self, id: i64, status: &str) {
        let (line, body) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            &format!("/commands/{DEV}/ack"),
            &[(HEADER, FP_A), ("content-type", "application/json")],
            &json!({"id": id, "status": status}).to_string(),
        );
        assert_eq!(
            code(&line),
            200,
            "the ack must be accepted: {}",
            String::from_utf8_lossy(&body)
        );
    }

    /// Delivers the commands and acks the one of type `kind` with `status`.
    fn deliver_and_ack(&self, kind: &str, status: &str) {
        let id = self
            .deliver()
            .iter()
            .find(|c| c["type"] == kind)
            .and_then(|c| c["id"].as_i64())
            .unwrap_or_else(|| panic!("a {kind} is delivered"));
        self.ack(id, status);
    }

    /// A manual `LOCK` confirmed `ok`, then a schedule `UNLOCK` created at
    /// `created` (a `PUT` that ends the manual order) and acked `status` at
    /// `acked`.
    fn schedule_unlock(&self, created: &str, acked: &str, status: &str) {
        self.lock();
        self.deliver_and_ack("LOCK", "ok");
        self.set_clock(created);
        self.put_schedules(&set_of(&[SATURDAY]));
        self.set_clock(acked);
        self.deliver_and_ack("UNLOCK", status);
    }

    /// Opens the command connection of `dev-test`.
    fn connect(&self) -> WsClient {
        let addr = self.device;
        self.rt.block_on(async move {
            match WsClient::connect(addr, DEV, Some(FP_A)).await {
                Ok(client) => client,
                Err(refused) => panic!("GET /ws/{DEV} must open, got {}", refused.status_line),
            }
        })
    }

    /// A browser on the panel with the manual clock at `NOW_MS`.
    fn browser(&self) -> Browser {
        Browser::launch_manual(self.panel.port(), NOW_MS)
    }
}

fn code(status_line: &str) -> u16 {
    status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_default()
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string()))
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

const IDS: [&str; 18] = [
    "device",
    "map-link",
    "lock-link",
    "schedules-status",
    "schedule-list",
    "editor",
    "add-schedule",
    "save-schedules",
    "save-status",
    "lock-now",
    "unlock-now",
    "order-status",
    "state-status",
    "state",
    "desired",
    "policy",
    "last-command",
    "refresh-status",
];

/// Reads everything a case checks from the page in one evaluation.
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
    ids[id] = {
      present: !!el, shown: shown(el), text: text(el),
      disabled: !!(el && el.disabled), href: el ? (el.getAttribute('href') || '') : '',
    };
  }
  const rows = [...document.querySelectorAll('#editor .schedule')].map(row => {
    const field = name => row.querySelector(`input[data-field="${name}"]`);
    return {
      days: [...row.querySelectorAll('input[data-day]')].filter(b => b.checked).map(b => b.dataset.day),
      start: field('start') ? field('start').value : '',
      end: field('end') ? field('end').value : '',
      enabled: field('enabled') ? field('enabled').checked : false,
    };
  });
  const list = [...document.querySelectorAll('#schedule-list li')].map(text);
  const links = [...document.querySelectorAll('a')].filter(shown)
    .map(a => [a.getAttribute('href') || '', text(a)]);
  return {
    page: text(document.body), ids, rows, list, links,
    marker: globalThis.__atalayaMarker ?? null, path: location.pathname,
    scrollWidth: document.documentElement.scrollWidth, innerWidth,
  };
})()"#;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct El {
    present: bool,
    shown: bool,
    text: String,
    disabled: bool,
    href: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Row {
    days: Vec<String>,
    start: String,
    end: String,
    enabled: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Snap {
    page: String,
    ids: HashMap<String, El>,
    rows: Vec<Row>,
    list: Vec<String>,
    links: Vec<(String, String)>,
    marker: Option<String>,
    path: String,
    scroll_width: f64,
    inner_width: f64,
}

/// Spaces collapsed, so that texts split across nodes compare as one line.
fn norm(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Snap {
    fn el(&self, id: &str) -> El {
        self.ids.get(id).cloned().unwrap_or(El {
            present: false,
            shown: false,
            text: String::new(),
            disabled: false,
            href: String::new(),
        })
    }

    fn text(&self, id: &str) -> String {
        norm(&self.el(id).text)
    }

    fn page(&self) -> String {
        norm(&self.page)
    }

    fn shown(&self, id: &str) -> bool {
        self.el(id).shown
    }

    /// Shown and enabled.
    fn usable(&self, id: &str) -> bool {
        let el = self.el(id);
        el.shown && !el.disabled
    }

    fn has(&self, id: &str, text: &str) -> bool {
        self.text(id).contains(text)
    }

    /// The state section is loaded: state, desired, policy and last
    /// command are shown.
    fn state_loaded(&self) -> bool {
        ["state", "desired", "policy", "last-command"]
            .iter()
            .all(|id| self.shown(id))
            && !self.page().contains("Cargando estado")
    }

    /// The schedules are loaded: the editor is shown.
    fn schedules_loaded(&self) -> bool {
        self.shown("editor") && !self.page().contains("Cargando franjas")
    }
}

fn snap(browser: &mut Browser) -> Option<Snap> {
    let ids = serde_json::to_string(&IDS).unwrap();
    let value = browser.eval(&SNAPSHOT.replace("IDS", &ids))?;
    serde_json::from_value(value).ok()
}

/// Polls every 50 ms until `done` holds, failing after `PAGE_DEADLINE`.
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

/// Opens `path` and waits until the page has answered every request.
fn open(browser: &mut Browser, path: &str) {
    browser.open(path);
    wait(browser, "the page", |s| s.path == path);
    browser.quiet();
}

/// Opens the lock page of `dev-test` and waits until both loads are shown.
fn open_loaded(lab: &Lab) -> Browser {
    let mut browser = lab.browser();
    open(&mut browser, PAGE);
    wait(&mut browser, "both loads", |s| {
        s.state_loaded() && s.schedules_loaded()
    });
    browser
}

/// Runs a script against the `.schedule` element at `row` of the editor.
fn on_row(browser: &mut Browser, row: usize, body: &str) {
    let script = format!(
        "(() => {{ const row = document.querySelectorAll('#editor .schedule')[{row}]; \
         if (!row) return false; {body}; return true; }})()"
    );
    assert_eq!(
        browser.eval(&script),
        Some(Value::Bool(true)),
        "row {row} of the editor: {body}"
    );
    browser.settle();
}

fn click_day(browser: &mut Browser, row: usize, day: &str) {
    on_row(
        browser,
        row,
        &format!("row.querySelector('input[data-day=\"{day}\"]').click()"),
    );
}

fn set_time(browser: &mut Browser, row: usize, field: &str, value: &str) {
    on_row(
        browser,
        row,
        &format!(
            "const el = row.querySelector('input[data-field=\"{field}\"]'); el.value = '{value}'; \
             el.dispatchEvent(new Event('input', {{bubbles: true}})); \
             el.dispatchEvent(new Event('change', {{bubbles: true}}))"
        ),
    );
}

fn click_enabled(browser: &mut Browser, row: usize) {
    on_row(
        browser,
        row,
        "row.querySelector('input[data-field=\"enabled\"]').click()",
    );
}

fn remove_row(browser: &mut Browser, row: usize) {
    on_row(
        browser,
        row,
        "[...row.querySelectorAll('button')].find(b => b.textContent.trim() === 'Quitar').click()",
    );
}

fn click(browser: &mut Browser, id: &str) {
    browser.click(id);
    browser.settle();
}

/// Requests the page made with `method` to `path`.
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

// ---------------------------------------------------------------------------
// Links (TC-018, TC-019, TC-060)
// ---------------------------------------------------------------------------

/// TC-018
#[test]
fn tc_018_each_device_entry_links_to_its_lock_page_and_keeps_its_map_link() {
    let lab = Lab::with(&[(DEV, FP_A), (OTHER, FP_B)]);
    let mut browser = lab.browser();
    open(&mut browser, "/");

    let view = wait(&mut browser, "two lock links", |s| {
        s.links
            .iter()
            .filter(|(h, _)| h.starts_with("/lock/"))
            .count()
            == 2
    });
    let mut lock_links: Vec<(String, String)> = view
        .links
        .iter()
        .filter(|(href, _)| href.starts_with("/lock/"))
        .map(|(href, text)| (href.clone(), norm(text)))
        .collect();
    lock_links.sort();
    let mut map_links: Vec<String> = view
        .links
        .iter()
        .filter(|(href, _)| href.starts_with("/map/"))
        .map(|(href, _)| href.clone())
        .collect();
    map_links.sort();

    assert_eq!(
        (lock_links, map_links),
        (
            vec![
                ("/lock/dev-otro".to_string(), "Bloqueo".to_string()),
                ("/lock/dev-test".to_string(), "Bloqueo".to_string())
            ],
            vec!["/map/dev-otro".to_string(), "/map/dev-test".to_string()]
        )
    );
}

/// TC-019
#[test]
fn tc_019_the_map_links_to_the_lock_page_and_back() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    open(&mut browser, "/map/dev-test");
    let map = wait(&mut browser, "the lock link", |s| {
        s.el("lock-link").href == PAGE
    });
    open(&mut browser, PAGE);
    let lock = wait(&mut browser, "the map link", |s| {
        s.el("map-link").href == "/map/dev-test"
    });

    assert_eq!(
        (
            map.shown("lock-link"),
            map.text("lock-link"),
            lock.shown("map-link"),
            lock.text("map-link")
        ),
        (true, "Bloqueo".to_string(), true, "← Mapa".to_string())
    );
}

/// Focuses the first link with `href` and presses Enter on it.
fn press_link(browser: &mut Browser, href: &str) {
    let script = format!(
        "(() => {{ const a = document.querySelector('a[href=\"{href}\"]'); \
         if (!a) return false; a.focus(); return document.activeElement === a; }})()"
    );
    assert_eq!(
        browser.eval(&script),
        Some(Value::Bool(true)),
        "a link to {href}"
    );
    browser.press_enter();
}

/// TC-060
#[test]
fn tc_060_list_lock_map_and_lock_again_with_the_keyboard() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    open(&mut browser, "/");
    wait(&mut browser, "the lock link", |s| {
        s.links.iter().any(|(h, _)| h == PAGE)
    });
    let mut paths = Vec::new();

    press_link(&mut browser, PAGE);
    paths.push(
        wait(&mut browser, "the lock page", |s| {
            s.path == PAGE && s.shown("lock-now")
        })
        .path,
    );
    wait(&mut browser, "the map link", |s| {
        s.el("map-link").href == "/map/dev-test"
    });
    browser.press_with_keyboard("map-link");
    paths.push(
        wait(&mut browser, "the map page", |s| {
            s.path == "/map/dev-test" && s.el("lock-link").href == PAGE
        })
        .path,
    );
    browser.press_with_keyboard("lock-link");
    paths.push(
        wait(&mut browser, "the lock page again", |s| {
            s.path == PAGE && s.shown("lock-now")
        })
        .path,
    );

    assert_eq!(paths, vec![PAGE, "/map/dev-test", PAGE]);
}

// ---------------------------------------------------------------------------
// Schedules (TC-024..TC-032)
// ---------------------------------------------------------------------------

/// TC-024
#[test]
fn tc_024_saved_schedules_are_listed_in_order_with_days_hours_and_state() {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT, SATURDAY]));
    let mut browser = lab.browser();
    open(&mut browser, PAGE);

    let view = wait(&mut browser, "two schedules", |s| s.list.len() == 2);
    let first = norm(&view.list[0]);
    let second = norm(&view.list[1]);

    assert_eq!(
        (
            in_order(&first, &["lun", "mar", "mié", "jue", "vie"]),
            first.contains("sáb") || first.contains("dom"),
            first.contains("22:00 – 07:00 (día siguiente)"),
            first.contains("habilitada") && !first.contains("deshabilitada"),
            second.contains("sáb"),
            second.contains("09:00 – 11:30"),
            second.contains("(día siguiente)"),
            second.contains("deshabilitada"),
        ),
        (true, false, true, true, true, true, false, true),
        "{first:?} {second:?}"
    );
}

/// TC-025
#[test]
fn tc_025_a_device_without_schedules_says_so() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    open(&mut browser, PAGE);

    let view = wait(&mut browser, "the empty list", |s| s.schedules_loaded());

    assert!(view.page().contains(NO_SCHEDULES), "{view:#?}");
}

/// TC-025
#[test]
fn tc_025_removing_and_saving_the_last_schedule_shows_the_empty_list() {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT]));
    let mut browser = open_loaded(&lab);

    remove_row(&mut browser, 0);
    click(&mut browser, "save-schedules");
    let view = wait(&mut browser, "the saved empty list", |s| {
        s.has("save-status", SAVED)
    });

    assert!(view.page().contains(NO_SCHEDULES), "{view:#?}");
}

/// TC-026
#[test]
fn tc_026_edits_change_only_the_editor_until_saved() {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT]));
    let mut browser = open_loaded(&lab);
    let puts = count(&browser, "PUT", SCHEDULES_PATH);

    click_day(&mut browser, 0, "fri");
    on_row(
        &mut browser,
        0,
        "row.querySelector('input[data-day=\"sat\"]').focus()",
    );
    browser.press_space();
    browser.settle();
    set_time(&mut browser, 0, "start", "21:30");
    set_time(&mut browser, 0, "end", "06:45");
    click_enabled(&mut browser, 0);
    browser.tab_to("add-schedule");
    browser.press_space();
    browser.settle();
    click(&mut browser, "add-schedule");
    remove_row(&mut browser, 1);
    let view = wait(&mut browser, "two rows", |s| s.rows.len() == 2);

    assert_eq!(
        (
            view.rows[0].clone(),
            view.rows[1].days.clone(),
            view.rows[1].enabled,
            count(&browser, "PUT", SCHEDULES_PATH) - puts,
            lab.schedules()
        ),
        (
            Row {
                days: ["mon", "tue", "wed", "thu", "sat"]
                    .map(String::from)
                    .to_vec(),
                start: "21:30".to_string(),
                end: "06:45".to_string(),
                enabled: false
            },
            Vec::<String>::new(),
            true,
            0,
            common::json(&set_of(&[NIGHT]))
        )
    );
}

/// TC-027
#[test]
fn tc_027_add_and_save_a_night_schedule() {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);

    click(&mut browser, "add-schedule");
    for day in ["mon", "tue", "wed", "thu", "fri"] {
        click_day(&mut browser, 0, day);
    }
    set_time(&mut browser, 0, "start", "22:00");
    set_time(&mut browser, 0, "end", "07:00");
    click(&mut browser, "save-schedules");
    let view = wait(&mut browser, "the saved schedule", |s| {
        s.has("save-status", SAVED)
    });

    assert_eq!(
        (
            view.list.len(),
            view.list
                .first()
                .is_some_and(|li| norm(li).contains("(día siguiente)")),
            lab.schedules()
        ),
        (1, true, common::json(&set_of(&[NIGHT])))
    );
}

/// TC-028
#[test]
fn tc_028_saving_replaces_the_whole_set_in_displayed_order_and_week_order() {
    let lab = Lab::new();
    let a = r#"{"days":["mon"],"start":"08:00","end":"09:00","enabled":true}"#;
    let b = r#"{"days":["tue"],"start":"10:00","end":"11:00","enabled":true}"#;
    let c = r#"{"days":["wed"],"start":"12:00","end":"13:00","enabled":true}"#;
    lab.put_schedules(&set_of(&[a, b, c]));
    let mut browser = open_loaded(&lab);

    remove_row(&mut browser, 1);
    click_day(&mut browser, 0, "sun");
    click_day(&mut browser, 0, "sat");
    click(&mut browser, "save-schedules");
    wait(&mut browser, "the saved set", |s| {
        s.has("save-status", SAVED)
    });

    let edited = r#"{"days":["mon","sat","sun"],"start":"08:00","end":"09:00","enabled":true}"#;
    assert_eq!(lab.schedules(), common::json(&set_of(&[edited, c])));
}

/// TC-029
#[test]
fn tc_029_a_successful_save_reloads_the_lock_state_once() {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);
    let before = count(&browser, "GET", STATE_PATH);

    click(&mut browser, "save-schedules");
    wait(&mut browser, "the saved set", |s| {
        s.has("save-status", SAVED)
    });
    browser.quiet();

    assert_eq!(count(&browser, "GET", STATE_PATH), before + 1);
}

/// TC-030
#[test]
fn tc_030_while_saving_the_button_is_disabled_and_a_new_save_replaces_the_indicator() {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT]));
    let mut browser = open_loaded(&lab);
    let mut seen = Vec::new();

    browser.route(SCHEDULES_PATH, Rule::Hold);
    click(&mut browser, "save-schedules");
    browser.wait_held(1);
    let saving = wait(&mut browser, "saving", |s| s.page().contains("Guardando…"));
    seen.push(("saving: disabled", saving.el("save-schedules").disabled));
    click(&mut browser, "save-schedules");
    seen.push((
        "one PUT for two presses",
        count(&browser, "PUT", SCHEDULES_PATH) == 1,
    ));
    browser.route(SCHEDULES_PATH, Rule::Continue);
    browser.release("lock-schedules");
    let saved = wait(&mut browser, "saved", |s| s.has("save-status", SAVED));
    seen.push(("saved: enabled", saved.usable("save-schedules")));
    seen.push((
        "saved: no saving text",
        !saved.page().contains("Guardando…"),
    ));
    for day in ["mon", "tue", "wed", "thu", "fri"] {
        click_day(&mut browser, 0, day);
    }
    click(&mut browser, "save-schedules");
    let rejected = wait(&mut browser, "rejected", |s| s.has("save-status", REJECTED));
    seen.push(("second save replaces", !rejected.has("save-status", SAVED)));

    assert!(seen.iter().all(|(_, ok)| *ok), "{seen:#?}");
}

/// The server's rejection text of `body` (a rejected `PUT` stores nothing).
fn rejection_text(lab: &Lab, body: &str) -> String {
    let (code, text) = lab.panel_call("PUT", SCHEDULES_PATH, body);
    assert_eq!(code, 400, "the probe must be rejected: {text}");
    norm(&text)
}

/// Edits row 0 with `edit`, saves, and checks the rejection is shown with
/// the server's text, the edits are kept and nothing is saved.
fn check_rejected(edit: impl Fn(&mut Browser), body: &str, kept: Row) {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT]));
    let text = rejection_text(&lab, body);
    let mut browser = open_loaded(&lab);

    edit(&mut browser);
    click(&mut browser, "save-schedules");
    let view = wait(&mut browser, "the rejection", |s| {
        s.has("save-status", REJECTED)
    });

    assert_eq!(
        (
            view.text("save-status"),
            view.page().contains(SAVED),
            view.rows.clone(),
            lab.schedules()
        ),
        (
            format!("{REJECTED} {text}"),
            false,
            vec![kept],
            common::json(&set_of(&[NIGHT]))
        )
    );
}

/// TC-031
#[test]
fn tc_031_a_schedule_without_days_is_rejected_with_the_server_text() {
    check_rejected(
        |browser| {
            for day in ["mon", "tue", "wed", "thu", "fri"] {
                click_day(browser, 0, day);
            }
        },
        &set_of(&[r#"{"days":[],"start":"22:00","end":"07:00","enabled":true}"#]),
        Row {
            days: vec![],
            start: "22:00".to_string(),
            end: "07:00".to_string(),
            enabled: true,
        },
    );
}

/// TC-031
#[test]
fn tc_031_a_schedule_with_start_equal_to_end_is_rejected_with_the_server_text() {
    check_rejected(
        |browser| set_time(browser, 0, "end", "22:00"),
        &set_of(&[
            r#"{"days":["mon","tue","wed","thu","fri"],"start":"22:00","end":"22:00","enabled":true}"#,
        ]),
        Row {
            days: ["mon", "tue", "wed", "thu", "fri"]
                .map(String::from)
                .to_vec(),
            start: "22:00".to_string(),
            end: "22:00".to_string(),
            enabled: true,
        },
    );
}

/// TC-032
#[test]
fn tc_032_other_save_failures_keep_the_edits_and_enable_the_button() {
    let mut outcomes = Vec::new();
    for rule in [Rule::Status(500), Rule::Fail, Rule::Status(404)] {
        let lab = Lab::new();
        lab.put_schedules(&set_of(&[NIGHT]));
        let mut browser = open_loaded(&lab);
        set_time(&mut browser, 0, "start", "21:00");

        browser.route(SCHEDULES_PATH, rule);
        click(&mut browser, "save-schedules");
        let view = wait(&mut browser, "the failure", |s| {
            s.has("save-status", SAVE_FAILED)
        });
        outcomes.push((
            rule,
            view.rows.first().map(|row| row.start.clone()),
            view.usable("save-schedules"),
            view.page().contains(SAVED),
        ));
    }

    let expected: Vec<(Rule, Option<String>, bool, bool)> =
        [Rule::Status(500), Rule::Fail, Rule::Status(404)]
            .into_iter()
            .map(|rule| (rule, Some("21:00".to_string()), true, false))
            .collect();
    assert_eq!(outcomes, expected);
}

// ---------------------------------------------------------------------------
// Manual lock (TC-033..TC-038)
// ---------------------------------------------------------------------------

/// TC-033
#[test]
fn tc_033_both_manual_buttons_are_always_usable() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let mut seen = Vec::new();

    for step in ["NORMAL/NORMAL", "NORMAL/LOCKED", "LOCKED/LOCKED"] {
        match step {
            "NORMAL/LOCKED" => {
                lab.lock();
            }
            "LOCKED/LOCKED" => lab.deliver_and_ack("LOCK", "ok"),
            _ => {}
        }
        open(&mut browser, PAGE);
        let view = wait(&mut browser, "the state", |s| s.state_loaded());
        seen.push((step, view.usable("lock-now"), view.usable("unlock-now")));
    }

    assert_eq!(
        seen,
        vec![
            ("NORMAL/NORMAL", true, true),
            ("NORMAL/LOCKED", true, true),
            ("LOCKED/LOCKED", true, true)
        ]
    );
}

/// Presses a manual button while its request is held; returns what the
/// page showed while held and after the answer, and the POSTs sent.
fn held_order(
    browser: &mut Browser,
    id: &str,
    path: &str,
    keyboard: bool,
) -> Vec<(&'static str, bool)> {
    let mut seen = Vec::new();
    browser.route_exact(path, Rule::Hold);
    if keyboard {
        browser.press_with_keyboard(id);
    } else {
        click(browser, id);
    }
    browser.wait_held(1);
    let sending = wait(browser, "sending", |s| {
        s.has("order-status", "Enviando la orden…")
    });
    seen.push((
        "both disabled while sending",
        sending.el("lock-now").disabled && sending.el("unlock-now").disabled,
    ));
    click(browser, id);
    seen.push(("one POST", count(browser, "POST", path) == 1));
    browser.route_exact(path, Rule::Continue);
    browser.release(path);
    let done = wait(browser, "the answer", |s| {
        s.has("order-status", PENDING_TEXT)
    });
    seen.push((
        "both enabled after",
        done.usable("lock-now") && done.usable("unlock-now"),
    ));
    seen.push(("one message", done.text("order-status") == PENDING_TEXT));
    seen
}

/// TC-034
#[test]
fn tc_034_while_an_order_is_sent_both_buttons_are_disabled() {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);

    let mut seen = held_order(&mut browser, "lock-now", LOCK_PATH, false);
    let after_lock = lab.state()["last_command"].clone();
    seen.extend(held_order(&mut browser, "unlock-now", UNLOCK_PATH, true));
    let after_unlock = lab.state()["last_command"].clone();
    seen.push((
        "LOCK manual",
        after_lock["type"] == "LOCK" && after_lock["reason"] == "manual",
    ));
    seen.push((
        "UNLOCK manual",
        after_unlock["type"] == "UNLOCK" && after_unlock["reason"] == "manual",
    ));

    assert!(seen.iter().all(|(_, ok)| *ok), "{seen:#?}");
}

/// TC-035
#[test]
fn tc_035_a_lock_for_a_disconnected_device_is_pending_and_changes_the_desired_state() {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);

    click(&mut browser, "lock-now");
    let view = wait(&mut browser, "pending and desired", |s| {
        s.has("order-status", PENDING_TEXT) && s.has("desired", "Estado deseado: Bloqueado")
    });

    assert_eq!(
        (view.has("state", "Normal"), view.has("state", "Bloqueado")),
        (true, false)
    );
}

/// TC-036
#[test]
fn tc_036_a_lock_for_a_connected_device_is_sent() {
    let lab = Lab::new();
    let _client = lab.connect();
    let mut browser = open_loaded(&lab);

    click(&mut browser, "lock-now");
    let view = wait(&mut browser, "an answer", |s| {
        s.has("order-status", SENT_TEXT) || s.has("order-status", PENDING_TEXT)
    });

    assert_eq!(view.text("order-status"), SENT_TEXT);
}

/// TC-037
#[test]
fn tc_037_an_existing_pending_lock_is_shown_as_a_new_one() {
    let lab = Lab::new();
    let existing = lab.lock()["id"].clone();
    let mut browser = open_loaded(&lab);

    click(&mut browser, "lock-now");
    let view = wait(&mut browser, "an answer", |s| {
        !s.text("order-status").is_empty() && !s.has("order-status", "Enviando")
    });
    let locks: Vec<Value> = lab
        .deliver()
        .into_iter()
        .filter(|c| c["type"] == "LOCK")
        .map(|c| c["id"].clone())
        .collect();

    assert_eq!(
        (view.text("order-status"), locks),
        (PENDING_TEXT.to_string(), vec![existing])
    );
}

/// TC-038
#[test]
fn tc_038_a_failed_order_says_so_and_keeps_the_state() {
    let mut outcomes = Vec::new();
    for rule in [Rule::Status(500), Rule::Fail, Rule::Status(404)] {
        let lab = Lab::new();
        let mut browser = open_loaded(&lab);
        let before = snap(&mut browser).expect("the page");

        browser.route_exact(LOCK_PATH, rule);
        click(&mut browser, "lock-now");
        let view = wait(&mut browser, "the failure", |s| {
            s.has("order-status", ORDER_FAILED)
        });
        browser.quiet();
        let after = snap(&mut browser).expect("the page");
        outcomes.push((
            rule,
            after.text("state") == before.text("state")
                && after.text("desired") == before.text("desired"),
            view.usable("lock-now") && view.usable("unlock-now"),
        ));
    }

    assert_eq!(
        outcomes,
        vec![
            (Rule::Status(500), true, true),
            (Rule::Fail, true, true),
            (Rule::Status(404), true, true)
        ]
    );
}

// ---------------------------------------------------------------------------
// State, policy and last command (TC-039..TC-050)
// ---------------------------------------------------------------------------

/// Opens the lock page and returns it once the state is shown.
fn state_view(lab: &Lab) -> Snap {
    let mut browser = lab.browser();
    open(&mut browser, PAGE);
    wait(&mut browser, "the state", |s| s.state_loaded())
}

/// TC-039
#[test]
fn tc_039_a_manual_lock_shows_locked_manual_and_its_time() {
    let lab = Lab::new();
    lab.set_clock("2026-01-02T01:00:00Z");
    lab.lock();
    // 03:04 Madrid (UTC+1).
    lab.set_clock("2026-01-02T02:04:00Z");
    lab.deliver_and_ack("LOCK", "ok");

    let view = state_view(&lab);

    assert_eq!(
        (
            view.has("state", "Bloqueado"),
            view.has("state", "manual"),
            view.has("state", "02/01/2026 03:04")
        ),
        (true, true, true),
        "{:?}",
        view.text("state")
    );
}

/// TC-039
#[test]
fn tc_039_a_schedule_unlock_shows_normal_by_schedule_and_its_time() {
    let lab = Lab::new();
    lab.set_clock("2026-03-04T04:00:00Z");
    // 06:06 Madrid (UTC+1).
    lab.schedule_unlock("2026-03-04T05:00:00Z", "2026-03-04T05:06:00Z", "ok");

    let view = state_view(&lab);

    assert_eq!(
        (
            view.has("state", "Normal"),
            view.has("state", "por franja"),
            view.has("state", "04/03/2026 06:06")
        ),
        (true, true, true),
        "{:?}",
        view.text("state")
    );
}

/// TC-040
#[test]
fn tc_040_a_device_that_never_confirmed_shows_normal_without_origin_or_time() {
    let lab = Lab::new();

    let view = state_view(&lab);
    let state = view.text("state");

    assert_eq!(
        (
            state.contains("Normal"),
            state.contains(NEVER_CONFIRMED),
            state.contains("manual") || state.contains("por franja"),
            state.contains('/')
        ),
        (true, true, false, false),
        "{state:?}"
    );
}

/// TC-041
#[test]
fn tc_041_state_and_desired_are_both_shown_when_they_differ() {
    let lab = Lab::new();
    lab.lock();
    let normal_locked = state_view(&lab);
    lab.deliver_and_ack("LOCK", "ok");
    lab.unlock();
    let locked_normal = state_view(&lab);

    assert_eq!(
        (
            normal_locked.has("state", "Normal"),
            normal_locked.text("desired"),
            locked_normal.has("state", "Bloqueado"),
            locked_normal.text("desired")
        ),
        (
            true,
            "Estado deseado: Bloqueado".to_string(),
            true,
            "Estado deseado: Normal".to_string()
        )
    );
}

/// TC-042
#[test]
fn tc_042_equal_state_and_desired_is_applied_even_after_an_error() {
    let lab = Lab::new();
    let without_command = state_view(&lab).text("policy");
    lab.unlock();
    lab.deliver_and_ack("UNLOCK", "error");
    let with_error = state_view(&lab).text("policy");

    assert_eq!(
        (without_command, with_error),
        (
            "Política: aplicada".to_string(),
            "Política: aplicada".to_string()
        )
    );
}

/// TC-043
#[test]
fn tc_043_a_pending_or_sent_lock_is_policy_pending() {
    let lab = Lab::new();
    lab.lock();
    let pending = state_view(&lab);
    lab.deliver();
    let sent = state_view(&lab);

    assert_eq!(
        (
            pending.text("policy"),
            sent.text("policy"),
            sent.has("last-command", "enviado")
        ),
        (
            "Política: pendiente".to_string(),
            "Política: pendiente".to_string(),
            true
        )
    );
}

/// TC-044
#[test]
fn tc_044_an_error_ack_is_policy_not_applied() {
    let lab = Lab::new();
    lab.lock();
    lab.deliver_and_ack("LOCK", "error");

    let view = state_view(&lab);

    assert_eq!(
        view.text("policy"),
        "Política: no aplicada (el device respondió con error)"
    );
}

const DIFFERENT_WITHOUT_COMMAND: &str =
    r#"{"state":"NORMAL","origin":null,"since":null,"desired":"LOCKED","last_command":null}"#;

/// TC-045
#[test]
fn tc_045_a_difference_without_lock_command_is_policy_pending() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.route(STATE_PATH, Rule::Json(200, DIFFERENT_WITHOUT_COMMAND));
    open(&mut browser, PAGE);

    let view = wait(&mut browser, "the state", |s| s.state_loaded());

    assert_eq!(
        (view.text("policy"), view.has("last-command", NO_COMMANDS)),
        ("Política: pendiente".to_string(), true)
    );
}

/// TC-046
#[test]
fn tc_046_a_pending_then_sent_lock_shows_its_type_reason_state_time_and_no_ack() {
    let lab = Lab::new();
    lab.lock();
    let pending = state_view(&lab).text("last-command");
    lab.deliver();
    let sent = state_view(&lab).text("last-command");

    let shows = |text: &str, status: &str| {
        ["Bloquear", "manual", status, "05/01/2026 12:00", NO_ACK]
            .iter()
            .all(|part| text.contains(part))
    };
    assert_eq!(
        (shows(&pending, "pendiente"), shows(&sent, "enviado")),
        (true, true),
        "{pending:?} {sent:?}"
    );
}

/// TC-047
#[test]
fn tc_047_an_acked_schedule_unlock_shows_its_ack_time_and_result() {
    let mut texts = Vec::new();
    for status in ["ok", "error"] {
        let lab = Lab::new();
        lab.set_clock("2026-03-04T04:00:00Z");
        // Created 06:00, acked 06:06 Madrid.
        lab.schedule_unlock("2026-03-04T05:00:00Z", "2026-03-04T05:06:00Z", status);
        let text = state_view(&lab).text("last-command");
        texts.push((
            status,
            [
                "Desbloquear",
                "por franja",
                status,
                "04/03/2026 06:00",
                "04/03/2026 06:06",
            ]
            .iter()
            .all(|part| text.contains(part))
                && !text.contains(NO_ACK),
            text,
        ));
    }

    assert!(texts.iter().all(|(_, ok, _)| *ok), "{texts:#?}");
}

const LEGACY_OK: &str = r#"{"state":"LOCKED","origin":"MANUAL","since":1767610800000,"desired":"LOCKED","last_command":{"id":9,"type":"LOCK","reason":"manual","status":"ok","created_at":1767610800000,"acked_at":null}}"#;

/// TC-048
#[test]
fn tc_048_a_legacy_ok_command_shows_no_ack_time_and_no_missing_ack() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.route(STATE_PATH, Rule::Json(200, LEGACY_OK));
    open(&mut browser, PAGE);

    let view = wait(&mut browser, "the state", |s| s.state_loaded());
    let text = view.text("last-command");

    assert_eq!(
        (
            view.has("state", "Bloqueado"),
            text.contains("Bloquear") && text.contains("ok"),
            text.matches("05/01/2026 12:00").count(),
            text.contains(NO_ACK)
        ),
        (true, true, 1, false),
        "{text:?}"
    );
}

/// TC-049
#[test]
fn tc_049_no_lock_command_says_so() {
    let lab = Lab::new();

    let view = state_view(&lab);

    assert!(view.has("last-command", NO_COMMANDS), "{view:#?}");
}

/// TC-050
#[test]
fn tc_050_a_manual_lock_confirmed_by_the_device_shows_up_without_reload() {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);
    browser.eval("globalThis.__atalayaMarker = 'kept'");

    click(&mut browser, "lock-now");
    let pending = wait(&mut browser, "the pending lock", |s| {
        s.has("order-status", PENDING_TEXT) && s.has("last-command", "pendiente")
    });
    // 12:05 Madrid.
    lab.set_clock("2026-01-05T11:05:00Z");
    lab.deliver_and_ack("LOCK", "ok");
    browser.advance(Duration::from_secs(10));
    let confirmed = wait(&mut browser, "the confirmed lock", |s| {
        s.has("state", "Bloqueado")
    });

    assert_eq!(
        (
            pending.text("desired"),
            pending.has("state", "Normal"),
            pending.text("policy"),
            ["Bloquear", "manual", "pendiente"]
                .iter()
                .all(|t| pending.has("last-command", t)),
            confirmed.has("state", "manual"),
            confirmed.text("policy"),
            confirmed.has("last-command", "05/01/2026 12:05"),
            confirmed.marker
        ),
        (
            "Estado deseado: Bloqueado".to_string(),
            true,
            "Política: pendiente".to_string(),
            true,
            true,
            "Política: aplicada".to_string(),
            true,
            Some("kept".to_string())
        )
    );
}

// ---------------------------------------------------------------------------
// Periodic refresh (TC-051..TC-055)
// ---------------------------------------------------------------------------

/// TC-051
#[test]
fn tc_051_the_state_is_requested_again_every_ten_seconds() {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);
    let start = count(&browser, "GET", STATE_PATH);
    lab.lock();

    browser.advance(Duration::from_millis(9_500));
    let early = count(&browser, "GET", STATE_PATH) - start;
    browser.advance(Duration::from_millis(500));
    let on_time = count(&browser, "GET", STATE_PATH) - start;
    let view = wait(&mut browser, "the new state", |s| {
        s.has("desired", "Estado deseado: Bloqueado")
    });

    assert_eq!(
        (early, on_time, view.has("last-command", "pendiente")),
        (0, 1, true)
    );
}

/// TC-052
#[test]
fn tc_052_a_refresh_keeps_edits_indicators_and_messages() {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT]));
    let mut browser = open_loaded(&lab);
    click(&mut browser, "save-schedules");
    wait(&mut browser, "saved", |s| s.has("save-status", SAVED));
    click(&mut browser, "lock-now");
    wait(&mut browser, "the order", |s| {
        s.has("order-status", PENDING_TEXT)
    });
    click_day(&mut browser, 0, "mon");
    browser.quiet();
    let before = snap(&mut browser).expect("the page");
    let gets = count(&browser, "GET", SCHEDULES_PATH);
    let states = count(&browser, "GET", STATE_PATH);

    browser.advance(Duration::from_secs(10));
    let after = snap(&mut browser).expect("the page");

    assert_eq!(
        (
            after.rows.clone(),
            after.text("save-status"),
            after.text("order-status"),
            count(&browser, "GET", SCHEDULES_PATH) - gets,
            count(&browser, "GET", STATE_PATH) - states
        ),
        (
            before.rows.clone(),
            before.text("save-status"),
            before.text("order-status"),
            0,
            1
        )
    );
}

/// TC-053
#[test]
fn tc_053_a_hidden_tab_does_not_poll_and_a_visible_one_refreshes_at_once() {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);
    let start = count(&browser, "GET", STATE_PATH);
    let mut seen = Vec::new();
    let note = |browser: &Browser| count(browser, "GET", STATE_PATH) - start;

    browser.set_visible(false);
    browser.advance(Duration::from_secs(25));
    seen.push(note(&browser));
    browser.set_visible(true);
    seen.push(note(&browser));
    for _ in 0..3 {
        browser.set_visible(false);
        browser.set_visible(true);
    }
    seen.push(note(&browser));
    browser.advance(Duration::from_secs(10));
    seen.push(note(&browser));
    browser.advance(Duration::from_secs(10));
    seen.push(note(&browser));

    assert_eq!(seen, vec![0, 1, 4, 5, 6]);
}

/// Opens the page, makes the next refresh answer with `rule`, then lets the
/// following one reach the server.
fn failed_refresh(rule: Rule) -> (Snap, Snap, Snap) {
    let lab = Lab::new();
    let mut browser = open_loaded(&lab);
    let loaded = snap(&mut browser).expect("the page");

    browser.route(STATE_PATH, rule);
    browser.advance(Duration::from_secs(10));
    let failed = wait(&mut browser, "the refresh failure", |s| {
        s.has("refresh-status", "No se pudo actualizar el estado.")
    });
    browser.route(STATE_PATH, Rule::Continue);
    browser.advance(Duration::from_secs(10));
    let recovered = snap(&mut browser).expect("the page");
    (loaded, failed, recovered)
}

/// TC-054
#[test]
fn tc_054_a_failed_refresh_keeps_the_last_state_until_the_next_success() {
    let mut outcomes = Vec::new();
    for rule in [Rule::Status(500), Rule::Fail] {
        let (loaded, failed, recovered) = failed_refresh(rule);
        outcomes.push((
            rule,
            failed.text("state") == loaded.text("state")
                && failed.text("policy") == loaded.text("policy"),
            recovered
                .text("refresh-status")
                .contains("No se pudo actualizar"),
            recovered.state_loaded(),
        ));
    }

    assert_eq!(
        outcomes,
        vec![
            (Rule::Status(500), true, false, true),
            (Rule::Fail, true, false, true)
        ]
    );
}

/// TC-055
#[test]
fn tc_055_a_missing_device_is_not_polled() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let path = format!("/lock/{UNKNOWN}");
    open(&mut browser, &path);
    wait(&mut browser, "the unknown device", |s| {
        s.page().to_lowercase().contains("no existe")
    });
    let state_path = format!("/policies/{UNKNOWN}/lock-state");
    let start = count(&browser, "GET", &state_path);

    browser.advance(Duration::from_secs(25));

    assert_eq!(count(&browser, "GET", &state_path), start);
}

// ---------------------------------------------------------------------------
// Loading, errors, unknown device and narrow screen (TC-056..TC-059, TC-061)
// ---------------------------------------------------------------------------

/// TC-056
#[test]
fn tc_056_each_load_shows_its_own_loading_indicator() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.route(SCHEDULES_PATH, Rule::Hold);
    browser.route(STATE_PATH, Rule::Hold);
    browser.open(PAGE);
    browser.wait_held(2);
    let both = wait(&mut browser, "both loading", |s| {
        s.page().contains("Cargando franjas…") && s.page().contains("Cargando estado…")
    });

    browser.route(STATE_PATH, Rule::Continue);
    browser.release("lock-state");
    let state_done = wait(&mut browser, "the state", |s| s.state_loaded());
    browser.route(SCHEDULES_PATH, Rule::Continue);
    browser.release("lock-schedules");
    let all_done = wait(&mut browser, "the schedules", |s| s.schedules_loaded());

    assert_eq!(
        (
            both.shown("state"),
            state_done.page().contains("Cargando estado…"),
            state_done.page().contains("Cargando franjas…"),
            all_done.page().contains("Cargando")
        ),
        (false, false, true, false)
    );
}

/// TC-057
#[test]
fn tc_057_a_failed_schedule_load_hides_the_editor_and_keeps_the_rest() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.route(SCHEDULES_PATH, Rule::Status(500));
    open(&mut browser, PAGE);

    let view = wait(&mut browser, "the schedule error", |s| {
        s.page()
            .to_lowercase()
            .contains("no se pudieron cargar las franjas")
            && s.state_loaded()
    });

    assert_eq!(
        (
            view.shown("editor"),
            view.shown("save-schedules"),
            view.usable("lock-now"),
            view.usable("unlock-now"),
            view.shown("last-command")
        ),
        (false, false, true, true, true)
    );
}

/// TC-058
#[test]
fn tc_058_a_failed_first_state_load_shows_no_state_and_keeps_the_rest() {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT]));
    let mut browser = lab.browser();
    browser.route(STATE_PATH, Rule::Status(500));
    open(&mut browser, PAGE);

    let view = wait(&mut browser, "the state error", |s| {
        s.page().contains("No se pudo cargar el estado.") && s.schedules_loaded()
    });

    assert_eq!(
        (
            ["state", "desired", "policy", "last-command"].map(|id| view.shown(id)),
            view.list.len(),
            view.usable("lock-now"),
            view.usable("unlock-now")
        ),
        ([false; 4], 1, true, true)
    );
}

/// TC-059
#[test]
fn tc_059_an_unknown_device_shows_only_that_it_does_not_exist() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    open(&mut browser, &format!("/lock/{UNKNOWN}"));

    let view = wait(&mut browser, "the unknown device", |s| {
        s.page().to_lowercase().contains("no existe")
    });

    assert_eq!(
        [
            "editor",
            "schedule-list",
            "save-schedules",
            "lock-now",
            "unlock-now",
            "state",
            "desired",
            "policy",
            "last-command"
        ]
        .map(|id| view.shown(id)),
        [false; 9]
    );
}

/// TC-061
#[test]
fn tc_061_a_narrow_screen_keeps_every_control_without_horizontal_scroll() {
    let lab = Lab::new();
    lab.put_schedules(&set_of(&[NIGHT]));
    let mut browser = lab.browser();
    browser.viewport(360, 740);
    open(&mut browser, PAGE);

    let view = wait(&mut browser, "both loads", |s| {
        s.state_loaded() && s.schedules_loaded()
    });

    assert_eq!(
        (
            view.scroll_width <= view.inner_width,
            [
                "editor",
                "add-schedule",
                "save-schedules",
                "lock-now",
                "unlock-now",
                "state"
            ]
            .map(|id| view.shown(id))
        ),
        (true, [true; 6]),
        "{} > {}",
        view.scroll_width,
        view.inner_width
    );
}

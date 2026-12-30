//! The anti-theft mode page of the panel in a real browser (#242, server
//! part of #151): links, state and actions, the alert numbers form, the
//! alerts view, the 10 s refresh, loading and errors. TC-035..TC-047.
//!
//! The server runs in process on loopback ports with a manual clock and
//! serves the page and its files. The panel API the page reads (`GET
//! /anti-theft/{device}`, `…/alert-numbers`, `…/alerts`) is faked by the
//! browser with fixed answers, so each case sets exactly what the page
//! receives; actions held by the test go to the real server. The browser
//! uses the manual clock and visibility of `browser/mod.rs`, in
//! `Europe/Madrid`, at 2026-11-18 10:30 local.
//!
//! The page elements the tests read and use:
//! - `#device` (the device id), `#map-link` («← Mapa»); on the map page
//!   `#anti-theft-link`, in the device list one `a.anti-theft` per entry
//!   («Modo antirrobo»);
//! - `#loading` (first load), `#not-found` (unknown device);
//! - `#state` («Activo hasta …» or «Inactivo»), `#state-status` (load
//!   error of the state), `#activate`, `#renew`, `#deactivate`,
//!   `#action-status` (result of an action);
//! - `#numbers-status` (load error of the numbers), `#number-list` with one
//!   `.number-row` per number (`input[data-field="name"]`,
//!   `input[data-field="number"]`, buttons «Subir», «Bajar», «Quitar»),
//!   `#add-number`, `#save-numbers`, `#save-status`, `#no-numbers` (the
//!   notice of an empty saved list);
//! - `#alerts-status` (load error of the alerts), `#alerts` (the events),
//!   `#refresh-status` (a failed periodic refresh).

mod browser;
mod common;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;

use atalaya_server::retention::Clock;
use browser::{Browser, NOW_MS, PAGE_DEADLINE, Rule};
use common::alerts::{A, B, numbers};
use common::{Cli, FP_A, FP_B, NAME, RunningServer, exchange_over_tcp_blocking};
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV: &str = "dev-test";
const OTHER: &str = "dev-otro";
const PAGE: &str = "/anti-theft-mode/dev-test";
const STATE_PATH: &str = "/anti-theft/dev-test";
const NUMBERS_PATH: &str = "/anti-theft/dev-test/alert-numbers";
const ALERTS_PATH: &str = "/anti-theft/dev-test/alerts";

/// 2026-11-18 10:30 Europe/Madrid: the page's "now".
const PAGE_NOW: i64 = NOW_MS - 5_400_000;
/// 2026-11-18 10:00 Madrid.
const H10_00: i64 = NOW_MS - 7_200_000;
/// 2026-11-18 11:20 Madrid.
const H11_20: i64 = NOW_MS - 2_400_000;
/// 2026-11-19 00:50 Madrid: another day.
const TOMORROW_00_50: i64 = NOW_MS + 46_200_000;
/// One minute in ms.
const MIN: i64 = 60_000;

const NO_NUMBERS: &str =
    "Sin números de aviso: los avisos del modo antirrobo no tienen destinatarios";
const REJECTION: &str = "invalid alert numbers: número 2 repetido: «600 000 000»";

// ---------------------------------------------------------------------------
// The server and the fake answers
// ---------------------------------------------------------------------------

/// The server in process on a temporary database, with a manual clock.
struct Lab {
    _rt: tokio::runtime::Runtime,
    _dir: TempDir,
    _server: RunningServer,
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
        let (server, _) = rt.block_on(RunningServer::start_with(
            &path,
            &[],
            Clock::manual(PAGE_NOW),
        ));
        Self {
            panel: server.panel,
            _rt: rt,
            _dir: dir,
            _server: server,
        }
    }

    /// A panel `POST` with no body; the status code.
    fn post(&self, path: &str) -> u16 {
        let (status, _) = exchange_over_tcp_blocking(self.panel, "POST", path, &[], "");
        status
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or_default()
    }

    fn browser(&self) -> Browser {
        Browser::launch_manual(self.panel.port(), PAGE_NOW)
    }
}

/// A `'static` text for the browser's fixed answers.
fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// The panel's `GET /anti-theft/{device}` with an activation vigente until
/// `ends_at`, or with none.
fn state_body(ends_at: Option<i64>) -> &'static str {
    let body = match ends_at {
        Some(ends_at) => json!({ "activation": {
            "id": 7, "started_at": ends_at - 3_600_000, "ends_at": ends_at,
            "ended_at": null, "end_reason": null,
            "events": [{ "type": "ACTIVATED", "by": "panel", "at": ends_at - 3_600_000 }],
        } }),
        None => json!({ "activation": null }),
    };
    leak(body.to_string())
}

fn numbers_answer(list: &[(&str, &str)]) -> &'static str {
    leak(numbers(list).to_string())
}

const NO_ALERTS: &str = r#"{"activation_id":null,"events":[]}"#;

/// Answers the three reads of the page with fixed bodies.
fn fake(browser: &mut Browser, state: &'static str, list: &'static str, alerts: &'static str) {
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, state));
    browser.route_method_exact("GET", NUMBERS_PATH, Rule::Json(200, list));
    browser.route_method_exact("GET", ALERTS_PATH, Rule::Json(200, alerts));
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

const IDS: [&str; 20] = [
    "device",
    "map-link",
    "anti-theft-link",
    "loading",
    "not-found",
    "state",
    "state-status",
    "activate",
    "renew",
    "deactivate",
    "action-status",
    "numbers-status",
    "number-list",
    "add-number",
    "save-numbers",
    "save-status",
    "no-numbers",
    "alerts-status",
    "alerts",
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
  const rows = [...document.querySelectorAll('#number-list .number-row')].map(row => {
    const field = name => row.querySelector(`input[data-field="${name}"]`);
    const button = label => [...row.querySelectorAll('button')]
      .find(b => b.textContent.trim() === label);
    const usable = label => !!button(label) && !button(label).disabled;
    return {
      name: field('name') ? field('name').value : '',
      number: field('number') ? field('number').value : '',
      up: usable('Subir'), down: usable('Bajar'), remove: usable('Quitar'),
    };
  });
  const links = [...document.querySelectorAll('a')].filter(shown)
    .map(a => [a.getAttribute('href') || '', text(a), a.className || '']);
  const active = document.activeElement;
  return {
    page: text(document.body), ids, rows, links, path: location.pathname,
    focus: active && active.dataset ? (active.dataset.field || active.id || '') : '',
  };
})()"#;

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct El {
    present: bool,
    shown: bool,
    text: String,
    disabled: bool,
    href: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Row {
    name: String,
    number: String,
    up: bool,
    down: bool,
    remove: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Snap {
    page: String,
    ids: HashMap<String, El>,
    rows: Vec<Row>,
    links: Vec<(String, String, String)>,
    path: String,
    focus: String,
}

/// Spaces collapsed, so that texts split across nodes compare as one line.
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

    /// The text of `id` in lowercase.
    fn lower(&self, id: &str) -> String {
        self.text(id).to_lowercase()
    }

    fn shown(&self, id: &str) -> bool {
        self.el(id).shown
    }

    fn usable(&self, id: &str) -> bool {
        let el = self.el(id);
        el.shown && !el.disabled
    }

    /// The page has loaded: no loading indicator and the state is shown.
    fn loaded(&self) -> bool {
        !self.shown("loading") && self.shown("state") && !self.text("state").is_empty()
    }

    /// `(name, number)` of each row of the form.
    fn row_values(&self) -> Vec<(String, String)> {
        self.rows
            .iter()
            .map(|row| (row.name.clone(), row.number.clone()))
            .collect()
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

/// The current view, once the page has handled its answers.
fn now(browser: &mut Browser) -> Snap {
    browser.quiet();
    wait(browser, "a view", |_| true)
}

/// Opens `path` and waits until the page has answered every request.
fn open(browser: &mut Browser, path: &str) {
    browser.open(path);
    wait(browser, "the page", |s| s.path == path);
    browser.quiet();
}

/// A browser on the page of `dev-test` with the three fixed answers, loaded.
fn open_with(lab: &Lab, state: &'static str, list: &'static str, alerts: &'static str) -> Browser {
    let mut browser = lab.browser();
    fake(&mut browser, state, list, alerts);
    open(&mut browser, PAGE);
    wait(&mut browser, "the loaded page", Snap::loaded);
    browser
}

/// Runs a script against the `.number-row` at `row`.
fn on_row(browser: &mut Browser, row: usize, body: &str) {
    let script = format!(
        "(() => {{ const row = document.querySelectorAll('#number-list .number-row')[{row}]; \
         if (!row) return false; {body}; return true; }})()"
    );
    assert_eq!(
        browser.eval(&script),
        Some(Value::Bool(true)),
        "row {row} of the form: {body}"
    );
    browser.settle();
}

/// Types `value` into `field` of the row at `row`.
fn type_into(browser: &mut Browser, row: usize, field: &str, value: &str) {
    on_row(
        browser,
        row,
        &format!(
            "const el = row.querySelector('input[data-field=\"{field}\"]'); el.focus(); \
             el.value = '{value}'; el.dispatchEvent(new Event('input', {{bubbles: true}})); \
             el.dispatchEvent(new Event('change', {{bubbles: true}}))"
        ),
    );
}

/// Clicks the button labelled `label` of the row at `row`.
fn row_button(browser: &mut Browser, row: usize, label: &str) {
    on_row(
        browser,
        row,
        &format!(
            "[...row.querySelectorAll('button')].find(b => b.textContent.trim() === '{label}').click()"
        ),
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

fn pair(entry: (&str, &str)) -> (String, String) {
    (entry.0.to_string(), entry.1.to_string())
}

// ---------------------------------------------------------------------------
// TC-035: links
// ---------------------------------------------------------------------------

/// TC-035
#[test]
fn tc_035_each_device_entry_links_to_its_anti_theft_page() {
    let lab = Lab::with(&[(DEV, FP_A), (OTHER, FP_B)]);
    let mut browser = lab.browser();
    open(&mut browser, "/");

    let view = wait(&mut browser, "two anti-theft links", |s| {
        s.links
            .iter()
            .filter(|(href, _, _)| href.starts_with("/anti-theft-mode/"))
            .count()
            == 2
    });
    let mut links: Vec<(String, String, bool)> = view
        .links
        .iter()
        .filter(|(href, _, _)| href.starts_with("/anti-theft-mode/"))
        .map(|(href, text, class)| {
            (
                href.clone(),
                norm(text),
                class.split_whitespace().any(|c| c == "anti-theft"),
            )
        })
        .collect();
    links.sort();

    assert_eq!(
        links,
        vec![
            (
                "/anti-theft-mode/dev-otro".to_string(),
                "Modo antirrobo".to_string(),
                true
            ),
            (
                "/anti-theft-mode/dev-test".to_string(),
                "Modo antirrobo".to_string(),
                true
            ),
        ]
    );
}

/// TC-035
#[test]
fn tc_035_the_map_links_to_the_page_and_the_page_back_to_the_map() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    fake(
        &mut browser,
        state_body(None),
        numbers_answer(&[]),
        NO_ALERTS,
    );
    open(&mut browser, "/map/dev-test");
    let map = wait(&mut browser, "the anti-theft link", |s| {
        s.el("anti-theft-link").href == PAGE
    });
    open(&mut browser, PAGE);
    let page = wait(&mut browser, "the map link", |s| {
        s.el("map-link").href == "/map/dev-test"
    });

    assert_eq!(
        (
            map.text("anti-theft-link"),
            page.text("map-link"),
            page.text("device").contains(DEV)
        ),
        ("Modo antirrobo".to_string(), "← Mapa".to_string(), true)
    );
}

// ---------------------------------------------------------------------------
// TC-036 to TC-038: state and actions
// ---------------------------------------------------------------------------

/// TC-036
#[test]
fn tc_036_an_activation_ending_today_shows_activo_hasta_hh_mm() {
    let lab = Lab::new();
    let mut browser = open_with(
        &lab,
        state_body(Some(H11_20)),
        numbers_answer(&[]),
        NO_ALERTS,
    );

    assert_eq!(now(&mut browser).text("state"), "Activo hasta 11:20");
}

/// TC-036
#[test]
fn tc_036_an_activation_ending_another_day_shows_the_date() {
    let lab = Lab::new();
    let mut browser = open_with(
        &lab,
        state_body(Some(TOMORROW_00_50)),
        numbers_answer(&[]),
        NO_ALERTS,
    );

    assert_eq!(
        now(&mut browser).text("state"),
        "Activo hasta 19/11/2026 00:50"
    );
}

/// TC-036
#[test]
fn tc_036_no_activation_shows_inactivo() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[]), NO_ALERTS);

    assert_eq!(now(&mut browser).text("state"), "Inactivo");
}

/// Holds the `POST` of `action`, clicks its button twice, reads the
/// buttons while held, answers the state with `after` and releases the
/// action to the server. Returns whether the three buttons were disabled
/// while held, the state shown after, the number of `POST`s and whether
/// the alerts were requested again.
fn act_and_follow(
    lab: &Lab,
    before: Option<i64>,
    action: &str,
    after: Option<i64>,
) -> (bool, String, usize, bool) {
    let mut browser = open_with(lab, state_body(before), numbers_answer(&[]), NO_ALERTS);
    let path = format!("/anti-theft/{DEV}/{action}");
    browser.route_method_exact("POST", &path, Rule::Hold);
    let alerts_before = count(&browser, "GET", ALERTS_PATH);

    click(&mut browser, action);
    browser.wait_held(1);
    let held = now(&mut browser);
    browser.click(action);
    browser.settle();
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, state_body(after)));
    browser.release(&path);
    let expected = if after.is_some() {
        "Activo hasta"
    } else {
        "Inactivo"
    };
    let done = wait(&mut browser, "the new state", |s| {
        s.text("state").starts_with(expected) && s.usable("activate")
    });

    (
        ["activate", "renew", "deactivate"]
            .iter()
            .all(|id| held.el(id).disabled),
        done.text("state"),
        count(&browser, "POST", &path),
        count(&browser, "GET", ALERTS_PATH) > alerts_before,
    )
}

/// TC-037
#[test]
fn tc_037_activar_disables_the_buttons_then_shows_the_new_state_and_reloads_the_alerts() {
    let lab = Lab::new();

    let seen = act_and_follow(&lab, None, "activate", Some(PAGE_NOW + 60 * MIN));

    assert_eq!(seen, (true, "Activo hasta 11:30".to_string(), 1, true));
}

/// TC-037
#[test]
fn tc_037_renovar_disables_the_buttons_then_shows_the_new_end() {
    let lab = Lab::new();
    assert_eq!(lab.post("/anti-theft/dev-test/activate"), 201);

    let seen = act_and_follow(
        &lab,
        Some(PAGE_NOW + 60 * MIN),
        "renew",
        Some(PAGE_NOW + 70 * MIN),
    );

    assert_eq!(seen, (true, "Activo hasta 11:40".to_string(), 1, true));
}

/// TC-037
#[test]
fn tc_037_desactivar_disables_the_buttons_then_shows_inactivo() {
    let lab = Lab::new();
    assert_eq!(lab.post("/anti-theft/dev-test/activate"), 201);

    let seen = act_and_follow(&lab, Some(PAGE_NOW + 60 * MIN), "deactivate", None);

    assert_eq!(seen, (true, "Inactivo".to_string(), 1, true));
}

/// Answers «Renovar» with `rule`; returns the action message (lowercase),
/// the state shown, and whether the three buttons are usable again.
fn renew_failing(rule: Rule) -> (String, String, bool) {
    let lab = Lab::new();
    let mut browser = open_with(
        &lab,
        state_body(Some(H11_20)),
        numbers_answer(&[]),
        NO_ALERTS,
    );
    browser.route_method_exact("POST", "/anti-theft/dev-test/renew", rule);

    click(&mut browser, "renew");
    let view = wait(&mut browser, "the action message", |s| {
        !s.text("action-status").is_empty()
    });

    (
        view.lower("action-status"),
        view.text("state"),
        ["activate", "renew", "deactivate"]
            .iter()
            .all(|id| view.usable(id)),
    )
}

/// TC-038
#[test]
fn tc_038_a_409_shows_no_hay_activacion_vigente_and_keeps_the_state() {
    let (message, state, usable) = renew_failing(Rule::Status(409));

    assert_eq!(
        (message.contains("no hay activación vigente"), state, usable),
        (true, "Activo hasta 11:20".to_string(), true)
    );
}

/// TC-038
#[test]
fn tc_038_a_500_says_the_action_could_not_be_done_and_keeps_the_state() {
    let (message, state, usable) = renew_failing(Rule::Status(500));

    assert_eq!(
        (message.contains("no se pudo"), state, usable),
        (true, "Activo hasta 11:20".to_string(), true)
    );
}

/// TC-038
#[test]
fn tc_038_a_network_error_says_the_action_could_not_be_done_and_keeps_the_state() {
    let (message, state, usable) = renew_failing(Rule::Fail);

    assert_eq!(
        (message.contains("no se pudo"), state, usable),
        (true, "Activo hasta 11:20".to_string(), true)
    );
}

// ---------------------------------------------------------------------------
// TC-039 to TC-042: the numbers form
// ---------------------------------------------------------------------------

/// TC-039
#[test]
fn tc_039_the_saved_list_is_shown_in_order_with_names_and_e164() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[B, A]), NO_ALERTS);

    let view = now(&mut browser);

    assert_eq!(view.row_values(), vec![pair(B), pair(A)]);
}

/// TC-039
#[test]
fn tc_039_the_first_subir_and_the_last_bajar_are_disabled() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[A, B]), NO_ALERTS);

    let rows = now(&mut browser).rows;
    let moves: Vec<(bool, bool, bool)> = rows
        .iter()
        .map(|row| (row.up, row.down, row.remove))
        .collect();

    assert_eq!(moves, vec![(false, true, true), (true, false, true)]);
}

/// TC-039
#[test]
fn tc_039_a_single_row_can_be_moved_neither_up_nor_down() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[A]), NO_ALERTS);

    let rows = now(&mut browser).rows;

    assert_eq!(
        rows.iter()
            .map(|row| (row.up, row.down))
            .collect::<Vec<_>>(),
        vec![(false, false)]
    );
}

/// TC-039
#[test]
fn tc_039_anadir_adds_empty_rows_up_to_five_and_is_then_disabled() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[]), NO_ALERTS);

    let mut seen = Vec::new();
    for _ in 0..5 {
        click(&mut browser, "add-number");
        let view = now(&mut browser);
        seen.push((view.rows.len(), view.usable("add-number")));
    }
    let last = now(&mut browser).rows.last().cloned();

    assert_eq!(
        (seen, last.map(|row| (row.name, row.number))),
        (
            vec![(1, true), (2, true), (3, true), (4, true), (5, false)],
            Some((String::new(), String::new()))
        )
    );
}

/// TC-039
#[test]
fn tc_039_quitar_subir_and_bajar_edit_the_rows_without_sending_anything() {
    let lab = Lab::new();
    let three = [A, B, ("Ejemplo C", "+34700000000")];
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&three), NO_ALERTS);

    row_button(&mut browser, 2, "Subir");
    let after_up = now(&mut browser).row_values();
    row_button(&mut browser, 0, "Bajar");
    let after_down = now(&mut browser).row_values();
    row_button(&mut browser, 1, "Quitar");
    type_into(&mut browser, 0, "name", "Editado");
    let after_remove = now(&mut browser).row_values();

    let c = ("Ejemplo C", "+34700000000");
    assert_eq!(
        (
            after_up,
            after_down,
            after_remove,
            count(&browser, "PUT", NUMBERS_PATH)
        ),
        (
            vec![pair(A), pair(c), pair(B)],
            vec![pair(c), pair(A), pair(B)],
            vec![("Editado".to_string(), c.1.to_string()), pair(B)],
            0
        )
    );
}

/// TC-039
#[test]
fn tc_039_anadir_works_with_the_keyboard() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[]), NO_ALERTS);

    browser.tab_to("add-number");
    browser.press_enter();
    browser.settle();
    browser.tab_to("add-number");
    browser.press_space();
    browser.settle();
    let rows = now(&mut browser).rows.len();
    browser.tab_to("save-numbers");
    let focus = now(&mut browser).focus;

    assert_eq!((rows, focus), (2, "save-numbers".to_string()));
}

/// TC-040
#[test]
fn tc_040_guardar_sends_the_page_order_and_shows_the_returned_e164() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[B]), NO_ALERTS);
    browser.route_method_exact(
        "PUT",
        NUMBERS_PATH,
        Rule::Json(200, numbers_answer(&[B, A])),
    );
    click(&mut browser, "add-number");
    type_into(&mut browser, 1, "name", "Ejemplo A");
    type_into(&mut browser, 1, "number", "600 000 000");

    click(&mut browser, "save-numbers");
    let view = wait(&mut browser, "the saved message", |s| {
        s.text("save-status").contains("Números guardados")
    });
    let sent: Option<Value> = browser
        .requests("PUT", NUMBERS_PATH)
        .first()
        .and_then(|seen| seen.post_data.clone())
        .and_then(|body| serde_json::from_str(&body).ok());

    assert_eq!(
        (sent, view.row_values()),
        (
            Some(json!({ "numbers": [
                { "name": "Ejemplo B", "number": "+33600000000" },
                { "name": "Ejemplo A", "number": "600 000 000" },
            ] })),
            vec![pair(B), pair(A)]
        )
    );
}

/// Saves an edited list whose `PUT` is answered with `rule`; returns the
/// save message and the rows shown after.
fn save_rejected(rule: Rule) -> (String, Vec<(String, String)>) {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[A]), NO_ALERTS);
    browser.route_method_exact("PUT", NUMBERS_PATH, rule);
    click(&mut browser, "add-number");
    type_into(&mut browser, 1, "name", "Ejemplo D");
    type_into(&mut browser, 1, "number", "+34 600 000 000");

    click(&mut browser, "save-numbers");
    let view = wait(&mut browser, "the save message", |s| {
        !s.text("save-status").is_empty()
    });
    (view.text("save-status"), view.row_values())
}

/// TC-041
#[test]
fn tc_041_a_400_shows_its_text_after_no_se_guardaron_and_keeps_the_edited_list() {
    let (message, rows) = save_rejected(Rule::Json(400, REJECTION));

    assert_eq!(
        (
            in_order(&message, &["No se guardaron los números:", "repetido"]),
            rows
        ),
        (
            true,
            vec![
                pair(A),
                ("Ejemplo D".to_string(), "+34 600 000 000".to_string())
            ]
        )
    );
}

/// TC-041
#[test]
fn tc_041_a_503_says_they_could_not_be_saved_and_keeps_the_edited_list() {
    let (message, rows) = save_rejected(Rule::Status(503));

    assert_eq!(
        (
            message.to_lowercase().contains("no se pudieron guardar"),
            rows
        ),
        (
            true,
            vec![
                pair(A),
                ("Ejemplo D".to_string(), "+34 600 000 000".to_string())
            ]
        )
    );
}

/// TC-042
#[test]
fn tc_042_the_notice_follows_the_saved_list_not_the_edited_rows() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[]), NO_ALERTS);
    let mut seen = Vec::new();
    seen.push(now(&mut browser).text("no-numbers"));
    click(&mut browser, "add-number");
    type_into(&mut browser, 0, "name", "Ejemplo A");
    type_into(&mut browser, 0, "number", "+34600000000");
    seen.push(now(&mut browser).text("no-numbers"));

    browser.route_method_exact("PUT", NUMBERS_PATH, Rule::Json(200, numbers_answer(&[A])));
    click(&mut browser, "save-numbers");
    wait(&mut browser, "the saved list", |s| {
        s.text("save-status").contains("Números guardados")
    });
    seen.push(now(&mut browser).text("no-numbers"));
    row_button(&mut browser, 0, "Quitar");
    seen.push(now(&mut browser).text("no-numbers"));

    browser.route_method_exact("PUT", NUMBERS_PATH, Rule::Json(200, numbers_answer(&[])));
    click(&mut browser, "save-numbers");
    browser.quiet();
    seen.push(now(&mut browser).text("no-numbers"));

    assert_eq!(
        seen,
        vec![
            NO_NUMBERS.to_string(),
            NO_NUMBERS.to_string(),
            String::new(),
            String::new(),
            NO_NUMBERS.to_string()
        ]
    );
}

// ---------------------------------------------------------------------------
// TC-043, TC-044: the alerts
// ---------------------------------------------------------------------------

fn st(status: &str, at: Option<i64>, reason: Option<&str>) -> Value {
    json!({ "status": status, "at": at, "reason": reason })
}

fn person(name: &str, number: &str, sms: Value, call: Value) -> Value {
    json!({ "name": name, "number": number, "sms": sms, "call": call })
}

/// TC-043
#[test]
fn tc_043_every_event_status_and_reason_has_its_text() {
    let lab = Lab::new();
    let at = |minutes: i64| Some(H10_00 + minutes * MIN);
    let alerts = json!({ "activation_id": 7, "events": [
        { "type": "ACTIVATED", "at": H10_00, "recipients": [
            person("Ejemplo A", "+34600000000", st("sent", at(5), None), st("done", at(6), None)),
            person("Ejemplo B", "+33600000000", st("pending", None, None), st("pending", None, None)),
            person("Ejemplo C", "+34700000000",
                st("failed", at(7), Some("no_service")), st("failed", at(8), Some("radio_off"))),
            person("Ejemplo D", "+34800000000",
                st("not_sent_offline", None, None), st("not_sent_offline", None, None)),
            person("Ejemplo E", "+34900000000",
                st("failed", at(9), Some("no_permission")), st("failed", at(9), Some("error"))),
        ] },
        { "type": "RENEWED", "at": H10_00 + 10 * MIN, "recipients": [] },
        { "type": "DEACTIVATED", "at": H10_00 + 20 * MIN, "recipients": [] },
        { "type": "EXPIRED", "at": H10_00 + 25 * MIN, "recipients": [] },
    ] });
    let mut browser = open_with(
        &lab,
        state_body(None),
        numbers_answer(&[]),
        leak(alerts.to_string()),
    );

    let text = now(&mut browser).text("alerts");

    assert!(
        in_order(
            &text,
            &[
                "Activado",
                "10:00",
                "Ejemplo A",
                "+34600000000",
                "enviado 10:05",
                "hecha 10:06",
                "Ejemplo B",
                "+33600000000",
                "pendiente",
                "pendiente",
                "Ejemplo C",
                "fallido: sin cobertura",
                "fallida: modo avión",
                "Ejemplo D",
                "no enviado: móvil sin datos",
                "no hecha: móvil sin datos",
                "Ejemplo E",
                "fallido: sin permiso",
                "fallida: error",
                "Renovado",
                "10:10",
                "Desactivado",
                "10:20",
                "Terminado (1 hora sin renovar)",
                "10:25",
            ]
        ),
        "{text}"
    );
}

/// TC-044
#[test]
fn tc_044_an_event_without_recipients_shows_sin_destinatarios() {
    let lab = Lab::new();
    let alerts = json!({ "activation_id": 7, "events": [
        { "type": "ACTIVATED", "at": H10_00, "recipients": [] },
    ] });
    let mut browser = open_with(
        &lab,
        state_body(Some(H11_20)),
        numbers_answer(&[]),
        leak(alerts.to_string()),
    );

    let text = now(&mut browser).text("alerts");

    assert!(
        in_order(&text, &["Activado", "Sin destinatarios"]),
        "{text}"
    );
}

/// TC-044
#[test]
fn tc_044_no_activations_shows_sin_activaciones() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[]), NO_ALERTS);

    let text = now(&mut browser).text("alerts");

    assert!(
        text.contains("Sin activaciones del modo antirrobo"),
        "{text}"
    );
}

// ---------------------------------------------------------------------------
// TC-045: the refresh
// ---------------------------------------------------------------------------

/// `(state, numbers, alerts)` requests made so far.
fn reads(browser: &Browser) -> (usize, usize, usize) {
    (
        count(browser, "GET", STATE_PATH),
        count(browser, "GET", NUMBERS_PATH),
        count(browser, "GET", ALERTS_PATH),
    )
}

/// TC-045
#[test]
fn tc_045_a_visible_tab_refreshes_state_and_alerts_every_10_s() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[]), NO_ALERTS);
    let (state, list, alerts) = reads(&browser);
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, state_body(Some(H11_20))));

    browser.advance(Duration::from_secs(10));
    let view = now(&mut browser);

    assert_eq!(
        (reads(&browser), view.text("state")),
        (
            (state + 1, list, alerts + 1),
            "Activo hasta 11:20".to_string()
        )
    );
}

/// TC-045
#[test]
fn tc_045_the_refresh_keeps_a_half_edited_row_and_its_focus() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[A]), NO_ALERTS);
    type_into(&mut browser, 0, "name", "Medio edit");

    browser.advance(Duration::from_secs(10));
    let view = now(&mut browser);

    assert_eq!(
        (view.row_values(), view.focus),
        (
            vec![("Medio edit".to_string(), A.1.to_string())],
            "name".to_string()
        )
    );
}

/// TC-045
#[test]
fn tc_045_a_hidden_tab_makes_no_request_and_asks_at_once_when_visible() {
    let lab = Lab::new();
    let mut browser = open_with(&lab, state_body(None), numbers_answer(&[]), NO_ALERTS);
    browser.set_visible(false);
    let hidden = reads(&browser);

    browser.advance(Duration::from_secs(30));
    let after_hidden = reads(&browser);
    browser.set_visible(true);
    let visible = reads(&browser);

    assert_eq!(
        (after_hidden, (visible.0 > hidden.0, visible.2 > hidden.2)),
        (hidden, (true, true))
    );
}

// ---------------------------------------------------------------------------
// TC-046, TC-047: loading and errors
// ---------------------------------------------------------------------------

/// TC-046
#[test]
fn tc_046_the_first_load_shows_a_loading_indicator() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    fake(
        &mut browser,
        state_body(None),
        numbers_answer(&[]),
        NO_ALERTS,
    );
    browser.route_method_exact("GET", STATE_PATH, Rule::Hold);

    browser.open(PAGE);
    let view = wait(&mut browser, "the loading indicator", |s| {
        s.path == PAGE && s.shown("loading")
    });

    assert!(view.shown("loading"));
}

/// Opens the page with one of the three reads failing.
fn one_failing(path: &str) -> Snap {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let alerts = json!({ "activation_id": 7, "events": [
        { "type": "ACTIVATED", "at": H10_00, "recipients": [] },
    ] });
    fake(
        &mut browser,
        state_body(Some(H11_20)),
        numbers_answer(&[A]),
        leak(alerts.to_string()),
    );
    browser.route_method_exact("GET", path, Rule::Status(500));
    open(&mut browser, PAGE);
    browser.quiet();
    wait(&mut browser, "the page after its loads", |s| {
        !s.shown("loading")
    })
}

/// TC-046
#[test]
fn tc_046_failing_numbers_say_so_while_state_and_alerts_render() {
    let view = one_failing(NUMBERS_PATH);

    assert_eq!(
        (
            view.lower("numbers-status")
                .contains("no se pudieron cargar los números"),
            view.text("state"),
            view.text("alerts").contains("Activado")
        ),
        (true, "Activo hasta 11:20".to_string(), true)
    );
}

/// TC-046
#[test]
fn tc_046_a_failing_state_says_so_while_numbers_and_alerts_render() {
    let view = one_failing(STATE_PATH);

    assert_eq!(
        (
            view.lower("state-status").contains("no se pudo"),
            view.row_values(),
            view.text("alerts").contains("Activado")
        ),
        (true, vec![pair(A)], true)
    );
}

/// TC-046
#[test]
fn tc_046_failing_alerts_say_so_while_state_and_numbers_render() {
    let view = one_failing(ALERTS_PATH);

    assert_eq!(
        (
            view.lower("alerts-status").contains("no se pudieron"),
            view.text("state"),
            view.row_values()
        ),
        (true, "Activo hasta 11:20".to_string(), vec![pair(A)])
    );
}

/// TC-046
#[test]
fn tc_046_a_failing_refresh_keeps_the_data_until_the_next_success() {
    let lab = Lab::new();
    let mut browser = open_with(
        &lab,
        state_body(Some(H11_20)),
        numbers_answer(&[]),
        NO_ALERTS,
    );

    browser.route_method_exact("GET", STATE_PATH, Rule::Status(500));
    browser.advance(Duration::from_secs(10));
    let failed = now(&mut browser);
    browser.route_method_exact("GET", STATE_PATH, Rule::Json(200, state_body(Some(H11_20))));
    browser.advance(Duration::from_secs(10));
    let recovered = now(&mut browser);

    assert_eq!(
        (
            failed.text("state"),
            failed
                .lower("refresh-status")
                .contains("no se pudo actualizar"),
            recovered.text("refresh-status")
        ),
        ("Activo hasta 11:20".to_string(), true, String::new())
    );
}

/// TC-047
#[test]
fn tc_047_an_unknown_device_says_it_does_not_exist_and_shows_nothing_else() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    for path in [STATE_PATH, NUMBERS_PATH, ALERTS_PATH] {
        browser.route_method_exact("GET", path, Rule::Status(404));
    }
    open(&mut browser, PAGE);
    let view = wait(&mut browser, "the not-found message", |s| {
        s.shown("not-found")
    });

    let others: Vec<&str> = [
        "activate",
        "renew",
        "deactivate",
        "number-list",
        "add-number",
        "save-numbers",
        "alerts",
    ]
    .into_iter()
    .filter(|id| view.shown(id))
    .collect();

    assert_eq!(
        (view.lower("not-found").contains("no existe"), others),
        (true, vec![])
    );
}

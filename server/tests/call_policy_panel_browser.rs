//! The call policy page (#135) in a real browser: loading, display of the
//! saved policy, the agenda photo and the application state, choosing
//! contacts and numbers, and saving. The server is the real binary on
//! loopback ports; the device side goes through the device listener only.
//! The browser runs in UTC so dates are literal texts.

mod browser;
mod common;

use std::future::Future;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use browser::{Browser, PAGE_DEADLINE, Rule};
use common::*;
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::TempDir;

const DEV: &str = "dev-ejemplo-1";
const DEV_2: &str = "dev-ejemplo-2";
const ANA: (&str, &str) = ("Ana Ejemplo", "+15555550101");
const LUIS: (&str, &str) = ("Luis Ejemplo", "+15555550102");
const OTRA: (&str, &str) = ("Otra Ejemplo", "+15555550101");
const FREE: &str = "+15555550199";
/// 2023-11-14 22:13:20 UTC.
const AT: i64 = 1_700_000_000_000;
const AT_TEXT: &str = "14/11/2023 22:13";

const MODE_LABELS: [&str; 3] = [
    "Sin restricción (OFF)",
    "Solo contactos de la agenda (ALL_CONTACTS)",
    "Solo números permitidos (EXPLICIT_LIST)",
];
const SAVED: &str = "La política se guardó";
const NOT_SAVED: &str = "No se guardó";

fn block<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// The real server on a temporary database with `DEV` (`FP_A`) and `DEV_2`
/// (`FP_B`) enrolled.
struct Panel {
    _dir: TempDir,
    _server: ServerProcess,
    db: PathBuf,
    device: SocketAddr,
    panel: SocketAddr,
}

impl Panel {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let db = dir.path().join("atalaya.db");
        let (device_port, panel_port) = (free_port(), free_port());
        let cli = Cli::database(&db)
            .env("ATALAYA_DEVICE_PORT", device_port.to_string())
            .env("ATALAYA_PANEL_PORT", panel_port.to_string());
        cli.enrol(DEV, NAME, FP_A);
        cli.enrol(DEV_2, NAME, FP_B);
        let server = cli.start_server();
        assert!(server.start_line.is_some(), "the server starts");
        Self {
            _dir: dir,
            _server: server,
            db,
            device: ([127, 0, 0, 1], device_port).into(),
            panel: ([127, 0, 0, 1], panel_port).into(),
        }
    }

    fn browser(&self) -> Browser {
        let mut browser = Browser::launch(self.panel.port());
        browser.set_timezone("UTC");
        browser
    }

    fn panel_get(&self, path: &str) -> (String, Vec<u8>) {
        exchange_over_tcp_blocking(self.panel, "GET", path, &[], "")
    }

    fn policy_of(&self, device: &str) -> Value {
        let (_, body) = self.panel_get(&format!("/policies/{device}/call"));
        serde_json::from_slice(&body).unwrap_or(Value::Null)
    }

    fn photo_of(&self, device: &str) -> Vec<u8> {
        self.panel_get(&format!("/contacts/{device}")).1
    }

    fn put(&self, device: &str, body: &str) {
        let (status, reply) = exchange_over_tcp_blocking(
            self.panel,
            "PUT",
            &format!("/policies/{device}/call"),
            &[("content-type", "application/json")],
            body,
        );
        assert!(
            status.contains(" 200 "),
            "the policy is saved: {status} {}",
            String::from_utf8_lossy(&reply)
        );
    }

    fn sync(&self, device: &str, fingerprint: &str, contacts: &[(&str, &str)]) {
        let (status, _) = exchange_over_tcp_blocking(
            self.device,
            "POST",
            &format!("/contacts/{device}/sync"),
            &[(HEADER, fingerprint), ("content-type", "application/json")],
            &contacts_body(contacts),
        );
        assert!(status.contains(" 200 "), "the photo is stored: {status}");
    }

    /// Fetches the commands of `device` and acks each with `status`;
    /// returns their ids.
    fn ack_all(&self, device: &str, fingerprint: &str, status: &str) -> Vec<i64> {
        let (_, body) = exchange_over_tcp_blocking(
            self.device,
            "GET",
            &format!("/commands/{device}"),
            &[(HEADER, fingerprint)],
            "",
        );
        let delivered: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let ids: Vec<i64> = delivered["commands"]
            .as_array()
            .map(|list| list.iter().filter_map(|c| c["id"].as_i64()).collect())
            .unwrap_or_default();
        for id in &ids {
            let (line, _) = exchange_over_tcp_blocking(
                self.device,
                "POST",
                &format!("/commands/{device}/ack"),
                &[(HEADER, fingerprint), ("content-type", "application/json")],
                &ack_body(*id, status),
            );
            assert!(line.contains(" 200 "), "the ack is applied: {line}");
        }
        ids
    }

    /// Saves a policy for `device`, delivers it and acks it `status` at the
    /// literal time `AT`.
    fn acked_at(&self, device: &str, fingerprint: &str, body: &str, status: &str) {
        self.put(device, body);
        let ids = self.ack_all(device, fingerprint, status);
        assert!(!ids.is_empty(), "a command is delivered");
        for id in ids {
            block(seed_acked_at(&self.db, id, AT));
        }
    }

    fn seed_synced_at(&self, device: &str, at: i64) {
        block(seed_synced_at(&self.db, device, at));
    }
}

/// Reads everything the tests check on the call policy page.
const PAGE: &str = r#"(() => {
  const byId = id => document.getElementById(id);
  const shown = el => {
    if (!el) return false;
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return !el.closest('[hidden]') && style.display !== 'none' &&
      style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
  };
  const clean = s => (s || '').replace(/\s+/g, ' ').trim();
  const text = el => shown(el) ? clean(el.textContent) : '';
  const list = byId('contacts');
  const rows = list ? [...list.querySelectorAll('input[type=checkbox]')].map(box => {
    const row = box.closest('li, tr') || box.parentElement;
    return { text: clean(row.textContent), checked: box.checked, shown: shown(box) };
  }) : [];
  const othersList = byId('others');
  const others = othersList ? [...othersList.children]
    .filter(el => shown(el) && el.querySelector('button'))
    .map(el => { const c = el.cloneNode(true); c.querySelectorAll('button').forEach(b => b.remove());
      return clean(c.textContent); }) : [];
  const modes = [...document.querySelectorAll('input[name=mode]')].map(r => ({
    value: r.value, checked: r.checked,
    label: clean(r.labels && r.labels[0] ? r.labels[0].textContent : '').replace(/`/g, ''),
  }));
  const save = byId('save');
  const back = byId('back');
  return {
    path: location.pathname,
    heading: text(document.querySelector('h1')),
    backHref: back ? back.getAttribute('href') : null,
    loadStatus: text(byId('load-status')),
    formShown: shown(byId('policy')),
    saveShown: shown(save),
    saveDisabled: save ? save.disabled : false,
    addShown: shown(byId('add')),
    numberShown: shown(byId('number')),
    modes,
    region: byId('region') ? byId('region').value : '',
    rows,
    others,
    agendaNote: text(byId('agenda-note')),
    modeNote: text(byId('mode-note')),
    message: text(byId('message')),
    applyState: text(byId('apply-state')),
    synced: text(byId('synced')),
    lastAck: text(byId('last-ack')),
  };
})()"#;

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Row {
    text: String,
    checked: bool,
    shown: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Mode {
    value: String,
    checked: bool,
    label: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Page {
    path: String,
    heading: String,
    back_href: Option<String>,
    load_status: String,
    form_shown: bool,
    save_shown: bool,
    save_disabled: bool,
    add_shown: bool,
    number_shown: bool,
    modes: Vec<Mode>,
    region: String,
    rows: Vec<Row>,
    others: Vec<String>,
    agenda_note: String,
    mode_note: String,
    message: String,
    apply_state: String,
    synced: String,
    last_ack: String,
}

impl Page {
    fn loaded(&self) -> bool {
        self.form_shown && self.save_shown && !self.apply_state.is_empty()
    }

    fn checked_mode(&self) -> Vec<String> {
        self.modes
            .iter()
            .filter(|mode| mode.checked)
            .map(|mode| mode.value.clone())
            .collect()
    }

    fn checks(&self) -> Vec<bool> {
        self.rows.iter().map(|row| row.checked).collect()
    }
}

fn page(browser: &mut Browser) -> Option<Page> {
    serde_json::from_value(browser.eval(PAGE)?).ok()
}

fn wait(browser: &mut Browser, what: &str, done: impl Fn(&Page) -> bool) -> Page {
    let deadline = std::time::Instant::now() + PAGE_DEADLINE;
    let mut last = None;
    loop {
        if let Some(view) = page(browser) {
            if done(&view) {
                return view;
            }
            last = Some(view);
        }
        if std::time::Instant::now() >= deadline {
            panic!("the page never showed {what}; last: {last:#?}");
        }
        browser.pump(Duration::from_millis(50));
    }
}

/// Opens the page of `device` and waits until the form is loaded.
fn open_loaded(browser: &mut Browser, device: &str) -> Page {
    browser.open(&format!("/call-policy/{device}"));
    wait(browser, "the loaded form", Page::loaded)
}

/// Runs `script` in the page; it must return `true`.
fn act(browser: &mut Browser, what: &str, script: &str) {
    assert_eq!(
        browser.eval(script),
        Some(Value::Bool(true)),
        "the page allows: {what}"
    );
    browser.settle();
}

fn toggle_row(browser: &mut Browser, index: usize) {
    act(
        browser,
        &format!("clicking row {index}"),
        &format!(
            "(() => {{ const b = document.querySelectorAll('#contacts input[type=checkbox]')[{index}]; \
             if (!b) return false; b.click(); return true; }})()"
        ),
    );
}

fn choose(browser: &mut Browser, mode: &str) {
    act(
        browser,
        &format!("choosing {mode}"),
        &format!(
            "(() => {{ const r = document.querySelector('input[name=mode][value=\"{mode}\"]'); \
             if (!r) return false; r.click(); return true; }})()"
        ),
    );
}

fn set_field(browser: &mut Browser, id: &str, value: &str) {
    let value = serde_json::to_string(value).unwrap();
    act(
        browser,
        &format!("typing in #{id}"),
        &format!(
            "(() => {{ const f = document.getElementById('{id}'); if (!f) return false; \
             f.value = {value}; f.dispatchEvent(new Event('input', {{ bubbles: true }})); \
             f.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()"
        ),
    );
}

fn add(browser: &mut Browser, number: &str) {
    set_field(browser, "number", number);
    browser.click("add");
    browser.settle();
}

fn remove_other(browser: &mut Browser, number: &str) {
    let number = serde_json::to_string(number).unwrap();
    act(
        browser,
        "removing an other number",
        &format!(
            "(() => {{ const items = [...document.getElementById('others').children]; \
             const item = items.find(el => {{ const c = el.cloneNode(true); \
             c.querySelectorAll('button').forEach(b => b.remove()); \
             return c.textContent.trim() === {number}; }}); \
             if (!item || !item.querySelector('button')) return false; \
             item.querySelector('button').click(); return true; }})()"
        ),
    );
}

fn save(browser: &mut Browser) {
    browser.click("save");
}

fn put_path(device: &str) -> String {
    format!("/policies/{device}/call")
}

fn puts(browser: &Browser, device: &str) -> Vec<browser::Seen> {
    browser.requests("PUT", &put_path(device))
}

fn has_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.windows(16).any(|w| {
        let digit = |i: usize| w[i].is_ascii_digit();
        digit(0)
            && digit(1)
            && w[2] == b'/'
            && digit(3)
            && digit(4)
            && w[5] == b'/'
            && (6..10).all(digit)
            && w[10] == b' '
            && digit(11)
            && digit(12)
            && w[13] == b':'
            && digit(14)
            && digit(15)
    })
}

// ---------------------------------------------------------------------------
// Navigation and loading
// ---------------------------------------------------------------------------

/// TC-034
#[test]
fn tc_034_the_map_links_to_the_page_of_its_device_and_back() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    browser.open(&format!("/map/{DEV_2}"));
    let target = format!("/call-policy/{DEV_2}");
    let link = format!(
        "(() => {{ const a = document.getElementById('call-policy'); \
         return !!a && a.getAttribute('href') === '{target}'; }})()"
    );
    let deadline = std::time::Instant::now() + PAGE_DEADLINE;
    while browser.eval(&link) != Some(Value::Bool(true)) {
        assert!(
            std::time::Instant::now() < deadline,
            "the map links to {target}"
        );
        browser.pump(Duration::from_millis(50));
    }

    browser.click("call-policy");
    let policy = wait(&mut browser, "the call policy page", |p| {
        p.path == target && p.heading.contains("Política de llamadas")
    });
    browser.click("back");
    let back = wait(&mut browser, "the map again", |p| {
        p.path == format!("/map/{DEV_2}")
    });

    assert_eq!(
        (policy.back_href, back.path),
        (Some(format!("/map/{DEV_2}")), format!("/map/{DEV_2}"))
    );
}

/// TC-036
#[test]
fn tc_036_while_loading_the_page_says_so_and_shows_no_form() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    browser.route_method_exact("GET", &format!("/contacts/{DEV}"), Rule::Hold);

    browser.open(&format!("/call-policy/{DEV}"));
    browser.wait_held(1);
    browser.settle();
    let loading = page(&mut browser).expect("the page is open");
    browser.release("/contacts/");
    let loaded = wait(&mut browser, "the loaded form", Page::loaded);

    assert_eq!(
        (
            !loading.load_status.is_empty(),
            loading.form_shown,
            loading.save_shown,
            loaded.save_shown
        ),
        (true, false, false, true),
        "{loading:#?}"
    );
}

/// TC-037
#[test]
fn tc_037_an_unknown_device_is_reported_with_no_form() {
    let panel = Panel::new();
    let mut browser = panel.browser();

    browser.open("/call-policy/nope");
    let shown = wait(&mut browser, "the unknown device message", |p| {
        p.load_status.contains("no existe")
    });

    assert_eq!(
        (
            shown.form_shown,
            shown.save_shown,
            shown.apply_state.as_str()
        ),
        (false, false, "")
    );
}

/// TC-038
#[test]
fn tc_038_a_failed_read_shows_an_error_and_no_form() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    let reads = [
        format!("/policies/{DEV}/call"),
        format!("/contacts/{DEV}"),
        format!("/policies/{DEV}/call-state"),
    ];
    let mut wrong = Vec::new();
    let cases: Vec<(String, Rule)> = reads
        .iter()
        .map(|path| (path.clone(), Rule::Status(503)))
        .chain([(reads[0].clone(), Rule::Fail)])
        .collect();

    for (path, rule) in cases {
        browser.clear_exact_routes();
        browser.route_method_exact("GET", &path, rule);
        browser.open(&format!("/call-policy/{DEV}"));
        browser.quiet();
        browser.settle();
        let shown = page(&mut browser).expect("the page is open");
        let error = !shown.load_status.is_empty()
            && !shown.load_status.contains("Cargando")
            && !shown.load_status.contains("no existe");
        if !error || shown.form_shown || shown.save_shown {
            wrong.push((path, rule, shown));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

// ---------------------------------------------------------------------------
// Display
// ---------------------------------------------------------------------------

/// TC-039
#[test]
fn tc_039_the_saved_mode_and_region_are_shown() {
    let panel = Panel::new();
    panel.put(DEV, &policy("EXPLICIT_LIST", &[], "PT"));
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);

    let labels: Vec<String> = shown.modes.iter().map(|m| m.label.clone()).collect();
    assert_eq!(
        (labels, shown.checked_mode(), shown.region),
        (
            MODE_LABELS.map(String::from).to_vec(),
            vec!["EXPLICIT_LIST".to_string()],
            "PT".to_string()
        )
    );
}

/// TC-039
#[test]
fn tc_039_the_default_policy_is_off_and_es_and_modes_exclude_each_other() {
    let panel = Panel::new();
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);
    choose(&mut browser, "ALL_CONTACTS");
    let after = page(&mut browser).unwrap();

    assert_eq!(
        (shown.checked_mode(), shown.region, after.checked_mode()),
        (
            vec!["OFF".to_string()],
            "ES".to_string(),
            vec!["ALL_CONTACTS".to_string()]
        )
    );
}

/// TC-040
#[test]
fn tc_040_every_contact_is_a_row_checked_by_its_number() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS, OTRA]);
    panel.put(DEV, &policy("EXPLICIT_LIST", &[ANA.1], "ES"));
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);

    let in_order = shown.rows.len() == 3
        && [ANA, LUIS, OTRA]
            .iter()
            .zip(&shown.rows)
            .all(|((name, number), row)| row.text.contains(name) && row.text.contains(number));
    assert_eq!(
        (in_order, shown.checks()),
        (true, vec![true, false, true]),
        "{:#?}",
        shown.rows
    );
}

/// TC-040
#[test]
fn tc_040_nothing_is_checked_with_the_default_policy() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS, OTRA]);
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);

    assert_eq!(shown.checks(), vec![false, false, false]);
}

/// TC-041
#[test]
fn tc_041_allowed_numbers_outside_the_photo_are_listed_apart() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    panel.put(DEV, &policy("EXPLICIT_LIST", &[ANA.1, FREE], "ES"));
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);

    assert_eq!(shown.others, vec![FREE.to_string()]);
}

/// TC-041
#[test]
fn tc_041_no_other_numbers_when_every_allowed_number_is_in_the_photo() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    panel.put(DEV, &policy("EXPLICIT_LIST", &[ANA.1, LUIS.1], "ES"));
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);

    assert_eq!(shown.others, Vec::<String>::new());
}

/// TC-042
#[test]
fn tc_042_never_synced_and_empty_agenda_have_different_notes() {
    let panel = Panel::new();
    panel.sync(DEV_2, FP_B, &[]);
    let mut browser = panel.browser();

    let never = open_loaded(&mut browser, DEV);
    let empty = open_loaded(&mut browser, DEV_2);

    assert!(
        !never.agenda_note.is_empty()
            && !empty.agenda_note.is_empty()
            && never.agenda_note != empty.agenda_note
            && never.add_shown
            && empty.add_shown,
        "{never:#?} {empty:#?}"
    );
}

/// TC-043
#[test]
fn tc_043_each_application_state_has_its_text() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    let mut shown = Vec::new();

    shown.push(open_loaded(&mut browser, DEV).apply_state);
    panel.put(DEV, &policy("ALL_CONTACTS", &[], "ES"));
    shown.push(open_loaded(&mut browser, DEV).apply_state);
    panel.ack_all(DEV, FP_A, "ok");
    shown.push(open_loaded(&mut browser, DEV).apply_state);
    panel.put(DEV_2, &policy("ALL_CONTACTS", &[], "ES"));
    panel.ack_all(DEV_2, FP_B, "error");
    shown.push(open_loaded(&mut browser, DEV_2).apply_state);

    let expected = [
        "Sin cambios enviados",
        "Pendiente",
        "Aplicada",
        "Error al aplicar",
    ];
    let matches: Vec<bool> = shown
        .iter()
        .zip(expected)
        .map(|(text, want)| text.contains(want))
        .collect();
    assert_eq!(matches, vec![true; 4], "{shown:?}");
}

/// TC-044
#[test]
fn tc_044_the_last_sync_shows_local_date_and_count() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    panel.seed_synced_at(DEV, AT);
    panel.sync(DEV_2, FP_B, &[]);
    panel.seed_synced_at(DEV_2, AT);
    let mut browser = panel.browser();

    let two = open_loaded(&mut browser, DEV).synced;
    let zero = open_loaded(&mut browser, DEV_2).synced;

    assert!(
        two.contains(AT_TEXT)
            && two.contains("2 contactos")
            && zero.contains(AT_TEXT)
            && zero.contains("0 contactos"),
        "{two:?} {zero:?}"
    );
}

/// TC-044
#[test]
fn tc_044_a_device_that_never_synced_shows_never() {
    let panel = Panel::new();
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);

    assert!(shown.synced.contains("Nunca"), "{:?}", shown.synced);
}

/// TC-045
#[test]
fn tc_045_the_last_ack_shows_result_and_local_date() {
    let panel = Panel::new();
    panel.acked_at(DEV, FP_A, &policy("ALL_CONTACTS", &[], "ES"), "ok");
    panel.acked_at(DEV_2, FP_B, &policy("ALL_CONTACTS", &[], "ES"), "error");
    let mut browser = panel.browser();

    let ok = open_loaded(&mut browser, DEV).last_ack;
    let error = open_loaded(&mut browser, DEV_2).last_ack;

    assert!(
        ok.contains("Correcto")
            && ok.contains(AT_TEXT)
            && error.contains("Error")
            && !error.contains("Correcto")
            && error.contains(AT_TEXT),
        "{ok:?} {error:?}"
    );
}

/// TC-045
#[test]
fn tc_045_no_ack_shows_none() {
    let panel = Panel::new();
    let mut browser = panel.browser();

    let shown = open_loaded(&mut browser, DEV);

    assert!(shown.last_ack.contains("Ninguno"), "{:?}", shown.last_ack);
}

/// TC-046
#[test]
fn tc_046_the_page_updates_only_when_reloaded() {
    let panel = Panel::new();
    panel.put(DEV, &policy("ALL_CONTACTS", &[], "ES"));
    let mut browser = panel.browser();
    let before = open_loaded(&mut browser, DEV);

    panel.ack_all(DEV, FP_A, "ok");
    browser.pump(Duration::from_secs(2));
    let waited = page(&mut browser).unwrap();
    browser.reload();
    let reloaded = wait(&mut browser, "the applied state", |p| {
        p.loaded() && p.apply_state.contains("Aplicada")
    });

    assert!(
        before.apply_state.contains("Pendiente")
            && before.last_ack.contains("Ninguno")
            && waited.apply_state == before.apply_state
            && waited.last_ack == before.last_ack
            && reloaded.last_ack.contains("Correcto"),
        "{before:#?} {waited:#?} {reloaded:#?}"
    );
}

// ---------------------------------------------------------------------------
// Choosing contacts and numbers
// ---------------------------------------------------------------------------

/// TC-047
#[test]
fn tc_047_rows_with_the_same_number_are_checked_and_unchecked_together() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS, OTRA]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    toggle_row(&mut browser, 0);
    let checked = page(&mut browser).unwrap().checks();
    toggle_row(&mut browser, 2);
    let unchecked = page(&mut browser).unwrap().checks();

    assert_eq!(
        (checked, unchecked),
        (vec![true, false, true], vec![false, false, false])
    );
}

/// TC-048
#[test]
fn tc_048_a_free_number_goes_to_others_and_a_photo_number_checks_its_row() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    add(&mut browser, FREE);
    let first = page(&mut browser).unwrap();
    add(&mut browser, LUIS.1);
    let second = page(&mut browser).unwrap();

    assert_eq!(
        (first.others, second.others.clone(), second.checks()),
        (
            vec![FREE.to_string()],
            vec![FREE.to_string()],
            vec![false, true]
        )
    );
}

/// TC-049
#[test]
fn tc_049_an_allowed_number_is_never_added_twice() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    toggle_row(&mut browser, 0);
    add(&mut browser, FREE);
    add(&mut browser, FREE);
    add(&mut browser, ANA.1);
    let shown = page(&mut browser).unwrap();
    choose(&mut browser, "EXPLICIT_LIST");
    save(&mut browser);
    wait(&mut browser, "the saved message", |p| {
        p.message.contains(SAVED)
    });

    let sent = puts(&browser, DEV)
        .first()
        .and_then(|seen| seen.post_data.clone())
        .map(|body| json(&body)["allowed_numbers"].clone());
    assert_eq!(
        (shown.others, sent),
        (vec![FREE.to_string()], Some(json!([ANA.1, FREE])))
    );
}

/// TC-050
#[test]
fn tc_050_numbers_that_are_not_e164_are_refused_with_a_message() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);
    let mut wrong = Vec::new();

    for input in [
        "600 000 000",
        "+0123",
        "",
        "+1",
        "+1555555501011111",
        "15555550101",
    ] {
        add(&mut browser, input);
        let shown = page(&mut browser).unwrap();
        if !shown.others.is_empty() || shown.checks() != [false, false] || shown.message.is_empty()
        {
            wrong.push((input, shown));
        }
    }
    let refused = page(&mut browser).unwrap().message;
    add(&mut browser, FREE);
    let accepted = page(&mut browser).unwrap();

    assert!(
        wrong.is_empty() && accepted.message != refused && accepted.others == [FREE],
        "{wrong:#?} {accepted:#?}"
    );
}

/// TC-051
#[test]
fn tc_051_the_shortest_and_longest_e164_numbers_are_accepted() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    add(&mut browser, "+12");
    add(&mut browser, "+123456789012345");

    assert_eq!(
        page(&mut browser).unwrap().others,
        vec!["+12".to_string(), "+123456789012345".to_string()]
    );
}

fn numbers(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("+1555{i:07}")).collect()
}

fn with_numbers(numbers: &[String]) -> String {
    json!({"mode":"EXPLICIT_LIST","allowed_numbers":numbers,"default_region":"ES"}).to_string()
}

/// TC-052
#[test]
fn tc_052_no_number_is_added_beyond_1000() {
    let panel = Panel::new();
    panel.put(DEV, &with_numbers(&numbers(1000)));
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    add(&mut browser, FREE);
    let shown = page(&mut browser).unwrap();

    assert_eq!(
        (
            shown.others.len(),
            shown.others.contains(&FREE.to_string()),
            shown.message.is_empty()
        ),
        (1000, false, false)
    );
}

/// TC-052
#[test]
fn tc_052_with_999_one_more_is_added_and_the_next_is_refused() {
    let panel = Panel::new();
    panel.put(DEV, &with_numbers(&numbers(999)));
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    add(&mut browser, FREE);
    let thousand = page(&mut browser).unwrap();
    add(&mut browser, "+15555550198");
    let refused = page(&mut browser).unwrap();

    assert_eq!(
        (
            thousand.others.len(),
            thousand.others.contains(&FREE.to_string()),
            refused.others.len(),
            refused.message.is_empty()
        ),
        (1000, true, 1000, false)
    );
}

/// TC-053
#[test]
fn tc_053_an_other_number_is_removed_with_its_button() {
    let panel = Panel::new();
    panel.put(DEV, &policy("EXPLICIT_LIST", &[FREE, "+15555550198"], "ES"));
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    remove_other(&mut browser, FREE);
    let one = page(&mut browser).unwrap().others;
    remove_other(&mut browser, "+15555550198");
    let none = page(&mut browser).unwrap().others;

    assert_eq!(
        (one, none),
        (vec!["+15555550198".to_string()], Vec::<String>::new())
    );
}

/// TC-054
#[test]
fn tc_054_the_note_shows_outside_explicit_list_and_checks_survive() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    let off = open_loaded(&mut browser, DEV);
    toggle_row(&mut browser, 0);

    choose(&mut browser, "ALL_CONTACTS");
    let all = page(&mut browser).unwrap();
    choose(&mut browser, "EXPLICIT_LIST");
    let explicit = page(&mut browser).unwrap();
    choose(&mut browser, "OFF");
    let back = page(&mut browser).unwrap();

    assert!(
        !off.mode_note.is_empty()
            && off.add_shown
            && off.number_shown
            && off.rows.iter().all(|row| row.shown)
            && !all.mode_note.is_empty()
            && explicit.mode_note.is_empty()
            && !back.mode_note.is_empty()
            && back.checks() == [true, false],
        "{off:#?} {all:#?} {explicit:#?} {back:#?}"
    );
}

/// The controls of the page that are not one of the allowed ones.
const UNEXPECTED_CONTROLS: &str = r#"(() => {
  const allowed = el =>
    (el.matches('input[type=radio][name=mode]')) ||
    el.id === 'region' || el.id === 'number' || el.id === 'add' || el.id === 'save' ||
    (el.matches('input[type=checkbox]') && el.closest('#contacts')) ||
    (el.matches('button') && el.closest('#others'));
  return [...document.querySelectorAll('input, textarea, select, button, [contenteditable=""], [contenteditable=true]')]
    .filter(el => !allowed(el))
    .map(el => el.outerHTML.slice(0, 120));
})()"#;

/// TC-055
#[test]
fn tc_055_the_page_has_no_control_to_edit_contacts() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    let unexpected = browser.eval(UNEXPECTED_CONTROLS);

    assert_eq!(unexpected, Some(json!([])));
}

/// TC-055
#[test]
fn tc_055_using_the_page_never_changes_the_photo() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    panel.put(DEV, &policy("EXPLICIT_LIST", &["+15555550198"], "ES"));
    let before = panel.photo_of(DEV);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    toggle_row(&mut browser, 0);
    add(&mut browser, FREE);
    remove_other(&mut browser, "+15555550198");
    save(&mut browser);
    wait(&mut browser, "the saved message", |p| {
        p.message.contains(SAVED)
    });

    let writes: Vec<(String, String)> = browser
        .seen
        .iter()
        .filter(|seen| seen.method != "GET")
        .map(|seen| {
            (
                seen.method.clone(),
                browser::host_and_path(&seen.url).1.to_string(),
            )
        })
        .collect();
    assert_eq!(
        (writes, panel.photo_of(DEV)),
        (vec![("PUT".to_string(), put_path(DEV))], before)
    );
}

// ---------------------------------------------------------------------------
// Saving
// ---------------------------------------------------------------------------

/// TC-056
#[test]
fn tc_056_saving_sends_the_page_policy_and_the_server_keeps_it() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    toggle_row(&mut browser, 0);
    add(&mut browser, FREE);
    choose(&mut browser, "EXPLICIT_LIST");
    save(&mut browser);
    let shown = wait(&mut browser, "the saved message", |p| {
        p.message.contains(SAVED)
    });

    let expected =
        json!({"mode":"EXPLICIT_LIST","allowed_numbers":[ANA.1, FREE],"default_region":"ES"});
    let sent: Vec<Value> = puts(&browser, DEV)
        .iter()
        .map(|seen| json(seen.post_data.as_deref().unwrap_or("null")))
        .collect();
    assert_eq!(
        (
            shown.message.contains(NOT_SAVED),
            sent,
            panel.policy_of(DEV)
        ),
        (false, vec![expected.clone()], expected)
    );
}

/// TC-057
#[test]
fn tc_057_changes_are_not_sent_until_saved() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    choose(&mut browser, "EXPLICIT_LIST");
    toggle_row(&mut browser, 1);
    set_field(&mut browser, "region", "PT");
    browser.pump(Duration::from_secs(1));

    assert_eq!(
        (puts(&browser, DEV).len(), panel.policy_of(DEV)),
        (
            0,
            json(r#"{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}"#)
        )
    );
}

/// TC-058
#[test]
fn tc_058_after_saving_the_state_is_read_again() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);
    toggle_row(&mut browser, 0);
    choose(&mut browser, "EXPLICIT_LIST");

    save(&mut browser);
    let saved = wait(&mut browser, "the pending state", |p| {
        p.message.contains(SAVED) && p.apply_state.contains("Pendiente")
    });
    let put_at = puts(&browser, DEV).first().map(|seen| seen.at);
    let state_after_put = browser
        .requests("GET", &format!("/policies/{DEV}/call-state"))
        .iter()
        .any(|seen| put_at.is_some_and(|at| seen.at > at));
    panel.ack_all(DEV, FP_A, "ok");
    browser.reload();
    let reloaded = wait(&mut browser, "the applied state", |p| {
        p.loaded() && p.apply_state.contains("Aplicada")
    });

    assert!(
        state_after_put
            && saved.last_ack.contains("Ninguno")
            && saved.checked_mode() == ["EXPLICIT_LIST"]
            && saved.checks() == [true, false]
            && reloaded.last_ack.contains("Correcto")
            && has_date(&reloaded.last_ack),
        "{saved:#?} {reloaded:#?}"
    );
}

/// TC-059
#[test]
fn tc_059_a_new_save_is_pending_and_keeps_the_previous_ack() {
    let panel = Panel::new();
    panel.acked_at(DEV, FP_A, &policy("EXPLICIT_LIST", &[ANA.1], "ES"), "ok");
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    choose(&mut browser, "ALL_CONTACTS");
    save(&mut browser);
    let shown = wait(&mut browser, "the pending state", |p| {
        p.message.contains(SAVED) && p.apply_state.contains("Pendiente")
    });

    assert!(
        shown.last_ack.contains("Correcto") && shown.last_ack.contains(AT_TEXT),
        "{shown:#?}"
    );
}

/// TC-060
#[test]
fn tc_060_saving_the_same_policy_keeps_state_and_ack() {
    let panel = Panel::new();
    panel.acked_at(DEV, FP_A, &policy("EXPLICIT_LIST", &[ANA.1], "ES"), "ok");
    let mut browser = panel.browser();
    let before = open_loaded(&mut browser, DEV);

    save(&mut browser);
    let first = wait(&mut browser, "the saved message", |p| {
        p.message.contains(SAVED)
    });
    save(&mut browser);
    browser.quiet();
    let second = page(&mut browser).unwrap();

    assert_eq!(
        (
            (first.apply_state, first.last_ack),
            (second.apply_state.clone(), second.last_ack.clone()),
            second.message.contains(SAVED)
        ),
        (
            (before.apply_state.clone(), before.last_ack.clone()),
            (before.apply_state, before.last_ack),
            true
        )
    );
}

/// TC-061
#[test]
fn tc_061_an_invalid_region_is_not_sent() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);
    let mut wrong = Vec::new();

    for region in ["es", "ESP", "E1", "", " ES", "Es"] {
        set_field(&mut browser, "region", region);
        save(&mut browser);
        browser.quiet();
        let shown = page(&mut browser).unwrap();
        if !puts(&browser, DEV).is_empty() || shown.message.is_empty() || shown.region != region {
            wrong.push((region, shown));
        }
    }
    let unchanged = panel.policy_of(DEV);
    set_field(&mut browser, "region", "PT");
    save(&mut browser);
    wait(&mut browser, "the saved message", |p| {
        p.message.contains(SAVED)
    });

    assert!(
        wrong.is_empty()
            && unchanged == json(r#"{"mode":"OFF","allowed_numbers":[],"default_region":"ES"}"#)
            && puts(&browser, DEV).len() == 1
            && panel.policy_of(DEV)["default_region"] == "PT",
        "{wrong:#?}"
    );
}

/// TC-062
#[test]
fn tc_062_a_failed_save_says_so_and_keeps_the_form() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    let mut wrong = Vec::new();

    for rule in [Rule::Status(400), Rule::Status(503), Rule::Fail] {
        browser.clear_exact_routes();
        open_loaded(&mut browser, DEV);
        browser.route_method_exact("PUT", &put_path(DEV), rule);
        choose(&mut browser, "EXPLICIT_LIST");
        toggle_row(&mut browser, 0);
        add(&mut browser, FREE);
        set_field(&mut browser, "region", "PT");

        save(&mut browser);
        let shown = wait(&mut browser, "the not saved message", |p| {
            p.message.contains(NOT_SAVED)
        });
        let kept = shown.checked_mode() == ["EXPLICIT_LIST"]
            && shown.checks() == [true, false]
            && shown.others == [FREE]
            && shown.region == "PT"
            && !shown.message.contains("La política se guardó");
        if !kept {
            wrong.push((rule, shown));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-063
#[test]
fn tc_063_save_cannot_be_pressed_again_while_saving() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);
    choose(&mut browser, "ALL_CONTACTS");
    browser.route_method_exact("PUT", &put_path(DEV), Rule::Hold);

    save(&mut browser);
    browser.wait_held(1);
    browser.settle();
    let saving = page(&mut browser).unwrap();
    save(&mut browser);
    browser.settle();
    let presses = puts(&browser, DEV).len();
    browser.release(&put_path(DEV));
    let done = wait(&mut browser, "the button enabled again", |p| {
        !p.save_disabled && p.message.contains(SAVED)
    });
    browser.route_method_exact("PUT", &put_path(DEV), Rule::Status(503));
    save(&mut browser);
    let after_error = wait(&mut browser, "the not saved message", |p| {
        p.message.contains(NOT_SAVED)
    });

    assert_eq!(
        (
            saving.save_disabled,
            presses,
            done.save_disabled,
            after_error.save_disabled
        ),
        (true, 1, false, false)
    );
}

// ---------------------------------------------------------------------------
// Flows
// ---------------------------------------------------------------------------

/// TC-065
#[test]
fn tc_065_from_the_map_to_an_applied_policy() {
    let panel = Panel::new();
    panel.sync(DEV, FP_A, &[ANA, LUIS]);
    let mut browser = panel.browser();
    browser.open(&format!("/map/{DEV}"));
    let link = format!(
        "(() => {{ const a = document.getElementById('call-policy'); \
         return !!a && a.getAttribute('href') === '/call-policy/{DEV}'; }})()"
    );
    let deadline = std::time::Instant::now() + PAGE_DEADLINE;
    while browser.eval(&link) != Some(Value::Bool(true)) {
        assert!(std::time::Instant::now() < deadline, "the map has the link");
        browser.pump(Duration::from_millis(50));
    }

    browser.click("call-policy");
    let first = wait(&mut browser, "the loaded form", Page::loaded);
    choose(&mut browser, "EXPLICIT_LIST");
    toggle_row(&mut browser, 0);
    add(&mut browser, FREE);
    save(&mut browser);
    let saved = wait(&mut browser, "the pending state", |p| {
        p.message.contains(SAVED) && p.apply_state.contains("Pendiente")
    });
    panel.ack_all(DEV, FP_A, "ok");
    browser.reload();
    let applied = wait(&mut browser, "the applied state", |p| {
        p.loaded() && p.apply_state.contains("Aplicada")
    });

    assert!(
        first.checked_mode() == ["OFF"]
            && first.region == "ES"
            && first.checks() == [false, false]
            && first.apply_state.contains("Sin cambios enviados")
            && first.synced.contains("2 contactos")
            && first.last_ack.contains("Ninguno")
            && saved.others == [FREE]
            && applied.last_ack.contains("Correcto"),
        "{first:#?} {saved:#?} {applied:#?}"
    );
}

/// TC-067
#[test]
fn tc_067_a_device_without_agenda_can_allow_free_numbers() {
    let panel = Panel::new();
    let mut browser = panel.browser();
    open_loaded(&mut browser, DEV);

    add(&mut browser, FREE);
    choose(&mut browser, "EXPLICIT_LIST");
    save(&mut browser);
    let shown = wait(&mut browser, "the saved message", |p| {
        p.message.contains(SAVED)
    });

    assert_eq!(
        (
            shown.synced.contains("Nunca"),
            panel.policy_of(DEV)["allowed_numbers"].clone()
        ),
        (true, json!([FREE]))
    );
}

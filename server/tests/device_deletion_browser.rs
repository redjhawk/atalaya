//! The **Suprimir** action of the list page in a real browser (#117):
//! TC-018 (map page), TC-021 … TC-027, TC-039 and TC-040. The server is the
//! real binary, which reads the system clock, so ages are seeded from the
//! wall clock. `window.confirm` is replaced by the test (the dialog is a
//! browser boundary) and records its text.

mod browser;
mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use browser::{Browser, NOW_MS, Rule};
use common::*;
use serde_json::{Value, json};
use tempfile::TempDir;

const ERROR_TEXT: &str = "No se ha podido suprimir el device.";
const UNKNOWN_TEXT: &str = "El device no existe.";

/// The real server on a temporary database with `devices` enrolled as
/// `(id, name, fingerprint, last contact ms before now)`; `None` keeps the
/// device never seen.
struct Panel {
    _dir: TempDir,
    _server: ServerProcess,
    database: PathBuf,
    device_port: u16,
    panel_port: u16,
}

impl Panel {
    fn new(devices: &[(&str, &str, &str, Option<i64>)]) -> Self {
        let dir = TempDir::new().unwrap();
        let database = dir.path().join("atalaya.db");
        let (device_port, panel_port) = (free_port(), free_port());
        let cli = Cli::database(&database)
            .env("ATALAYA_DEVICE_PORT", device_port.to_string())
            .env("ATALAYA_PANEL_PORT", panel_port.to_string());
        for (id, name, fingerprint, _) in devices {
            cli.enrol(id, name, fingerprint);
        }
        let now = now_ms();
        let contacts: Vec<(String, i64)> = devices
            .iter()
            .filter_map(|(id, _, _, ago)| ago.map(|ago| (id.to_string(), now - ago)))
            .collect();
        // Without devices the CLI has not created the file yet.
        block_on(async {
            if contacts.is_empty() {
                return;
            }
            let options = sqlx::sqlite::SqliteConnectOptions::new().filename(&database);
            let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
            for (id, ms) in &contacts {
                sqlx::query("UPDATE devices SET last_contact = ? WHERE id = ?")
                    .bind(ms)
                    .bind(id)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            pool.close().await;
        });
        let server = cli.start_server();
        assert!(server.start_line.is_some(), "the server starts");
        Self {
            _dir: dir,
            _server: server,
            database,
            device_port,
            panel_port,
        }
    }

    /// The rows of `id` in every table, read from the database file.
    fn rows_of(&self, id: &str) -> Vec<(String, Vec<String>)> {
        block_on(rows_of_file(&self.database, id))
            .into_iter()
            .collect()
    }

    /// The device listener of the server process.
    fn device_addr(&self) -> std::net::SocketAddr {
        std::net::SocketAddr::from(([127, 0, 0, 1], self.device_port))
    }
}

fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// Evaluates `expression` until it gives something other than `null` or
/// `false`, or fails after the page deadline.
fn wait_for(browser: &mut Browser, what: &str, expression: &str) -> Value {
    let until = Instant::now() + browser::PAGE_DEADLINE;
    loop {
        match browser.eval(expression) {
            Some(Value::Null | Value::Bool(false)) | None => {}
            Some(value) => return value,
        }
        assert!(Instant::now() < until, "timed out waiting for {what}");
        browser.pump(Duration::from_millis(50));
    }
}

/// The list as shown, once loaded: its state, the deletion error message
/// and, per entry, its id and its **Suprimir** control.
const LIST: &str = r#"(() => {
  const status = document.getElementById('list-status');
  if (!status || status.dataset.state === 'loading') return null;
  const error = document.getElementById('delete-error');
  const shown = el => {
    if (!el) return false;
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return !el.closest('[hidden]') && style.display !== 'none' &&
      style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
  };
  return {
    state: status.dataset.state,
    error: shown(error) ? error.textContent.trim() : '',
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: innerWidth,
    entries: [...document.querySelectorAll('#devices .device')].map((li) => {
      const button = [...li.querySelectorAll('button')]
        .find((b) => b.textContent.trim() === 'Suprimir');
      const r = button ? button.getBoundingClientRect() : null;
      return {
        id: li.querySelector('.id').textContent,
        delete: !!button && shown(button),
        disabled: button ? button.disabled : false,
        inView: !!r && r.left >= -0.5 && r.right <= innerWidth + 0.5,
      };
    }),
  };
})()"#;

/// The confirmation replaced: it records each text and answers `answer`.
fn stub_confirm(browser: &mut Browser, answer: bool) {
    let script = format!(
        "(() => {{ window.__confirms = []; window.confirm = (text) => \
         {{ window.__confirms.push(String(text)); return {answer}; }}; return true; }})()"
    );
    assert_eq!(browser.eval(&script), Some(Value::Bool(true)));
}

/// The texts the confirmation was asked with.
fn confirms(browser: &mut Browser) -> Vec<String> {
    browser
        .eval("window.__confirms || []")
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

/// Clicks the **Suprimir** control of the entry of `id`.
fn press_delete(browser: &mut Browser, id: &str) {
    let script = format!(
        "(() => {{ const li = [...document.querySelectorAll('#devices .device')]\
         .find((li) => li.querySelector('.id').textContent === {id}); if (!li) return false; \
         const b = [...li.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Suprimir'); \
         if (!b) return false; b.click(); return true; }})()",
        id = json!(id)
    );
    assert_eq!(
        browser.eval(&script),
        Some(Value::Bool(true)),
        "the entry {id} has a Suprimir control"
    );
}

/// Gives the **Suprimir** control of `id` the element id `del-<n>`, so that
/// the keyboard helpers can find it; `false` when it has none.
fn mark_delete(browser: &mut Browser, id: &str, mark: &str) -> bool {
    let script = format!(
        "(() => {{ const li = [...document.querySelectorAll('#devices .device')]\
         .find((li) => li.querySelector('.id').textContent === {id}); if (!li) return false; \
         const b = [...li.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Suprimir'); \
         if (!b) return false; b.id = '{mark}'; return true; }})()",
        id = json!(id)
    );
    browser.eval(&script) == Some(Value::Bool(true))
}

fn entries(list: &Value) -> Vec<(String, bool)> {
    list["entries"]
        .as_array()
        .map(|entries| {
            entries
                .iter()
                .map(|e| {
                    (
                        e["id"].as_str().unwrap_or_default().to_string(),
                        e["delete"].as_bool().unwrap_or_default(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Opens the list and waits for it.
fn open_list(browser: &mut Browser) -> Value {
    browser.open("/");
    wait_for(browser, "the list", LIST)
}

/// Waits until `GET /devices` has been requested `count` times and the list
/// has loaded again.
fn wait_reloads(browser: &mut Browser, count: usize) -> Value {
    let until = Instant::now() + browser::PAGE_DEADLINE;
    while browser.requests("GET", "/devices").len() < count {
        assert!(Instant::now() < until, "the list was never requested again");
        browser.pump(Duration::from_millis(50));
    }
    browser.settle();
    wait_for(browser, "the list", LIST)
}

const OLD: Option<i64> = Some(8 * D);

// ---------------------------------------------------------------------------
// TC-021: Suprimir only for deletable devices
// ---------------------------------------------------------------------------

/// `dev-a` seen 8 days ago, `dev-b` 6 days ago, `dev-c` one minute short of
/// 7 days (the wall clock cannot be held at exactly 7 days).
fn given_three() -> Panel {
    Panel::new(&[
        ("dev-a", "Alfa", FP_A, OLD),
        ("dev-b", "Beta", FP_B, Some(6 * D)),
        ("dev-c", "Gamma", FP_C, Some(WEEK - M)),
    ])
}

/// TC-021
#[test]
fn tc_021_only_the_deletable_device_has_suprimir() {
    let panel = given_three();
    let mut browser = Browser::launch(panel.panel_port);

    let list = open_list(&mut browser);

    assert_eq!(
        entries(&list),
        [
            ("dev-a".to_string(), true),
            ("dev-b".to_string(), false),
            ("dev-c".to_string(), false)
        ],
        "{list}"
    );
}

/// TC-021
#[test]
fn tc_021_suprimir_is_reachable_and_activated_with_tab_and_enter() {
    let panel = given_three();
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, false);
    assert!(mark_delete(&mut browser, "dev-a", "del-a"));

    browser.press_with_keyboard("del-a");
    browser.settle();

    assert_eq!(confirms(&mut browser).len(), 1);
}

/// TC-021
#[test]
fn tc_021_suprimir_is_not_cut_off_at_360_px() {
    let panel = given_three();
    let mut browser = Browser::launch(panel.panel_port);
    browser.viewport(360, 640);

    let list = open_list(&mut browser);

    let fits = list["entries"][0]["inView"] == true
        && list["scrollWidth"].as_f64() <= list["innerWidth"].as_f64();
    assert!(fits, "{list}");
}

/// TC-021
#[test]
fn tc_021_an_empty_list_shows_no_suprimir() {
    let panel = Panel::new(&[]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);

    let buttons = browser.eval(
        "[...document.querySelectorAll('button')].filter((b) => b.textContent.trim() === 'Suprimir').length",
    );

    assert_eq!(buttons, Some(json!(0)));
}

// ---------------------------------------------------------------------------
// TC-022, TC-023: confirmation and cancel
// ---------------------------------------------------------------------------

const TRICKY_NAME: &str = "Móvil <b>B</b>";

/// TC-022
#[test]
fn tc_022_the_confirmation_names_the_device_as_text() {
    let panel = Panel::new(&[("dev-a", TRICKY_NAME, FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, false);

    press_delete(&mut browser, "dev-a");
    browser.settle();

    let texts = confirms(&mut browser);
    assert!(
        texts.len() == 1 && texts[0].contains(TRICKY_NAME),
        "{texts:?}"
    );
}

/// TC-022
#[test]
fn tc_022_the_confirmation_warns_of_the_loss_and_of_cloudflare() {
    let panel = Panel::new(&[("dev-a", TRICKY_NAME, FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, false);

    press_delete(&mut browser, "dev-a");
    browser.settle();

    let text = confirms(&mut browser).join("\n").to_lowercase();
    let missing: Vec<&str> = ["datos", "deshacer", "cloudflare", "certificado"]
        .into_iter()
        .filter(|word| !text.contains(word))
        .collect();
    assert_eq!(missing, Vec::<&str>::new(), "{text}");
}

/// TC-022
#[test]
fn tc_022_pressing_suprimir_sends_nothing_before_the_answer() {
    let panel = Panel::new(&[("dev-a", TRICKY_NAME, FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    let before = open_list(&mut browser);
    stub_confirm(&mut browser, false);

    press_delete(&mut browser, "dev-a");
    browser.settle();

    let after = wait_for(&mut browser, "the list", LIST);
    assert_eq!(
        (browser.requests_to("/devices/"), entries(&after)),
        (0, entries(&before))
    );
}

/// TC-023
#[test]
fn tc_023_cancelling_twice_sends_nothing_and_keeps_the_entry() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, false);

    press_delete(&mut browser, "dev-a");
    browser.settle();
    press_delete(&mut browser, "dev-a");
    browser.settle();

    let list = wait_for(&mut browser, "the list", LIST);
    assert_eq!(
        (browser.requests_to("/devices/"), entries(&list)),
        (0, vec![("dev-a".to_string(), true)])
    );
}

// ---------------------------------------------------------------------------
// TC-024: disabled while waiting
// ---------------------------------------------------------------------------

/// TC-024
#[test]
fn tc_024_the_action_is_disabled_and_sends_once_while_waiting() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD), ("dev-b", "Beta", FP_B, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    browser.route("/devices/", Rule::Hold);

    press_delete(&mut browser, "dev-a");
    browser.wait_held(1);
    let list = wait_for(&mut browser, "the list", LIST);
    let disabled = list["entries"][0]["disabled"].clone();
    browser.eval(
        "(() => { const b = [...document.querySelectorAll('#devices .device')][0].querySelector('button'); b.click(); b.focus(); return true; })()",
    );
    browser.press_enter();
    browser.settle();
    let posts = browser.requests("POST", "/devices/dev-a/delete").len();
    let other = wait_for(&mut browser, "the list", LIST)["entries"][1]["disabled"].clone();

    assert_eq!(
        (disabled, posts, other),
        (Value::Bool(true), 1, Value::Bool(false))
    );
}

// ---------------------------------------------------------------------------
// TC-025 … TC-027: outcome of the request
// ---------------------------------------------------------------------------

/// TC-025
#[test]
fn tc_025_a_deletion_reloads_the_list_without_the_device() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD), ("dev-b", "Beta", FP_B, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);

    press_delete(&mut browser, "dev-a");
    let list = wait_reloads(&mut browser, 2);

    assert_eq!(
        (
            browser.requests("POST", "/devices/dev-a/delete").len(),
            entries(&list),
            list["error"].clone()
        ),
        (1, vec![("dev-b".to_string(), true)], Value::from(""))
    );
}

/// TC-025
#[test]
fn tc_025_after_the_deletion_the_database_has_no_row_of_it_and_all_of_the_other() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD), ("dev-b", "Beta", FP_B, OLD)]);
    let before = panel.rows_of("dev-b");
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);

    press_delete(&mut browser, "dev-a");
    wait_reloads(&mut browser, 2);

    let left: Vec<String> = panel
        .rows_of("dev-a")
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(table, _)| table)
        .collect();
    assert_eq!((left, panel.rows_of("dev-b")), (vec![], before));
}

/// TC-025
#[test]
fn tc_025_the_map_of_the_deleted_device_says_it_does_not_exist() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    press_delete(&mut browser, "dev-a");
    wait_reloads(&mut browser, 2);

    browser.open("/map/dev-a");
    let view = browser.wait_loaded();

    assert_eq!(
        (view.state.as_deref(), view.status_text.as_str()),
        (Some("unknown-device"), UNKNOWN_TEXT)
    );
}

/// TC-018
#[test]
fn tc_018_the_map_of_a_deleted_device_makes_no_periodic_requests() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut setup = Browser::launch(panel.panel_port);
    open_list(&mut setup);
    stub_confirm(&mut setup, true);
    press_delete(&mut setup, "dev-a");
    wait_reloads(&mut setup, 2);
    drop(setup);
    let mut browser = Browser::launch_manual(panel.panel_port, NOW_MS);
    browser.open("/map/dev-a");
    let view = browser.wait_loaded();
    let count = |b: &Browser| b.requests_to("/locations/") + b.requests_to("/status/");
    let before = count(&browser);

    browser.advance(Duration::from_secs(300));

    assert_eq!(
        (view.state.as_deref(), count(&browser)),
        (Some("unknown-device"), before)
    );
}

/// TC-026
#[test]
fn tc_026_a_409_shows_the_message_and_reloads_without_suprimir() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    // A batch accepted after the list loaded makes dev-a recent.
    block_on(async {
        let (status, _) = post_batch_over_tcp(panel.device_addr(), "dev-a", FP_A, VALID).await;
        assert!(status.contains("200"), "{status}");
    });
    stub_confirm(&mut browser, true);

    press_delete(&mut browser, "dev-a");
    let list = wait_reloads(&mut browser, 2);

    assert_eq!(
        (list["error"].clone(), entries(&list)),
        (Value::from(ERROR_TEXT), vec![("dev-a".to_string(), false)])
    );
}

/// TC-026
#[test]
fn tc_026_a_forced_404_shows_the_message_and_reloads() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    browser.route("/devices/", Rule::Status(404));

    press_delete(&mut browser, "dev-a");
    let list = wait_reloads(&mut browser, 2);

    assert_eq!(list["error"], Value::from(ERROR_TEXT), "{list}");
}

/// TC-026
#[test]
fn tc_026_a_forced_503_shows_the_message_and_keeps_the_device() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    browser.route("/devices/", Rule::Status(503));

    press_delete(&mut browser, "dev-a");
    let list = wait_reloads(&mut browser, 2);

    assert_eq!(
        (list["error"].clone(), entries(&list)),
        (Value::from(ERROR_TEXT), vec![("dev-a".to_string(), true)])
    );
}

/// TC-027
#[test]
fn tc_027_a_network_error_shows_the_message_reloads_and_keeps_the_control_usable() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    browser.route("/devices/", Rule::Fail);

    press_delete(&mut browser, "dev-a");
    let list = wait_reloads(&mut browser, 2);

    assert_eq!(
        (
            list["error"].clone(),
            entries(&list),
            list["entries"][0]["disabled"].clone()
        ),
        (
            Value::from(ERROR_TEXT),
            vec![("dev-a".to_string(), true)],
            Value::Bool(false)
        )
    );
}

/// TC-027
#[test]
fn tc_027_when_the_reload_fails_too_the_message_stays() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A, OLD)]);
    let mut browser = Browser::launch(panel.panel_port);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    browser.route("/devices/", Rule::Fail);
    browser.route("/devices", Rule::Fail);

    press_delete(&mut browser, "dev-a");
    let until = Instant::now() + browser::PAGE_DEADLINE;
    while browser.requests("GET", "/devices").len() < 2 {
        assert!(Instant::now() < until, "the list was never requested again");
        browser.pump(Duration::from_millis(50));
    }
    browser.settle();

    let message = wait_for(
        &mut browser,
        "the message",
        "(() => { const e = document.getElementById('delete-error'); return e && !e.hidden ? e.textContent.trim() : null; })()",
    );
    assert_eq!(message, Value::from(ERROR_TEXT));
}

// ---------------------------------------------------------------------------
// TC-039, TC-040: the contract, page side
// ---------------------------------------------------------------------------

/// Answers the n-th `GET /devices` of the page with `bodies[n]` (the last
/// one once they run out) instead of the server, through a `fetch` wrapper
/// installed before any page script runs. `window.__lists` counts them.
fn fake_list(browser: &mut Browser, bodies: &[&str]) {
    let source = format!(
        "(() => {{ const bodies = {bodies}; window.__lists = 0; \
         const real = window.fetch.bind(window); window.fetch = (input, init) => {{ \
         const url = String(input && input.url ? input.url : input); \
         const path = new URL(url, location.href).pathname; \
         const method = ((init && init.method) || 'GET').toUpperCase(); \
         if (path === '/devices' && method === 'GET') {{ \
         const body = bodies[Math.min(window.__lists, bodies.length - 1)]; window.__lists += 1; \
         return Promise.resolve(new Response(body, {{ status: 200, \
         headers: {{ 'Content-Type': 'application/json' }} }})); }} \
         return real(input, init); }}; }})();",
        bodies = json!(bodies)
    );
    browser.call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({ "source": source }),
    );
}

const ODD_LISTED: &str = r#"{"devices":[
  {"id":"dev a/ñ?","name":"Raro","revoked":false,"last_contact":1700000000000,"deletable":true},
  {"id":"dev-b","name":"Beta","revoked":false,"last_contact":null,"deletable":false}
]}"#;

const ODD_DELETED: &str = r#"{"devices":[
  {"id":"dev-b","name":"Beta","revoked":false,"last_contact":null,"deletable":false}
]}"#;

/// TC-039
#[test]
fn tc_039_the_request_path_is_the_encoded_id() {
    let panel = Panel::new(&[]);
    let mut browser = Browser::launch(panel.panel_port);
    fake_list(&mut browser, &[ODD_LISTED, ODD_DELETED]);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    browser.route("/devices/", Rule::Status(204));

    press_delete(&mut browser, "dev a/ñ?");
    browser.settle();

    assert_eq!(
        browser
            .requests("POST", "/devices/dev%20a%2F%C3%B1%3F/delete")
            .len(),
        1
    );
}

/// TC-039
#[test]
fn tc_039_a_204_reloads_and_shows_the_updated_list() {
    let panel = Panel::new(&[]);
    let mut browser = Browser::launch(panel.panel_port);
    fake_list(&mut browser, &[ODD_LISTED, ODD_DELETED]);
    open_list(&mut browser);
    stub_confirm(&mut browser, true);
    browser.route("/devices/", Rule::Status(204));

    press_delete(&mut browser, "dev a/ñ?");
    wait_for(&mut browser, "a second list", "window.__lists >= 2");
    browser.settle();
    let list = wait_for(&mut browser, "the list", LIST);

    assert_eq!(entries(&list), [("dev-b".to_string(), false)]);
}

/// TC-040
#[test]
fn tc_040_suprimir_appears_only_for_deletable_true() {
    let panel = Panel::new(&[]);
    let mut browser = Browser::launch(panel.panel_port);
    fake_list(
        &mut browser,
        &[r#"{"devices":[
          {"id":"dev-a","name":"Phone A","revoked":false,"last_contact":1700000000000,"deletable":true},
          {"id":"dev-b","name":"Phone B","revoked":false,"last_contact":1700000000000,"deletable":false},
          {"id":"dev-c","name":"Phone C","revoked":false,"last_contact":1700000000000},
          {"id":"dev-d","name":"Phone D","revoked":false,"last_contact":1700000000000,"deletable":"true"}
        ]}"#],
    );

    let list = open_list(&mut browser);

    assert_eq!(
        entries(&list),
        [
            ("dev-a".to_string(), true),
            ("dev-b".to_string(), false),
            ("dev-c".to_string(), false),
            ("dev-d".to_string(), false)
        ]
    );
}

/// TC-040
#[test]
fn tc_040_a_409_404_or_503_shows_the_message_and_requests_the_list_again() {
    let mut outcomes = Vec::new();
    for code in [409, 404, 503] {
        let panel = Panel::new(&[]);
        let mut browser = Browser::launch(panel.panel_port);
        fake_list(
            &mut browser,
            &[
                r#"{"devices":[{"id":"dev-a","name":"Phone A","revoked":false,"last_contact":1700000000000,"deletable":true}]}"#,
            ],
        );
        open_list(&mut browser);
        stub_confirm(&mut browser, true);
        browser.route("/devices/", Rule::Status(code));

        press_delete(&mut browser, "dev-a");
        let message = wait_for(
            &mut browser,
            "the message",
            "(() => { const e = document.getElementById('delete-error'); return e && !e.hidden ? e.textContent.trim() : null; })()",
        );
        let reloaded = wait_for(&mut browser, "a new list request", "window.__lists >= 2");
        outcomes.push((code, message, reloaded));
    }

    assert_eq!(
        outcomes,
        [409, 404, 503].map(|code| (code, Value::from(ERROR_TEXT), Value::Bool(true)))
    );
}

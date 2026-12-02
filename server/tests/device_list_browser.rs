//! The list page at `/` in a real browser (#65): it lists every device by
//! name and id, marks revoked ones, shows names as text, and each entry opens
//! the device's map, which links back to the list.

mod browser;
mod common;

use std::time::{Duration, Instant};

use browser::{Browser, NOW_MS, Rule};
use common::*;
use serde_json::Value;
use tempfile::TempDir;

/// The real server on a temporary database with `devices` enrolled as
/// `(id, name, fingerprint)`; the ids in `revoked` are then revoked, and
/// each `(id, ms)` in `contacts` gets that last contact before it starts.
struct Panel {
    _dir: TempDir,
    _server: ServerProcess,
    panel_port: u16,
}

impl Panel {
    fn new(devices: &[(&str, &str, &str)], revoked: &[&str]) -> Self {
        Self::with_contacts(devices, revoked, &[])
    }

    fn with_contacts(
        devices: &[(&str, &str, &str)],
        revoked: &[&str],
        contacts: &[(&str, i64)],
    ) -> Self {
        let dir = TempDir::new().unwrap();
        let (device_port, panel_port) = (free_port(), free_port());
        let cli = Cli::database(&dir.path().join("atalaya.db"))
            .env("ATALAYA_DEVICE_PORT", device_port.to_string())
            .env("ATALAYA_PANEL_PORT", panel_port.to_string());
        for (id, name, fingerprint) in devices {
            cli.enrol(id, name, fingerprint);
        }
        for id in revoked {
            cli.revoke(id);
        }
        set_last_contacts(&dir.path().join("atalaya.db"), contacts);
        let server = cli.start_server();
        assert!(server.start_line.is_some(), "the server starts");
        Self {
            _dir: dir,
            _server: server,
            panel_port,
        }
    }
}

/// Writes each `(id, ms)` as that device's last contact, so the page shows
/// a known time instead of the moment a batch happened to arrive.
fn set_last_contacts(database: &std::path::Path, contacts: &[(&str, i64)]) {
    if contacts.is_empty() {
        return;
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let options = sqlx::sqlite::SqliteConnectOptions::new().filename(database);
        let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
        for (id, ms) in contacts {
            sqlx::query("UPDATE devices SET last_contact = ? WHERE id = ?")
                .bind(ms)
                .bind(id)
                .execute(&pool)
                .await
                .unwrap();
        }
        pool.close().await;
    });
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

/// The list as shown: per entry, its link text, link target, id, whether it
/// is marked revoked and the revoked label.
const ENTRIES: &str = r#"(() => {
  const status = document.getElementById('list-status');
  if (status.dataset.state === 'loading') return null;
  return {
    state: status.dataset.state,
    status: status.hidden ? '' : status.textContent,
    entries: [...document.querySelectorAll('#devices .device')].map((li) => ({
      name: li.querySelector('a').textContent,
      href: li.querySelector('a').getAttribute('href'),
      id: li.querySelector('.id').textContent,
      revoked: li.hasAttribute('data-revoked'),
      label: li.querySelector('.revoked')?.textContent ?? '',
      contact: li.querySelector('.contact')?.textContent ?? '',
      bold: li.querySelector('b') !== null,
    })),
  };
})()"#;

/// TC-118
#[test]
fn the_list_shows_each_device_and_marks_the_revoked_one() {
    let panel = Panel::new(
        &[
            ("dev-b", "Beta <b>no es HTML</b>", FP_B),
            ("dev-a", "Alfa", FP_A),
            ("dev-c", "Gamma", FP_C),
        ],
        &["dev-c"],
    );
    let mut browser = Browser::launch(panel.panel_port);
    browser.open("/");

    let shown = wait_for(&mut browser, "the list", ENTRIES);

    assert_eq!(shown["state"], "list", "{shown}");
    let entries = shown["entries"].as_array().unwrap();
    let summary: Vec<(String, String, String, bool, String, bool)> = entries
        .iter()
        .map(|e| {
            (
                e["name"].as_str().unwrap().to_string(),
                e["href"].as_str().unwrap().to_string(),
                e["id"].as_str().unwrap().to_string(),
                e["revoked"].as_bool().unwrap(),
                e["label"].as_str().unwrap().to_string(),
                e["bold"].as_bool().unwrap(),
            )
        })
        .collect();
    let row = |name: &str, id: &str, revoked: bool| {
        let label = if revoked { "Revocado" } else { "" };
        (
            name.to_string(),
            format!("/map/{id}"),
            id.to_string(),
            revoked,
            label.to_string(),
            false,
        )
    };
    assert_eq!(
        summary,
        vec![
            row("Alfa", "dev-a", false),
            row("Beta <b>no es HTML</b>", "dev-b", false),
            row("Gamma", "dev-c", true),
        ]
    );
}

/// TC-119
#[test]
fn with_no_device_the_page_says_so() {
    let panel = Panel::new(&[], &[]);
    let mut browser = Browser::launch(panel.panel_port);
    browser.open("/");

    let shown = wait_for(&mut browser, "the list", ENTRIES);

    assert_eq!(shown["state"], "empty", "{shown}");
    assert_eq!(shown["status"], "No hay devices dados de alta.");
}

/// TC-120
#[test]
fn an_entry_opens_the_map_and_the_map_links_back_to_the_list() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A)], &[]);
    let mut browser = Browser::launch(panel.panel_port);
    browser.open("/");
    wait_for(&mut browser, "the list", ENTRIES);

    let clicked = browser.eval(
        "(() => { const a = document.querySelector('#devices a'); if (!a) return false; a.click(); return true; })()",
    );
    assert_eq!(clicked, Some(Value::Bool(true)), "the entry has a link");
    let path = wait_for(
        &mut browser,
        "the map page",
        "(location.pathname === '/map/dev-a' && document.getElementById('device')?.textContent) || null",
    );
    assert_eq!(path, "dev-a");

    browser.click("back");
    let back = wait_for(
        &mut browser,
        "the list again",
        "location.pathname === '/' && document.getElementById('list-status') !== null",
    );
    assert_eq!(back, true);
}

/// TC-122
#[test]
fn when_the_list_cannot_load_the_page_says_so() {
    let panel = Panel::new(&[("dev-a", "Alfa", FP_A)], &[]);
    let mut browser = Browser::launch(panel.panel_port);
    browser.route("/devices", Rule::Status(503));
    browser.open("/");

    let shown = wait_for(&mut browser, "the list", ENTRIES);

    assert_eq!(shown["state"], "error", "{shown}");
    assert_eq!(shown["status"], "No se han podido cargar los devices.");
    assert_eq!(shown["entries"], Value::Array(vec![]), "{shown}");
}

/// TC-123
#[test]
fn each_entry_shows_its_last_contact_in_local_time() {
    // NOW_MS is 2026-11-18 12:00 in Europe/Madrid, the browser's time zone
    // (11:00 UTC), so a wrong month, UTC or 12-hour clock would show.
    let panel = Panel::with_contacts(
        &[("dev-a", "Alfa", FP_A), ("dev-b", "Beta", FP_B)],
        &[],
        &[("dev-a", NOW_MS + 9 * 60 * 60_000 + 5 * 60_000)],
    );
    let mut browser = Browser::launch(panel.panel_port);
    browser.open("/");

    let shown = wait_for(&mut browser, "the list", ENTRIES);

    let contacts: Vec<&str> = shown["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["contact"].as_str().unwrap())
        .collect();
    assert_eq!(
        contacts,
        vec!["Último contacto: 18/11/2026 21:05", "Sin contacto todavía"],
        "{shown}"
    );
}

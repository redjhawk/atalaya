//! The captures page of the panel in a real browser (#267, server part of
//! #156): links both ways with the anti-theft mode page, the entries with
//! their date, location, photos and audio, the states (loading, empty,
//! error, unknown device), one load at opening, text never read as HTML,
//! a narrow screen, and the flows. BR parts of TC-025 and TC-036, TC-026
//! to TC-035.
//!
//! The server runs in process on loopback ports over a temporary database;
//! bursts are registered and files uploaded through the real device API of
//! #155 (in process, on the same database file). The photos are a 1×1 JPEG
//! the browser itself encodes from a canvas, so no third-party file is
//! needed. The browser runs in `Europe/Madrid` unless a case sets another
//! zone.
//!
//! The page elements the tests read: `#back` («← Modo antirrobo»),
//! `#device`, `#loading`, `#status` (empty, error and not-found texts) and
//! `#bursts` with one `li` per burst; on the anti-theft mode page
//! `#captures-link` («Capturas»).

mod browser;
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use browser::{Browser, PAGE_DEADLINE, Rule};
use common::burst_panel::*;
use common::{D, Db, FP_A, NAME, RunningServer, delete, exchange_over_tcp_blocking, now_ms};
use serde::Deserialize;
use serde_json::{Value, json};

const PAGE: &str = "/anti-theft-captures/dev-example";
const MODE_PAGE: &str = "/anti-theft-mode/dev-example";
const LIST: &str = "/anti-theft/dev-example/bursts";

// ---------------------------------------------------------------------------
// The server
// ---------------------------------------------------------------------------

/// The server in process and the fixture over the same database file. The
/// panel's "now" is 8 days ahead, so a device seen now can be deleted.
struct Lab {
    rt: tokio::runtime::Runtime,
    fx: PanelFx,
    _server: RunningServer,
    panel: SocketAddr,
}

impl Lab {
    fn new() -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let clock = Clock::manual(now_ms() + 8 * D);
        let (fx, server) = rt.block_on(async {
            let fx = PanelFx::on(Db::migrated().await, clock.clone()).await;
            let (server, _) = RunningServer::start_with(&fx.db.path, &[], clock).await;
            (fx, server)
        });
        Self {
            panel: server.panel,
            rt,
            fx,
            _server: server,
        }
    }

    fn browser(&self) -> Browser {
        Browser::launch(self.panel.port())
    }

    /// A panel `GET` over TCP: the status code and the body.
    fn fetch(&self, path: &str) -> (u16, Vec<u8>) {
        let (status, body) = exchange_over_tcp_blocking(self.panel, "GET", path, &[], "");
        let code = status
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or_default();
        (code, body)
    }

    fn register_at(&self, burst: &str, ts: i64, received_at: i64) {
        self.rt
            .block_on(self.fx.register_at(DEV, burst, ts, received_at));
    }

    fn upload(&self, burst: &str, file: &str, bytes: &[u8]) {
        self.rt.block_on(self.fx.upload(DEV, burst, file, bytes));
    }

    /// B1..B4 of the cases with the given photo bytes: B1 with its three
    /// files, B2 with only its back photo, B3 and B4 with none.
    fn b1_to_b4(&self, jpeg: &[u8]) {
        self.register_at(B3, 1_700_000_200_000, 1_700_000_201_000);
        self.register_at(B1, 1_700_000_000_000, 1_700_000_001_000);
        self.upload(B1, "front_photo", jpeg);
        self.upload(B1, "back_photo", jpeg);
        self.upload(B1, "audio", AUDIO);
        self.register_at(B4, 1_700_000_100_000, 1_700_000_105_000);
        self.register_at(B2, 1_700_000_100_000, 1_700_000_101_000);
        self.upload(B2, "back_photo", jpeg);
    }
}

/// A 1×1 JPEG encoded by the browser from a canvas.
fn tiny_jpeg(browser: &mut Browser) -> Vec<u8> {
    let bytes = browser
        .eval(
            "(() => { const c = document.createElement('canvas'); c.width = 1; c.height = 1; \
             const g = c.getContext('2d'); g.fillStyle = '#808080'; g.fillRect(0, 0, 1, 1); \
             const b = atob(c.toDataURL('image/jpeg').split(',')[1]); \
             return Array.from(b, ch => ch.charCodeAt(0)); })()",
        )
        .expect("the browser encodes a JPEG");
    let bytes: Vec<u8> = bytes
        .as_array()
        .expect("an array of bytes")
        .iter()
        .map(|n| n.as_u64().unwrap_or_default() as u8)
        .collect();
    assert_eq!(&bytes[..2], &[0xff, 0xd8], "a JPEG starts with SOI");
    bytes
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

const IDS: [&str; 6] = [
    "back",
    "device",
    "loading",
    "status",
    "bursts",
    "captures-link",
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
    ids[id] = { present: !!el, shown: shown(el), text: text(el),
      href: el ? (el.getAttribute('href') || '') : '' };
  }
  const entries = [...document.querySelectorAll('#bursts > li')].map(li => ({
    text: text(li),
    bold: li.querySelectorAll('b').length,
    images: [...li.querySelectorAll('img')].map(img => {
      const a = img.closest('a');
      const r = img.getBoundingClientRect();
      return { src: img.getAttribute('src') || '', width: img.naturalWidth,
        complete: img.complete, link: a ? (a.getAttribute('href') || '') : '',
        target: a ? (a.getAttribute('target') || '') : '',
        left: r.left, right: r.right };
    }),
    audios: [...li.querySelectorAll('audio')].map(au => ({
      src: au.getAttribute('src') || '', controls: au.controls })),
  }));
  return { path: location.pathname, page: text(document.body), ids, entries,
    scrollWidth: document.documentElement.scrollWidth, innerWidth: innerWidth };
})()"#;

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct El {
    present: bool,
    shown: bool,
    text: String,
    href: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Image {
    src: String,
    width: f64,
    complete: bool,
    link: String,
    target: String,
    left: f64,
    right: f64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Audio {
    src: String,
    controls: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Entry {
    text: String,
    bold: usize,
    images: Vec<Image>,
    audios: Vec<Audio>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Snap {
    path: String,
    page: String,
    ids: std::collections::HashMap<String, El>,
    entries: Vec<Entry>,
    scroll_width: f64,
    inner_width: f64,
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

    fn shown(&self, id: &str) -> bool {
        self.el(id).shown
    }

    /// The normalised text of each entry.
    fn entry_texts(&self) -> Vec<String> {
        self.entries.iter().map(|entry| norm(&entry.text)).collect()
    }

    /// The page shows a final state: not loading, and entries or a status.
    fn settled(&self) -> bool {
        !self.shown("loading") && (!self.entries.is_empty() || !self.text("status").is_empty())
    }

    /// Every image of the page has loaded.
    fn images_loaded(&self) -> bool {
        self.entries
            .iter()
            .flat_map(|entry| &entry.images)
            .all(|image| image.complete && image.width > 0.0)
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

/// Opens `path` and waits until the page shows a final state.
fn open(browser: &mut Browser, path: &str) -> Snap {
    browser.open(path);
    wait(browser, "the page", |s| s.path == path);
    browser.quiet();
    wait(browser, "a final state", Snap::settled)
}

/// Opens the captures page of `dev-example` and waits until every image
/// has loaded.
fn open_loaded(browser: &mut Browser) -> Snap {
    open(browser, PAGE);
    wait(browser, "the loaded images", |s| {
        s.settled() && s.images_loaded()
    })
}

/// The URL of a file of `dev-example`.
fn file_url(burst: &str, file: &str) -> String {
    file_path(DEV, burst, file)
}

/// A `'static` text for the browser's fixed answers.
fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

// ---------------------------------------------------------------------------
// TC-025: links both ways
// ---------------------------------------------------------------------------

/// TC-025
#[test]
fn tc_025_capturas_opens_the_captures_page_and_the_back_link_returns() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.open(MODE_PAGE);
    let mode = wait(&mut browser, "the captures link", |s| {
        s.path == MODE_PAGE && s.el("captures-link").href == PAGE
    });

    browser.click("captures-link");
    let captures = wait(&mut browser, "the captures page", |s| {
        s.path == PAGE && s.el("back").href == MODE_PAGE
    });
    browser.click("back");
    let back = wait(&mut browser, "the mode page again", |s| s.path == MODE_PAGE);

    assert_eq!(
        (
            norm(&mode.el("captures-link").text),
            captures.text("back"),
            captures.text("device").contains(DEV),
            back.path
        ),
        (
            "Capturas".to_string(),
            "← Modo antirrobo".to_string(),
            true,
            MODE_PAGE.to_string()
        )
    );
}

// ---------------------------------------------------------------------------
// TC-026 to TC-028: entries
// ---------------------------------------------------------------------------

/// The entries of B1..B4 in the zone `zone`.
fn four_entries(zone: &str) -> Vec<String> {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);
    browser.set_timezone(zone);

    open_loaded(&mut browser).entry_texts()
}

/// TC-026
#[test]
fn tc_026_four_entries_newest_first_with_madrid_dates() {
    let entries = four_entries("Europe/Madrid");

    let order: Vec<(bool, bool)> = [
        ("burst-0003", "14/11/2023 23:16:40"),
        ("burst-0004", "14/11/2023 23:15:00"),
        ("burst-0002", "14/11/2023 23:15:00"),
        ("burst-0001", "14/11/2023 23:13:20"),
    ]
    .iter()
    .zip(&entries)
    .map(|((id, date), text)| (text.contains(id), text.contains(date)))
    .collect();

    assert_eq!(
        (entries.len(), order),
        (4, vec![(true, true); 4]),
        "{entries:#?}"
    );
}

/// TC-026
#[test]
fn tc_026_the_dates_follow_the_browser_zone_utc() {
    let entries = four_entries("UTC");

    assert!(
        entries.len() == 4 && entries[3].contains("14/11/2023 22:13:20"),
        "{entries:#?}"
    );
}

/// TC-026
#[test]
fn tc_026_an_entry_shows_its_location_with_five_decimals_and_rounded_accuracy() {
    let entries = four_entries("Europe/Madrid");

    assert!(
        entries.len() == 4 && entries[3].contains("Ubicación: 40.00000, -3.00000 (± 13 m)"),
        "{entries:#?}"
    );
}

/// TC-027
#[test]
fn tc_027_a_complete_burst_shows_both_photos_loaded_and_the_audio_control() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);

    let view = open_loaded(&mut browser);
    let b1 = view.entries.last().cloned().expect("an entry for B1");

    assert_eq!(
        (
            b1.text.contains("Foto frontal"),
            b1.text.contains("Foto trasera"),
            b1.text.contains("Audio"),
            b1.images
                .iter()
                .map(|image| (image.src.clone(), image.width > 0.0))
                .collect::<Vec<_>>(),
            b1.audios.len(),
        ),
        (
            true,
            true,
            true,
            vec![
                (file_url(B1, "front_photo"), true),
                (file_url(B1, "back_photo"), true)
            ],
            1
        ),
        "{b1:#?}"
    );
}

/// TC-027
#[test]
fn tc_027_a_partial_burst_shows_the_back_photo_and_what_was_not_received() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);

    let view = open_loaded(&mut browser);
    let b2 = view.entries.get(2).cloned().expect("an entry for B2");
    let text = norm(&b2.text);

    assert_eq!(
        (
            text.contains("Foto frontal: no recibida"),
            text.contains("Audio: no recibido"),
            b2.images
                .iter()
                .map(|image| (image.src.clone(), image.width > 0.0))
                .collect::<Vec<_>>(),
            b2.audios.len()
        ),
        (true, true, vec![(file_url(B2, "back_photo"), true)], 0),
        "{b2:#?}"
    );
}

/// TC-027
#[test]
fn tc_027_an_empty_burst_says_no_file_was_received() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);

    let view = open_loaded(&mut browser);
    let b3 = view.entries.first().cloned().expect("an entry for B3");
    let text = norm(&b3.text);

    assert_eq!(
        (
            text.contains("Foto frontal: no recibida"),
            text.contains("Foto trasera: no recibida"),
            text.contains("Audio: no recibido"),
            b3.images.len(),
            b3.audios.len()
        ),
        (true, true, true, 0, 0),
        "{b3:#?}"
    );
}

/// TC-028
#[test]
fn tc_028_a_photo_links_to_its_file_in_a_new_tab_and_the_page_stays() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);
    let view = open_loaded(&mut browser);
    let front = view.entries[3].images[0].clone();

    assert_eq!(
        browser.eval(
            "(() => { const img = document.querySelector('#bursts > li:last-child img'); \
             if (!img) return false; img.click(); return true; })()"
        ),
        Some(Value::Bool(true)),
        "the front photo of B1 is clicked"
    );
    browser.settle();
    let after = wait(&mut browser, "the page after the click", |_| true);
    let (status, body) = lab.fetch(&front.link);

    assert_eq!(
        (
            front.link.clone(),
            front.target,
            after.path,
            status,
            body == jpeg
        ),
        (
            file_url(B1, "front_photo"),
            "_blank".to_string(),
            PAGE.to_string(),
            200,
            true
        )
    );
}

/// TC-028
#[test]
fn tc_028_the_audio_has_controls_and_its_file_url() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);

    let view = open_loaded(&mut browser);

    assert_eq!(
        view.entries[3].audios,
        vec![Audio {
            src: file_url(B1, "audio"),
            controls: true
        }]
    );
}

/// Presses Tab once.
fn tab(browser: &mut Browser) {
    for kind in ["keyDown", "keyUp"] {
        browser.call(
            "Input.dispatchKeyEvent",
            json!({
                "type": kind, "key": "Tab", "code": "Tab",
                "windowsVirtualKeyCode": 9, "nativeVirtualKeyCode": 9,
            }),
        );
    }
}

/// TC-028
#[test]
fn tc_028_the_photo_link_and_the_audio_are_reached_with_the_keyboard() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);
    open_loaded(&mut browser);

    let mut focused = Vec::new();
    for _ in 0..30 {
        tab(&mut browser);
        let at = browser
            .eval(
                "(() => { const el = document.activeElement; if (!el) return ''; \
                 return el.tagName + ' ' + (el.getAttribute('href') || el.getAttribute('src') || ''); })()",
            )
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default();
        focused.push(at);
    }

    let link = format!("A {}", file_url(B1, "front_photo"));
    let audio = format!("AUDIO {}", file_url(B1, "audio"));
    assert_eq!(
        (focused.contains(&link), focused.contains(&audio)),
        (true, true),
        "{focused:#?}"
    );
}

// ---------------------------------------------------------------------------
// TC-029 to TC-033: states and one load
// ---------------------------------------------------------------------------

/// TC-029
#[test]
fn tc_029_a_held_list_shows_cargando_capturas_until_answered() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    browser.route_method_exact("GET", LIST, Rule::Hold);

    browser.open(PAGE);
    let loading = wait(&mut browser, "the loading text", |s| {
        s.path == PAGE && s.shown("loading")
    });
    browser.wait_held(1);
    browser.release(LIST);
    let done = wait(&mut browser, "the answered list", Snap::settled);

    assert_eq!(
        (loading.text("loading"), done.shown("loading")),
        ("Cargando capturas…".to_string(), false)
    );
}

/// TC-030
#[test]
fn tc_030_no_bursts_shows_sin_capturas_registradas() {
    let lab = Lab::new();
    let mut browser = lab.browser();

    let view = open(&mut browser, PAGE);

    assert_eq!(
        (view.text("status"), view.entries.len()),
        ("Sin capturas registradas".to_string(), 0)
    );
}

/// The page after the list answers with `rule`.
fn failing(rule: Rule) -> Snap {
    let lab = Lab::new();
    lab.register_at(B1, 1_700_000_000_000, 1_700_000_001_000);
    let mut browser = lab.browser();
    browser.route_method_exact("GET", LIST, rule);
    open(&mut browser, PAGE)
}

/// TC-031
#[test]
fn tc_031_a_503_says_the_captures_could_not_be_loaded() {
    let view = failing(Rule::Status(503));

    assert_eq!(
        (
            view.text("status"),
            view.entries.len(),
            view.page.contains("Sin capturas registradas")
        ),
        ("No se pudieron cargar las capturas".to_string(), 0, false)
    );
}

/// TC-031
#[test]
fn tc_031_a_network_failure_says_the_captures_could_not_be_loaded() {
    let view = failing(Rule::Fail);

    assert_eq!(
        (
            view.text("status"),
            view.entries.len(),
            view.page.contains("Sin capturas registradas")
        ),
        ("No se pudieron cargar las capturas".to_string(), 0, false)
    );
}

/// TC-032
#[test]
fn tc_032_an_unknown_device_says_el_device_no_existe() {
    let lab = Lab::new();
    let mut browser = lab.browser();

    let view = open(&mut browser, "/anti-theft-captures/dev-unknown");

    assert_eq!(
        (view.text("status"), view.entries.len()),
        ("El device no existe".to_string(), 0)
    );
}

/// TC-033
#[test]
fn tc_033_a_photo_uploaded_later_shows_only_after_a_reload() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.register_at(B2, 1_700_000_100_000, 1_700_000_101_000);
    lab.upload(B2, "back_photo", &jpeg);
    let first = open_loaded(&mut browser);
    let lists = browser.requests("GET", LIST).len();

    lab.upload(B2, "front_photo", &jpeg);
    browser.pump(Duration::from_secs(3));
    let unchanged = wait(&mut browser, "the page", |_| true);
    let lists_after_wait = browser.requests("GET", LIST).len();
    browser.reload();
    browser.quiet();
    let reloaded = wait(&mut browser, "the front photo", |s| {
        s.entries.first().is_some_and(|e| e.images.len() == 2) && s.images_loaded()
    });

    assert_eq!(
        (
            norm(&first.entries[0].text).contains("Foto frontal: no recibida"),
            unchanged.entries == first.entries,
            (lists, lists_after_wait),
            norm(&reloaded.entries[0].text).contains("no recibida"),
        ),
        (true, true, (1, 1), false)
    );
}

// ---------------------------------------------------------------------------
// TC-034: text and narrow screen
// ---------------------------------------------------------------------------

/// TC-034
#[test]
fn tc_034_a_burst_id_with_markup_shows_as_literal_text() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let body = json!({"bursts":[{
        "id":"<b>x</b>","ts":1700000000000_i64,"received_at":1700000001000_i64,
        "fix":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000_i64,"prov":"gps"},
        "files":[]
    }]});
    browser.route_method_exact("GET", LIST, Rule::Json(200, leak(body.to_string())));

    let view = open(&mut browser, PAGE);

    assert_eq!(
        (
            view.entries.len(),
            view.entries
                .first()
                .map(|e| (e.text.contains("<b>x</b>"), e.bold)),
        ),
        (1, Some((true, 0)))
    );
}

/// TC-034
#[test]
fn tc_034_at_360_px_there_is_no_horizontal_scroll_and_images_fit() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);
    browser.viewport(360, 740);

    let view = open_loaded(&mut browser);
    let outside: Vec<Image> = view
        .entries
        .iter()
        .flat_map(|entry| entry.images.clone())
        .filter(|image| image.left < -0.5 || image.right > view.inner_width + 0.5)
        .collect();

    assert_eq!(
        (view.scroll_width <= view.inner_width, outside),
        (true, vec![])
    );
}

// ---------------------------------------------------------------------------
// TC-035, TC-036: flows
// ---------------------------------------------------------------------------

/// TC-035
#[test]
fn tc_035_an_incomplete_burst_is_seen_then_completed_after_a_reload() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.register_at(B1, 1_700_000_000_000, 1_700_000_001_000);
    lab.upload(B1, "back_photo", &jpeg);

    browser.open(MODE_PAGE);
    wait(&mut browser, "the captures link", |s| {
        s.el("captures-link").href == PAGE
    });
    browser.click("captures-link");
    wait(&mut browser, "the captures page", |s| s.path == PAGE);
    browser.quiet();
    let partial = wait(&mut browser, "the partial burst", |s| {
        s.settled() && s.images_loaded()
    });
    lab.upload(B1, "front_photo", &jpeg);
    lab.upload(B1, "audio", AUDIO);
    browser.reload();
    browser.quiet();
    let complete = wait(&mut browser, "the complete burst", |s| {
        s.entries.first().is_some_and(|e| e.images.len() == 2) && s.images_loaded()
    });

    let summary = |view: &Snap| {
        let entry = &view.entries[0];
        let text = norm(&entry.text);
        (
            entry
                .images
                .iter()
                .map(|i| i.src.clone())
                .collect::<Vec<_>>(),
            entry.audios.len(),
            text.contains("Foto frontal: no recibida"),
            text.contains("Audio: no recibido"),
        )
    };
    assert_eq!(
        (summary(&partial), summary(&complete)),
        (
            (vec![file_url(B1, "back_photo")], 0, true, true),
            (
                vec![file_url(B1, "front_photo"), file_url(B1, "back_photo")],
                1,
                false,
                false
            )
        )
    );
}

/// TC-036
#[test]
fn tc_036_after_deletion_and_enrolment_the_page_is_empty_and_the_file_404() {
    let lab = Lab::new();
    let mut browser = lab.browser();
    let jpeg = tiny_jpeg(&mut browser);
    lab.b1_to_b4(&jpeg);
    let deleted = lab.rt.block_on(delete(&lab.fx.panel, DEV));
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{deleted:?}");
    lab.fx.db.cli().enrol(DEV, NAME, FP_A);

    let view = open(&mut browser, PAGE);
    let (status, _) = lab.fetch(&file_url(B1, "front_photo"));

    assert_eq!(
        (view.text("status"), view.entries.len(), status),
        ("Sin capturas registradas".to_string(), 0, 404)
    );
}

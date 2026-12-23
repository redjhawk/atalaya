//! A headless Chromium driven through the DevTools protocol over
//! `--remote-debugging-pipe`, with only `std` and `serde_json`.
//!
//! The browser runs in the `Europe/Madrid` time zone with its clock fixed at
//! 2026-11-18 12:00:00 local (time is a boundary). Every request of the page
//! is paused and recorded: requests to another host than the panel get an
//! empty `200` (no external network), and requests to `/locations/` follow
//! the rule the test sets.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::TempDir;

/// 2026-11-18 12:00:00 Europe/Madrid, in Unix milliseconds.
pub const NOW_MS: i64 = 1_794_999_600_000;

/// How long a wait in the page may take before the test fails.
pub const PAGE_DEADLINE: Duration = Duration::from_secs(10);

/// How long the browser may take to start and open its page. A cold start
/// with a new profile on a CI runner can take longer than a page wait (#47).
pub const STARTUP_DEADLINE: Duration = Duration::from_secs(60);

/// One browser at a time: the cases are heavy and their timing matters.
static ONE_BROWSER: Mutex<()> = Mutex::new(());

unsafe extern "C" {
    fn dup2(old: i32, new: i32) -> i32;
}

/// The `Date` of the page, replaced before any page script runs: with no
/// argument it starts at `NOW_MS` and then advances with real time.
const FIXED_CLOCK: &str = r#"(() => {
  const RealDate = Date;
  const start = RealDate.now();
  const now = () => NOW_MS + (RealDate.now() - start);
  class FixedDate extends RealDate {
    constructor(...args) {
      if (args.length === 0) { super(now()); } else { super(...args); }
    }
    static now() { return now(); }
  }
  globalThis.Date = FixedDate;
})();"#;

/// The `Date` of the page for the frozen-clock cases: with no argument it
/// returns the test-set value `NOW_MS` until the test sets another one
/// through `globalThis.__atalayaClock.set`. `Date` with arguments is
/// unchanged.
const FROZEN_CLOCK: &str = r#"(() => {
  const RealDate = Date;
  let now = NOW_MS;
  class FrozenDate extends RealDate {
    constructor(...args) {
      if (args.length === 0) { super(now); } else { super(...args); }
    }
    static now() { return now; }
  }
  globalThis.Date = FrozenDate;
  globalThis.__atalayaClock = { set: (t) => { now = t; } };
})();"#;

/// The manual clock and visibility of the live-map cases (time and tab
/// visibility are boundaries). The page time is `now` plus the real time
/// since the test last moved it, so short animations still end; timers of
/// 1 s or more (the poll, the refresh checks, the status re-render) go to a
/// queue that runs only when the test advances the clock. Shorter timers
/// (Leaflet's animations) stay real. `document.visibilityState` and
/// `document.hidden` read a value the test sets.
const MANUAL_CLOCK: &str = r#"(() => {
  const RealDate = Date;
  const realSetTimeout = setTimeout.bind(globalThis);
  const realClearTimeout = clearTimeout.bind(globalThis);
  const realSetInterval = setInterval.bind(globalThis);
  const realClearInterval = clearInterval.bind(globalThis);
  const FAKE_FROM = 1000;
  let now = NOW_MS;
  let setAt = RealDate.now();
  const current = () => now + (RealDate.now() - setAt);
  class ManualDate extends RealDate {
    constructor(...args) {
      if (args.length === 0) { super(current()); } else { super(...args); }
    }
    static now() { return current(); }
  }
  globalThis.Date = ManualDate;
  let nextId = 1000000000;
  const timers = new Map();
  const add = (fn, delay, args, every) => {
    const id = nextId++;
    timers.set(id, { due: now + delay, fn, args, every });
    return id;
  };
  globalThis.setTimeout = (fn, delay = 0, ...args) => Number(delay) >= FAKE_FROM
    ? add(fn, Number(delay), args, 0) : realSetTimeout(fn, delay, ...args);
  globalThis.setInterval = (fn, delay = 0, ...args) => Number(delay) >= FAKE_FROM
    ? add(fn, Number(delay), args, Number(delay)) : realSetInterval(fn, delay, ...args);
  globalThis.clearTimeout = id => { if (!timers.delete(id)) realClearTimeout(id); };
  globalThis.clearInterval = id => { if (!timers.delete(id)) realClearInterval(id); };
  const earliest = limit => {
    let best = null;
    for (const [id, timer] of timers) {
      if (timer.due <= limit && (!best || timer.due < best[1].due)) best = [id, timer];
    }
    return best;
  };
  globalThis.__atalayaClock = {
    realSetTimeout,
    now: () => now,
    set: t => { now = t; setAt = RealDate.now(); },
    nextDue: limit => { const best = earliest(limit); return best ? best[1].due : null; },
    runNext: limit => {
      const best = earliest(limit);
      if (!best) return false;
      const [id, timer] = best;
      now = timer.due;
      setAt = RealDate.now();
      if (timer.every) { timer.due += timer.every; } else { timers.delete(id); }
      try { if (typeof timer.fn === 'function') timer.fn(...timer.args); } catch (e) { console.error(e); }
      return true;
    },
  };
  let visibility = 'visible';
  Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => visibility });
  Object.defineProperty(document, 'hidden', { configurable: true, get: () => visibility === 'hidden' });
  globalThis.__atalayaVisibility = {
    set: v => { visibility = v; document.dispatchEvent(new Event('visibilitychange')); },
  };
})();"#;

/// Reads the device status block and the visible text of the page.
const STATUS_SNAPSHOT: &str = r#"(() => {
  const byId = id => document.getElementById(id);
  const shownEl = el => {
    if (!el) return false;
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return !el.closest('[hidden]') && !el.closest('details:not([open])') &&
      style.display !== 'none' && style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
  };
  const box = el => {
    if (!el) return { present: false, shown: false, inView: false };
    const r = el.getBoundingClientRect();
    const shown = shownEl(el);
    const inView = shown && r.left >= -0.5 && r.right <= innerWidth + 0.5 &&
      r.top < innerHeight && r.bottom > 0;
    return { present: true, shown, inView };
  };
  const visibleText = root => {
    if (!root) return '';
    const parts = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      const text = node.textContent.trim();
      if (text && shownEl(node.parentElement)) parts.push(text);
    }
    return parts.join(' ');
  };
  const block = byId('device-status');
  const result = {
    state: block ? (block.dataset.state ?? null) : null,
    text: visibleText(block),
    pageText: visibleText(document.body),
    message: visibleText(byId('device-status-message')),
    lastSeen: visibleText(byId('last-seen-text')),
    tracking: visibleText(byId('tracking')),
    boxes: {},
    scrollWidth: document.documentElement ? document.documentElement.scrollWidth : 0,
    innerWidth: innerWidth,
  };
  for (const id of ['device-status', 'device-status-message', 'battery', 'battery-level',
    'battery-charging', 'network', 'network-type', 'network-signal', 'last-seen',
    'last-seen-text', 'tracking', 'map']) {
    result.boxes[id] = box(byId(id));
  }
  return result;
})()"#;

/// Reads everything a test checks from the page in one evaluation.
const SNAPSHOT: &str = r#"(() => {
  const byId = id => document.getElementById(id);
  const box = el => {
    if (!el) return { present: false, shown: false, inView: false };
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    const shown = !el.closest('[hidden]') && style.display !== 'none' &&
      style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
    const inView = shown && r.left >= -0.5 && r.right <= innerWidth + 0.5 &&
      r.top < innerHeight && r.bottom > 0;
    return { present: true, shown, inView };
  };
  const flat = list => list.flatMap(p => Array.isArray(p) ? flat(p) : [[p.lat, p.lng]]);
  const status = byId('status');
  const result = {
    state: status ? (status.dataset.state ?? null) : null,
    statusText: status ? status.textContent.trim() : '',
    day: byId('day') ? byId('day').value : '',
    lastTime: byId('last-time') ? byId('last-time').textContent.trim() : '',
    lastAcc: byId('last-acc') ? byId('last-acc').textContent.trim() : '',
    boxes: {},
    markers: [],
    circles: [],
    lines: [],
    stops: [],
    points: [],
    popup: '',
    bounds: null,
    attribution: '',
    scrollWidth: document.documentElement ? document.documentElement.scrollWidth : 0,
    innerWidth: innerWidth,
    activeId: document.activeElement ? document.activeElement.id : '',
  };
  for (const id of ['status', 'last', 'last-time', 'last-acc', 'map', 'day', 'prev', 'next']) {
    result.boxes[id] = box(byId(id));
  }
  const map = window.atalayaMap;
  if (map && window.L) {
    const view = map.getBounds();
    map.eachLayer(layer => {
      const kind = layer.options ? layer.options.className : undefined;
      if (kind === 'stop-marker') {
        const p = layer.getLatLng();
        result.stops.push([p.lat, p.lng]);
      } else if (kind === 'fix-point') {
        const p = layer.getLatLng();
        result.points.push({ lat: p.lat, lon: p.lng, ts: layer.options.atalayaTs ?? null });
      }
      if (layer instanceof L.Marker) {
        const p = layer.getLatLng();
        result.markers.push([p.lat, p.lng]);
      } else if (layer instanceof L.Circle) {
        const p = layer.getLatLng();
        result.circles.push({ lat: p.lat, lon: p.lng, radius: layer.getRadius(),
          inView: view.contains(layer.getBounds()) });
      } else if (layer instanceof L.Polyline && !(layer instanceof L.Polygon)) {
        result.lines.push(flat(layer.getLatLngs()));
      }
    });
    result.bounds = { south: view.getSouth(), west: view.getWest(),
      north: view.getNorth(), east: view.getEast() };
  }
  const popup = document.querySelector('.leaflet-popup-content');
  result.popup = popup ? popup.textContent.trim() : '';
  const attribution = document.querySelector('.leaflet-control-attribution');
  result.attribution = attribution ? attribution.textContent : '';
  return result;
})()"#;

/// Dispatches a real click on the stop marker at `LAT`, `LON` or on the
/// point whose `atalayaTs` is `TS`, at the layer's position on the screen.
const CLICK_LAYER: &str = r#"(() => {
  const map = window.atalayaMap;
  if (!map || !window.L) return false;
  const near = (a, b) => Math.abs(a - b) < 1e-9;
  let found = null;
  map.eachLayer(layer => {
    const kind = layer.options ? layer.options.className : undefined;
    if (found) return;
    if (WANT === 'stop' && kind === 'stop-marker') {
      const p = layer.getLatLng();
      if (near(p.lat, LAT) && near(p.lng, LON)) found = layer;
    } else if (WANT === 'point' && kind === 'fix-point' && layer.options.atalayaTs === TS) {
      found = layer;
    }
  });
  if (!found || !found.getElement || !found.getElement()) return false;
  const at = map.latLngToContainerPoint(found.getLatLng());
  const box = map.getContainer().getBoundingClientRect();
  const init = { bubbles: true, cancelable: true, view: window,
    clientX: box.left + at.x, clientY: box.top + at.y };
  found.getElement().dispatchEvent(new MouseEvent('click', init));
  return true;
})()"#;

/// A point of one fix on the map.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
    pub ts: Option<i64>,
}

/// Whether an element exists, is shown and is inside the viewport.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Area {
    pub present: bool,
    pub shown: bool,
    pub in_view: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Circle {
    pub lat: f64,
    pub lon: f64,
    pub radius: f64,
    pub in_view: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Bounds {
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
}

impl Bounds {
    pub fn contains(&self, (lat, lon): (f64, f64)) -> bool {
        self.south <= lat && lat <= self.north && self.west <= lon && lon <= self.east
    }
}

/// What the page shows at one moment.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub state: Option<String>,
    pub status_text: String,
    pub day: String,
    pub last_time: String,
    pub last_acc: String,
    pub boxes: HashMap<String, Area>,
    pub markers: Vec<(f64, f64)>,
    pub circles: Vec<Circle>,
    pub lines: Vec<Vec<(f64, f64)>>,
    /// Stop markers (`className` `stop-marker`), at their positions.
    pub stops: Vec<(f64, f64)>,
    /// Points of fixes (`className` `fix-point`).
    pub points: Vec<Point>,
    /// The trimmed text of the open popup, or `''`.
    pub popup: String,
    pub bounds: Option<Bounds>,
    pub attribution: String,
    pub scroll_width: f64,
    pub inner_width: f64,
    pub active_id: String,
}

impl View {
    pub fn is(&self, state: &str) -> bool {
        self.state.as_deref() == Some(state)
    }

    pub fn shown(&self, id: &str) -> bool {
        self.boxes.get(id).is_some_and(|b| b.shown)
    }

    pub fn in_view(&self, id: &str) -> bool {
        self.boxes.get(id).is_some_and(|b| b.in_view)
    }

    /// No marker, circle, line, stop, point, popup, time or accuracy is
    /// shown.
    pub fn draws_nothing(&self) -> bool {
        self.markers.is_empty()
            && self.stops.is_empty()
            && self.points.is_empty()
            && self.popup.is_empty()
            && self.circles.is_empty()
            && self.lines.is_empty()
            && !self.shown("last")
            && !self.shown("last-time")
            && !self.shown("last-acc")
    }
}

/// What the device status block shows at one moment.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatusView {
    /// `data-state` of `#device-status`.
    pub state: Option<String>,
    /// The visible text of the block.
    pub text: String,
    /// The visible text of the whole page.
    pub page_text: String,
    /// The visible text of `#device-status-message`.
    pub message: String,
    /// The visible text of `#last-seen-text`.
    pub last_seen: String,
    /// The visible text of `#tracking`.
    pub tracking: String,
    pub boxes: HashMap<String, Area>,
    pub scroll_width: f64,
    pub inner_width: f64,
}

impl StatusView {
    pub fn is(&self, state: &str) -> bool {
        self.state.as_deref() == Some(state)
    }

    pub fn shown(&self, id: &str) -> bool {
        self.boxes.get(id).is_some_and(|b| b.shown)
    }

    pub fn in_view(&self, id: &str) -> bool {
        self.boxes.get(id).is_some_and(|b| b.in_view)
    }
}

/// What the test does with the page's requests to `/locations/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Sent to the server.
    Continue,
    /// Kept paused until the test releases it.
    Hold,
    /// Failed at the network level.
    Fail,
    /// Answered by the browser with this status and an empty body.
    Status(u16),
    /// Answered by the browser with this status and this JSON body.
    Json(u16, &'static str),
}

/// Standard base64 of `bytes`, for the bodies the browser answers itself.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A request the page made.
#[derive(Debug, Clone)]
pub struct Seen {
    pub url: String,
    pub method: String,
    pub resource_type: String,
    /// The request body, when it has one.
    pub post_data: Option<String>,
    /// When the browser paused it.
    pub at: Instant,
}

/// Reads the «Actualizar ahora» button and its indicator.
const REFRESH_SNAPSHOT: &str = r#"(() => {
  const button = document.getElementById('refresh');
  const status = document.getElementById('refresh-status');
  const shown = el => {
    if (!el) return false;
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return !el.closest('[hidden]') && style.display !== 'none' &&
      style.visibility !== 'hidden' && r.width > 0 && r.height > 0;
  };
  const inView = el => {
    if (!shown(el)) return false;
    const r = el.getBoundingClientRect();
    return r.left >= -0.5 && r.right <= innerWidth + 0.5 && r.top < innerHeight && r.bottom > 0;
  };
  return {
    buttonPresent: !!button,
    buttonText: button ? button.textContent.trim() : '',
    buttonShown: shown(button),
    buttonInView: inView(button),
    buttonDisabled: button ? button.disabled : false,
    state: status ? (status.dataset.state ?? null) : null,
    text: status ? status.textContent.trim() : '',
    statusShown: shown(status),
    scrollWidth: document.documentElement ? document.documentElement.scrollWidth : 0,
    innerWidth: innerWidth,
  };
})()"#;

/// What the «Actualizar ahora» button and its indicator show at one moment.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RefreshView {
    pub button_present: bool,
    pub button_text: String,
    pub button_shown: bool,
    pub button_in_view: bool,
    pub button_disabled: bool,
    /// `data-state` of `#refresh-status`.
    pub state: Option<String>,
    /// The text of `#refresh-status`.
    pub text: String,
    pub status_shown: bool,
    pub scroll_width: f64,
    pub inner_width: f64,
}

impl RefreshView {
    pub fn is(&self, state: &str) -> bool {
        self.state.as_deref() == Some(state)
    }

    /// The button is shown and can be pressed.
    pub fn usable(&self) -> bool {
        self.button_shown && !self.button_disabled
    }
}

/// A paused `/locations/` request.
#[derive(Debug, Clone)]
pub struct Held {
    pub request_id: String,
    pub network_id: Option<String>,
    pub url: String,
}

pub struct Browser {
    child: Child,
    commands: std::io::PipeWriter,
    messages: Receiver<Value>,
    next_id: u64,
    replies: HashMap<u64, Value>,
    session: String,
    panel_host: String,
    pub rule: Rule,
    /// Rules for other path prefixes of the panel, checked before `rule`.
    routes: Vec<(String, Rule)>,
    /// Rules for one method and exactly one path (query aside), checked
    /// before `routes`.
    exact_routes: Vec<(String, String, Rule)>,
    /// Rules for exact panel paths (query included), checked before
    /// `routes`.
    exact: Vec<(String, Rule)>,
    /// The init script of the frozen clock, when one is installed.
    clock_script: Option<String>,
    pub seen: Vec<Seen>,
    pub held: Vec<Held>,
    finished: HashSet<String>,
    /// Panel requests sent on (not held) whose answer has not finished.
    in_flight: HashSet<String>,
    _profile: TempDir,
    _one: MutexGuard<'static, ()>,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `ATALAYA_TEST_BROWSER`, else the first known Chromium on `PATH`.
fn browser_binary() -> std::path::PathBuf {
    if let Some(path) = std::env::var_os("ATALAYA_TEST_BROWSER") {
        return path.into();
    }
    let names = [
        "chromium",
        "chromium-browser",
        "google-chrome",
        "google-chrome-stable",
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    panic!(
        "no Chromium found: install chromium or google-chrome, or set ATALAYA_TEST_BROWSER \
         to the browser binary"
    );
}

/// The host (with port) and the path (with query) of an `http(s)` URL.
pub fn host_and_path(url: &str) -> (&str, &str) {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);
    match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "/"),
    }
}

impl Browser {
    /// Starts the browser and opens one page whose panel is at `panel_port`
    /// on the loopback interface, with the clock starting at `NOW_MS` and
    /// advancing with real time.
    pub fn launch(panel_port: u16) -> Self {
        let mut browser = Self::start(panel_port);
        browser.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source": FIXED_CLOCK.replace("NOW_MS", &NOW_MS.to_string())}),
        );
        browser
    }

    /// Like `launch`, with the clock frozen at `now` (Unix ms) until the
    /// test calls `set_clock`.
    pub fn launch_frozen(panel_port: u16, now: i64) -> Self {
        let mut browser = Self::start(panel_port);
        browser.set_clock(now);
        browser
    }

    /// Sets the frozen clock to `now`, both for the current page and for
    /// every page opened later.
    pub fn set_clock(&mut self, now: i64) {
        if let Some(identifier) = self.clock_script.take() {
            self.call(
                "Page.removeScriptToEvaluateOnNewDocument",
                json!({"identifier": identifier}),
            );
        }
        let added = self.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source": FROZEN_CLOCK.replace("NOW_MS", &now.to_string())}),
        );
        self.clock_script = added["identifier"].as_str().map(str::to_string);
        self.eval(&format!(
            "globalThis.__atalayaClock ? (globalThis.__atalayaClock.set({now}), true) : false"
        ));
    }

    /// Applies `rule` to the panel requests whose path starts with `prefix`
    /// (for example `/status/`), instead of sending them to the server.
    pub fn route(&mut self, prefix: &str, rule: Rule) {
        self.routes.retain(|(known, _)| known != prefix);
        self.routes.push((prefix.to_string(), rule));
    }

    /// Applies `rule` to the panel requests whose path (query included) is
    /// exactly `path`, before any prefix rule.
    pub fn route_exact(&mut self, path: &str, rule: Rule) {
        self.exact.retain(|(known, _)| known != path);
        self.exact.push((path.to_string(), rule));
    }

    /// Applies `rule` to the panel requests with `method` whose path, query
    /// aside, is exactly `path`; checked before the prefix rules.
    pub fn route_method_exact(&mut self, method: &str, path: &str, rule: Rule) {
        self.exact_routes
            .retain(|(known_method, known, _)| known_method != method || known != path);
        self.exact_routes
            .push((method.to_string(), path.to_string(), rule));
    }

    /// Removes every rule set with `route_exact`.
    pub fn clear_exact_routes(&mut self) {
        self.exact_routes.clear();
    }

    /// Sets the time zone of the page (an IANA name such as `UTC`).
    pub fn set_timezone(&mut self, zone: &str) {
        self.call("Emulation.setTimezoneOverride", json!({"timezoneId": zone}));
    }

    /// The number of requests the page made to the panel whose path starts
    /// with `prefix`.
    pub fn requests_to(&self, prefix: &str) -> usize {
        self.seen
            .iter()
            .filter(|seen| {
                let (host, path) = host_and_path(&seen.url);
                host == self.panel_host && path.starts_with(prefix)
            })
            .count()
    }

    /// The requests the page made to the panel with `method` and exactly
    /// `path` (query included).
    pub fn requests(&self, method: &str, path: &str) -> Vec<Seen> {
        self.seen
            .iter()
            .filter(|seen| {
                let (host, seen_path) = host_and_path(&seen.url);
                host == self.panel_host && seen.method == method && seen_path == path
            })
            .cloned()
            .collect()
    }

    /// Emulates the browser going offline (`true`) or back online.
    pub fn set_offline(&mut self, offline: bool) {
        self.call(
            "Network.emulateNetworkConditions",
            json!({
                "offline": offline, "latency": 0,
                "downloadThroughput": -1, "uploadThroughput": -1,
            }),
        );
    }

    /// Reloads the page.
    pub fn reload(&mut self) {
        self.call("Page.reload", json!({}));
    }

    /// What the «Actualizar ahora» button and its indicator show now; `None`
    /// before the page has loaded.
    pub fn refresh_view(&mut self) -> Option<RefreshView> {
        let value = self.eval(REFRESH_SNAPSHOT)?;
        serde_json::from_value(value).ok()
    }

    /// Polls every 50 ms until `done` holds for the refresh view, failing
    /// after `deadline`.
    pub fn wait_refresh_for(
        &mut self,
        what: &str,
        deadline: Duration,
        done: impl Fn(&RefreshView) -> bool,
    ) -> RefreshView {
        let deadline = Instant::now() + deadline;
        let mut last = None;
        loop {
            if let Some(view) = self.refresh_view() {
                if done(&view) {
                    return view;
                }
                last = Some(view);
            }
            if Instant::now() >= deadline {
                panic!("the refresh indicator never showed {what}; last view: {last:#?}");
            }
            self.pump(Duration::from_millis(50));
        }
    }

    /// Waits up to `PAGE_DEADLINE` until the indicator is in `state`.
    pub fn wait_refresh(&mut self, state: &str) -> RefreshView {
        self.wait_refresh_for(&format!("state {state}"), PAGE_DEADLINE, |view| {
            view.is(state)
        })
    }

    /// Polls the page for `duration`, returning every view seen.
    pub fn watch(&mut self, duration: Duration) -> Vec<(View, RefreshView)> {
        let deadline = Instant::now() + duration;
        let mut views = Vec::new();
        while Instant::now() < deadline {
            if let (Some(view), Some(refresh)) = (self.view(), self.refresh_view()) {
                views.push((view, refresh));
            }
            self.pump(Duration::from_millis(250));
        }
        views
    }

    fn start(panel_port: u16) -> Self {
        let one = ONE_BROWSER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let profile = TempDir::new().unwrap();
        let (browser_reads, commands) = std::io::pipe().unwrap();
        let (replies_reader, browser_writes) = std::io::pipe().unwrap();
        let (read_fd, write_fd) = (browser_reads.as_raw_fd(), browser_writes.as_raw_fd());

        let mut command = Command::new(browser_binary());
        command
            .args([
                "--headless=new",
                "--no-sandbox",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--remote-debugging-pipe",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--disable-background-networking",
                "--disable-sync",
            ])
            .arg(format!("--user-data-dir={}", profile.path().display()))
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: only `dup2`, which is async-signal-safe, runs between fork
        // and exec. The pipe ends go through high descriptors first, so that
        // moving one to 3 or 4 never closes the other.
        unsafe {
            command.pre_exec(move || {
                if dup2(read_fd, 200) < 0
                    || dup2(write_fd, 201) < 0
                    || dup2(200, 3) < 0
                    || dup2(201, 4) < 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().expect("the browser starts");
        drop(browser_reads);
        drop(browser_writes);

        let (sender, messages) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(replies_reader);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                match reader.read_until(0, &mut buffer) {
                    Ok(0) | Err(_) => return,
                    Ok(_) => {}
                }
                if buffer.last() == Some(&0) {
                    buffer.pop();
                }
                let Ok(message) = serde_json::from_slice::<Value>(&buffer) else {
                    continue;
                };
                if sender.send(message).is_err() {
                    return;
                }
            }
        });

        let mut browser = Self {
            child,
            commands,
            messages,
            next_id: 0,
            replies: HashMap::new(),
            session: String::new(),
            panel_host: format!("127.0.0.1:{panel_port}"),
            rule: Rule::Continue,
            routes: Vec::new(),
            exact_routes: Vec::new(),
            exact: Vec::new(),
            clock_script: None,
            seen: Vec::new(),
            held: Vec::new(),
            finished: HashSet::new(),
            in_flight: HashSet::new(),
            _profile: profile,
            _one: one,
        };
        let target = browser.call_browser("Target.createTarget", json!({"url": "about:blank"}));
        let target_id = target["targetId"]
            .as_str()
            .expect("a target id")
            .to_string();
        let attached = browser.call_browser(
            "Target.attachToTarget",
            json!({"targetId": target_id, "flatten": true}),
        );
        browser.session = attached["sessionId"]
            .as_str()
            .expect("a session id")
            .to_string();
        browser.call("Page.enable", json!({}));
        browser.call("Network.enable", json!({}));
        browser.call(
            "Emulation.setTimezoneOverride",
            json!({"timezoneId": "Europe/Madrid"}),
        );
        browser.call(
            "Fetch.enable",
            json!({"patterns": [{"urlPattern": "*", "requestStage": "Request"}]}),
        );
        browser
    }

    /// The panel origin, `http://127.0.0.1:<port>`.
    pub fn origin(&self) -> String {
        format!("http://{}", self.panel_host)
    }

    pub fn panel_host(&self) -> &str {
        &self.panel_host
    }

    /// Sets the viewport to `width` × `height` CSS pixels.
    pub fn viewport(&mut self, width: u32, height: u32) {
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false}),
        );
    }

    /// Opens `path` of the panel.
    pub fn open(&mut self, path: &str) {
        let url = format!("{}{path}", self.origin());
        self.call("Page.navigate", json!({"url": url}));
    }

    fn write(&mut self, message: Value) {
        let mut bytes = serde_json::to_vec(&message).unwrap();
        bytes.push(0);
        self.commands
            .write_all(&bytes)
            .expect("the browser reads its pipe");
    }

    /// Sends a command to the page session without waiting for its reply.
    fn post(&mut self, method: &str, params: Value) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let session = self.session.clone();
        self.write(json!({"id": id, "method": method, "params": params, "sessionId": session}));
        id
    }

    /// Sends a command to the browser itself, while it starts.
    fn call_browser(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.write(json!({"id": id, "method": method, "params": params}));
        self.reply_within(id, method, STARTUP_DEADLINE)
    }

    /// Sends a command to the page session and returns its result.
    pub fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.post(method, params);
        self.reply_to(id, method)
    }

    fn reply_to(&mut self, id: u64, method: &str) -> Value {
        self.reply_within(id, method, PAGE_DEADLINE)
    }

    fn reply_within(&mut self, id: u64, method: &str, within: Duration) -> Value {
        let deadline = Instant::now() + within;
        loop {
            if let Some(reply) = self.replies.remove(&id) {
                if let Some(error) = reply.get("error") {
                    panic!("{method} failed: {error}");
                }
                return reply["result"].clone();
            }
            if !self.handle_next(deadline) {
                panic!("no reply to {method} within {within:?}");
            }
        }
    }

    /// Handles the next message; `false` when none came before `deadline`.
    fn handle_next(&mut self, deadline: Instant) -> bool {
        let wait = deadline.saturating_duration_since(Instant::now());
        let message = match self.messages.recv_timeout(wait) {
            Ok(message) => message,
            Err(RecvTimeoutError::Timeout) => return false,
            Err(RecvTimeoutError::Disconnected) => panic!("the browser closed its pipe"),
        };
        if let Some(id) = message.get("id").and_then(Value::as_u64) {
            self.replies.insert(id, message);
            return true;
        }
        let params = &message["params"];
        match message["method"].as_str().unwrap_or_default() {
            "Fetch.requestPaused" => self.paused(params.clone()),
            "Network.loadingFinished" | "Network.loadingFailed" => {
                if let Some(id) = params["requestId"].as_str() {
                    self.in_flight.remove(id);
                    self.finished.insert(id.to_string());
                }
            }
            _ => {}
        }
        true
    }

    fn paused(&mut self, params: Value) {
        let request_id = params["requestId"].as_str().unwrap_or_default().to_string();
        let url = params["request"]["url"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let method = params["request"]["method"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        self.seen.push(Seen {
            url: url.clone(),
            method: method.clone(),
            resource_type: params["resourceType"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            post_data: params["request"]["postData"].as_str().map(str::to_string),
            at: Instant::now(),
        });
        let (host, path) = host_and_path(&url);
        let bare = path.split('?').next().unwrap_or_default();
        let routed = self
            .exact
            .iter()
            .find(|(exact, _)| path == exact.as_str())
            .map(|(_, rule)| *rule)
            .or_else(|| {
                self.exact_routes
                    .iter()
                    .find(|(known_method, known, _)| *known_method == method && known == bare)
                    .map(|(_, _, rule)| *rule)
            })
            .or_else(|| {
                self.routes
                    .iter()
                    .find(|(prefix, _)| path.starts_with(prefix.as_str()))
                    .map(|(_, rule)| *rule)
            });
        let rule = if host != self.panel_host {
            None
        } else if routed.is_some() {
            routed
        } else if path.starts_with("/locations/") {
            Some(self.rule)
        } else {
            Some(Rule::Continue)
        };
        if let (Some(rule), Some(network_id)) = (rule, params["networkId"].as_str())
            && rule != Rule::Hold
            && !self.finished.contains(network_id)
        {
            self.in_flight.insert(network_id.to_string());
        }
        match rule {
            None => self.fulfil(&request_id, 200),
            Some(Rule::Continue) => self.resume(&request_id),
            Some(Rule::Hold) => self.held.push(Held {
                request_id,
                network_id: params["networkId"].as_str().map(str::to_string),
                url,
            }),
            Some(Rule::Fail) => {
                self.post(
                    "Fetch.failRequest",
                    json!({"requestId": request_id, "errorReason": "Failed"}),
                );
            }
            Some(Rule::Status(code)) => self.fulfil(&request_id, code),
            Some(Rule::Json(code, body)) => {
                self.post(
                    "Fetch.fulfillRequest",
                    json!({
                        "requestId": request_id, "responseCode": code,
                        "responseHeaders": [
                            {"name": "content-type", "value": "application/json"},
                        ],
                        "body": base64(body.as_bytes()),
                    }),
                );
            }
        }
    }

    fn resume(&mut self, request_id: &str) {
        self.post("Fetch.continueRequest", json!({"requestId": request_id}));
    }

    fn fulfil(&mut self, request_id: &str, code: u16) {
        self.post(
            "Fetch.fulfillRequest",
            json!({"requestId": request_id, "responseCode": code, "responseHeaders": [], "body": ""}),
        );
    }

    /// Handles events for `duration`.
    pub fn pump(&mut self, duration: Duration) {
        let deadline = Instant::now() + duration;
        while self.handle_next(deadline) {}
    }

    /// Waits until `count` `/locations/` requests are held.
    pub fn wait_held(&mut self, count: usize) {
        let deadline = Instant::now() + PAGE_DEADLINE;
        while self.held.len() < count {
            if !self.handle_next(deadline) {
                panic!("{count} held requests expected, got {:?}", self.held);
            }
        }
    }

    /// Sends every held request whose URL contains `text` to the server (the
    /// fixes and the stops of one day share the query string), and returns
    /// once their responses have reached the page and the page has had time
    /// to handle them.
    pub fn release(&mut self, text: &str) {
        let (released, kept): (Vec<Held>, Vec<Held>) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|held| held.url.contains(text));
        self.held = kept;
        assert!(
            !released.is_empty(),
            "no held request contains {text}: {:?}",
            self.held
        );
        for held in &released {
            self.resume(&held.request_id);
        }
        let deadline = Instant::now() + PAGE_DEADLINE;
        for held in &released {
            if let Some(network_id) = &held.network_id {
                while !self.finished.contains(network_id) {
                    if !self.handle_next(deadline) {
                        panic!("the released request {} did not finish", held.url);
                    }
                }
            }
        }
        self.settle();
    }

    /// Lets the page run its pending tasks (a response being parsed).
    pub fn settle(&mut self) {
        self.wait_real(300);
    }

    /// Waits `ms` of real time inside the page, with the real `setTimeout`
    /// also under the manual clock, handling events meanwhile.
    fn wait_real(&mut self, ms: u64) {
        let id = self.post(
            "Runtime.evaluate",
            json!({
                "expression": format!(
                    "new Promise(done => ((globalThis.__atalayaClock && \
                     globalThis.__atalayaClock.realSetTimeout) || setTimeout)(done, {ms}))"
                ),
                "awaitPromise": true,
            }),
        );
        self.reply_to(id, "Runtime.evaluate");
        self.pump(Duration::from_millis(5));
    }

    /// Like `launch`, with the manual clock at `now` (Unix ms): the page's
    /// time and its timers of 1 s or more move only through `advance`, and
    /// the tab is visible until `set_visible(false)`.
    pub fn launch_manual(panel_port: u16, now: i64) -> Self {
        let mut browser = Self::start(panel_port);
        browser.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source": MANUAL_CLOCK.replace("NOW_MS", &now.to_string())}),
        );
        browser
    }

    /// Waits until every request the page started has been answered (held
    /// ones aside) and the page has handled the answers.
    pub fn quiet(&mut self) {
        let deadline = Instant::now() + PAGE_DEADLINE;
        loop {
            self.wait_real(30);
            if self.in_flight.is_empty() {
                return;
            }
            while !self.in_flight.is_empty() {
                if !self.handle_next(deadline) {
                    panic!("requests never finished: {:?}", self.in_flight);
                }
            }
            self.settle();
        }
    }

    /// Moves the manual clock forward by `by`, running every timer due on
    /// the way in order and letting the requests each one starts finish
    /// before the next one runs.
    pub fn advance(&mut self, by: Duration) {
        let now = self
            .eval("globalThis.__atalayaClock.now()")
            .and_then(|now| now.as_f64())
            .expect("the manual clock is installed") as i64;
        let target = now + by.as_millis() as i64;
        while self.eval(&format!("globalThis.__atalayaClock.runNext({target})"))
            == Some(Value::Bool(true))
        {
            self.quiet();
        }
        self.eval(&format!("globalThis.__atalayaClock.set({target})"));
        self.quiet();
    }

    /// Makes the tab visible or hidden, as the page sees it through
    /// `visibilitychange`, and lets the page handle it.
    pub fn set_visible(&mut self, visible: bool) {
        let state = if visible { "visible" } else { "hidden" };
        assert_eq!(
            self.eval(&format!(
                "(globalThis.__atalayaVisibility.set('{state}'), true)"
            )),
            Some(Value::Bool(true)),
            "the manual clock is installed"
        );
        self.quiet();
    }

    /// Evaluates `expression` in the page; `None` when it throws.
    pub fn eval(&mut self, expression: &str) -> Option<Value> {
        let result = self.call(
            "Runtime.evaluate",
            json!({"expression": expression, "returnByValue": true}),
        );
        if result.get("exceptionDetails").is_some() {
            return None;
        }
        result["result"].get("value").cloned()
    }

    /// What the page shows now; `None` before the page has loaded.
    pub fn view(&mut self) -> Option<View> {
        let value = self.eval(SNAPSHOT)?;
        serde_json::from_value(value).ok()
    }

    /// Polls every 50 ms until `done` holds for the view, failing after
    /// `PAGE_DEADLINE`.
    pub fn wait_until(&mut self, what: &str, done: impl Fn(&View) -> bool) -> View {
        let deadline = Instant::now() + PAGE_DEADLINE;
        let mut last = None;
        loop {
            if let Some(view) = self.view() {
                if done(&view) {
                    return view;
                }
                last = Some(view);
            }
            if Instant::now() >= deadline {
                panic!("the page never showed {what}; last view: {last:#?}");
            }
            self.pump(Duration::from_millis(50));
        }
    }

    /// Waits until the page has a state that is not `loading`.
    pub fn wait_loaded(&mut self) -> View {
        self.wait_until("a loaded state", |view| {
            view.state.is_some() && !view.is("loading")
        })
    }

    /// What the device status block shows now; `None` before the page has
    /// loaded.
    pub fn status_view(&mut self) -> Option<StatusView> {
        let value = self.eval(STATUS_SNAPSHOT)?;
        serde_json::from_value(value).ok()
    }

    /// Polls every 50 ms until `done` holds for the status view, failing
    /// after `deadline`.
    pub fn wait_status_for(
        &mut self,
        what: &str,
        deadline: Duration,
        done: impl Fn(&StatusView) -> bool,
    ) -> StatusView {
        let deadline = Instant::now() + deadline;
        let mut last = None;
        loop {
            if let Some(view) = self.status_view() {
                if done(&view) {
                    return view;
                }
                last = Some(view);
            }
            if Instant::now() >= deadline {
                panic!("the status block never showed {what}; last view: {last:#?}");
            }
            self.pump(Duration::from_millis(50));
        }
    }

    /// Waits until the status block has a state that is not `loading`.
    pub fn wait_status_loaded(&mut self) -> StatusView {
        self.wait_status_for("a loaded state", PAGE_DEADLINE, |view| {
            view.state.is_some() && !view.is("loading")
        })
    }

    /// Waits up to 3 s (the page re-renders every second) until
    /// `#last-seen-text` shows exactly `text`.
    pub fn wait_last_seen(&mut self, text: &str) -> StatusView {
        self.wait_status_for(
            &format!("last seen {text:?}"),
            Duration::from_secs(3),
            |view| view.last_seen == text,
        )
    }

    /// Clicks the stop marker at `lat`, `lon` as a pointer would.
    pub fn click_stop(&mut self, lat: f64, lon: f64) {
        let script = CLICK_LAYER
            .replace("WANT", "'stop'")
            .replace("LAT", &format!("{lat:?}"))
            .replace("LON", &format!("{lon:?}"))
            .replace("TS", "null");
        assert_eq!(
            self.eval(&script),
            Some(Value::Bool(true)),
            "a stop marker at {lat}, {lon} exists"
        );
        self.settle();
    }

    /// Clicks the point of the fix with `ts` as a pointer would.
    pub fn click_point(&mut self, ts: i64) {
        let script = CLICK_LAYER
            .replace("WANT", "'point'")
            .replace("LAT", "null")
            .replace("LON", "null")
            .replace("TS", &ts.to_string());
        assert_eq!(
            self.eval(&script),
            Some(Value::Bool(true)),
            "a point with ts {ts} exists"
        );
        self.settle();
    }

    /// Picks `date` (`YYYY-MM-DD`) in the date control, as a user would.
    pub fn pick(&mut self, date: &str) {
        let script = format!(
            "(() => {{ const day = document.getElementById('day'); day.value = '{date}'; \
             day.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()"
        );
        assert_eq!(self.eval(&script), Some(Value::Bool(true)), "#day exists");
    }

    /// Clicks the element with `id`.
    pub fn click(&mut self, id: &str) {
        let script = format!(
            "(() => {{ const el = document.getElementById('{id}'); if (!el) return false; \
             el.click(); return true; }})()"
        );
        assert_eq!(self.eval(&script), Some(Value::Bool(true)), "#{id} exists");
    }

    fn key(&mut self, key: &str, code: u32, text: Option<&str>) {
        let mut down = json!({
            "type": "keyDown", "key": key, "code": key,
            "windowsVirtualKeyCode": code, "nativeVirtualKeyCode": code,
        });
        if let Some(text) = text {
            down["text"] = Value::from(text);
        }
        self.call("Input.dispatchKeyEvent", down);
        self.call(
            "Input.dispatchKeyEvent",
            json!({
                "type": "keyUp", "key": key, "code": key,
                "windowsVirtualKeyCode": code, "nativeVirtualKeyCode": code,
            }),
        );
    }

    /// Presses Tab until the element with `id` has the focus (at most 20
    /// times), then Enter: the control is used with the keyboard only.
    pub fn press_with_keyboard(&mut self, id: &str) {
        self.tab_to(id);
        self.press_enter();
    }

    /// Presses Tab until the element with `id` has the focus; fails after 20
    /// presses.
    pub fn tab_to(&mut self, id: &str) {
        let focused = |browser: &mut Self| {
            browser.eval("document.activeElement ? document.activeElement.id : ''")
                == Some(Value::from(id))
        };
        let mut presses = 0;
        while !focused(self) {
            assert!(presses < 20, "#{id} never got the focus with Tab");
            self.key("Tab", 9, None);
            presses += 1;
        }
    }

    /// Presses Enter on the focused element.
    pub fn press_enter(&mut self) {
        self.key("Enter", 13, Some("\r"));
    }

    /// Presses Space on the focused element.
    pub fn press_space(&mut self) {
        let down = json!({
            "type": "keyDown", "key": " ", "code": "Space", "text": " ",
            "windowsVirtualKeyCode": 32, "nativeVirtualKeyCode": 32,
        });
        self.call("Input.dispatchKeyEvent", down);
        self.call(
            "Input.dispatchKeyEvent",
            json!({
                "type": "keyUp", "key": " ", "code": "Space",
                "windowsVirtualKeyCode": 32, "nativeVirtualKeyCode": 32,
            }),
        );
    }
}

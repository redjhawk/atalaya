//! `GET /map/{device}` and its files on the panel: the page and everything it
//! loads come from the binary itself, and none of it exists on the device API.

mod common;

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use tempfile::TempDir;

/// The `src` of every `<script>` and the `href` of every
/// `<link rel="stylesheet">` of `html`, in document order.
fn page_files(html: &str) -> (Vec<String>, Vec<String>) {
    let mut scripts = Vec::new();
    let mut styles = Vec::new();
    for tag in html.split('<').skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        let name = tag.split_whitespace().next().unwrap_or_default();
        if name.eq_ignore_ascii_case("script") {
            scripts.extend(attribute(tag, "src"));
        } else if name.eq_ignore_ascii_case("link")
            && attribute(tag, "rel").as_deref() == Some("stylesheet")
        {
            styles.extend(attribute(tag, "href"));
        }
    }
    (scripts, styles)
}

/// The double-quoted value of `name` in the inside of a tag.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let pattern = format!("{name}=\"");
    let start = tag
        .match_indices(&pattern)
        .find(|(at, _)| *at == 0 || tag[..*at].ends_with(char::is_whitespace))?
        .0
        + pattern.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_string())
}

/// Same origin: an absolute path, not a scheme-relative URL, with no scheme.
fn same_origin(path: &str) -> bool {
    path.starts_with('/') && !path.starts_with("//") && !path.contains("://")
}

/// `dev-a` enrolled with `FP_A` and one fix.
async fn given_dev_a() -> Db {
    let db = Db::migrated().await;
    db.cli().enrol("dev-a", NAME, FP_A);
    let fix = fixes_only(&[json!({
        "id": "fix-0001", "lat": 0.001, "lon": 0.001, "acc": 10.0,
        "ts": 1700000001000_i64, "prov": "gps"
    })]);
    let status = post_fix(&db.device_router(), "dev-a", Some(FP_A), &fix).await;
    assert_eq!(status, StatusCode::OK, "the fix must be stored");
    db
}

/// TC-013
#[tokio::test]
async fn tc_013_the_panel_serves_the_map_page_and_its_files_from_its_own_origin() {
    let db = given_dev_a().await;
    let panel = db.panel_router();

    let page = reply(&panel, get("/map/dev-a", &[])).await;
    let (scripts, styles) = page_files(&page.text());
    let mut problems = Vec::new();
    if page.status != StatusCode::OK
        || !page
            .content_type
            .as_deref()
            .is_some_and(|value| value.starts_with("text/html"))
    {
        problems.push(format!("page: {} {:?}", page.status, page.content_type));
    }
    if scripts.is_empty() || styles.is_empty() {
        problems.push(format!(
            "page references scripts {scripts:?} and styles {styles:?}"
        ));
    }
    let mut leaflet_css = false;
    let mut leaflet_js = false;
    for (path, kind) in scripts
        .iter()
        .map(|path| (path, "javascript"))
        .chain(styles.iter().map(|path| (path, "text/css")))
    {
        if !same_origin(path) {
            problems.push(format!("{path} is not same-origin"));
            continue;
        }
        let file = reply(&panel, get(path, &[])).await;
        let type_ok = file.content_type.as_deref().is_some_and(|value| {
            if kind == "text/css" {
                value.starts_with("text/css")
            } else {
                value.contains("javascript")
            }
        });
        if file.status != StatusCode::OK || file.body.is_empty() || !type_ok {
            problems.push(format!(
                "{path}: {} {:?} {} bytes",
                file.status,
                file.content_type,
                file.body.len()
            ));
        }
        let text = file.text();
        leaflet_css |= kind == "text/css" && text.contains(".leaflet-container");
        leaflet_js |= kind == "javascript" && text.contains("Leaflet");
    }
    if !leaflet_css || !leaflet_js {
        problems.push(format!(
            "Leaflet stylesheet found: {leaflet_css}, Leaflet script found: {leaflet_js}"
        ));
    }

    assert!(problems.is_empty(), "{problems:#?}");
}

/// TC-015
#[tokio::test]
async fn tc_015_the_fixes_route_the_map_page_and_its_files_do_not_exist_on_the_device_api() {
    let db = given_dev_a().await;
    let page = reply(&db.panel_router(), get("/map/dev-a", &[])).await;
    let (scripts, styles) = page_files(&page.text());
    assert!(
        !scripts.is_empty() && !styles.is_empty(),
        "the panel page must list its files: {} {}",
        page.status,
        page.text()
    );
    let mut paths = vec![
        "/locations/dev-a?from=0&to=1800000000000".to_string(),
        "/map/dev-a".to_string(),
    ];
    paths.extend(scripts);
    paths.extend(styles);
    let device = db.device_router();

    let mut found = Vec::new();
    for path in &paths {
        for headers in [&[][..], &[(HEADER, FP_A)][..]] {
            let reply = reply(&device, get(path, headers)).await;
            if reply.status != StatusCode::NOT_FOUND {
                found.push((path.clone(), headers.len(), reply.status));
            }
        }
    }

    assert!(found.is_empty(), "served on the device API: {found:#?}");
}

/// The copied binary, running in its own directory; killed on drop.
struct CopiedServer {
    child: Child,
}

impl Drop for CopiedServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts `binary` in `dir` with the database inside `dir` and returns once
/// it has logged its start line.
fn start_copied(binary: &Path, dir: &Path, device_port: u16, panel_port: u16) -> CopiedServer {
    let mut command = Command::new(binary);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("ATALAYA_") {
            command.env_remove(name);
        }
    }
    command
        .current_dir(dir)
        .env("ATALAYA_DATABASE_PATH", dir.join("atalaya.db"))
        .env("ATALAYA_DEVICE_PORT", device_port.to_string())
        .env("ATALAYA_PANEL_PORT", panel_port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    // A binary that was just written can be "busy" for a moment while another
    // test thread forks; retrying is the documented way around it.
    let mut child = None;
    for _ in 0..50 {
        match command.spawn() {
            Ok(started) => {
                child = Some(started);
                break;
            }
            Err(error) if error.raw_os_error() == Some(26) => {
                std::thread::yield_now();
            }
            Err(error) => panic!("the copied binary starts: {error}"),
        }
    }
    let mut child = child.expect("the copied binary starts");
    let stderr = child.stderr.take().unwrap();
    let (first, line) = mpsc::channel();
    std::thread::spawn(move || {
        let mut lines = BufReader::new(stderr).lines();
        if let Some(Ok(text)) = lines.next() {
            let _ = first.send(text);
        }
        for _ in lines {}
    });
    let server = CopiedServer { child };
    line.recv_timeout(DEADLINE)
        .expect("the copied server logs its start line");
    server
}

/// TC-014
#[test]
fn tc_014_the_binary_alone_in_an_empty_directory_serves_the_page_and_its_files() {
    let dir = TempDir::new().unwrap();
    let binary: PathBuf = dir.path().join("atalaya-server");
    std::fs::copy(env!("CARGO_BIN_EXE_atalaya-server"), &binary).unwrap();
    let (device_port, panel_port) = (free_port(), free_port());
    let server = start_copied(&binary, dir.path(), device_port, panel_port);
    let panel: SocketAddr = ([127, 0, 0, 1], panel_port).into();

    let mut problems = Vec::new();
    let (status, page) = exchange_over_tcp_blocking(panel, "GET", "/map/dev-a", &[], "");
    if status != "HTTP/1.1 200 OK" || page.is_empty() {
        problems.push(format!("/map/dev-a: {status}, {} bytes", page.len()));
    }
    let (scripts, styles) = page_files(&String::from_utf8_lossy(&page));
    if scripts.is_empty() || styles.is_empty() {
        problems.push(format!(
            "page references scripts {scripts:?} and styles {styles:?}"
        ));
    }
    for path in scripts.iter().chain(&styles) {
        let (status, body) = exchange_over_tcp_blocking(panel, "GET", path, &[], "");
        if status != "HTTP/1.1 200 OK" || body.is_empty() {
            problems.push(format!("{path}: {status}, {} bytes", body.len()));
        }
    }
    drop(server);
    let allowed = [
        "atalaya-server",
        "atalaya.db",
        "atalaya.db-wal",
        "atalaya.db-shm",
    ];
    for entry in std::fs::read_dir(dir.path()).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if !allowed.contains(&name.as_str()) {
            problems.push(format!("unexpected file in the directory: {name}"));
        }
    }

    assert!(problems.is_empty(), "{problems:#?}");
}

/// TC-027
#[test]
fn tc_027_the_readme_documents_the_fixes_route_and_the_map_page() {
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
        .expect("server/README.md exists");

    let missing: Vec<&str> = [
        "/locations/{device}",
        "/map/{device}",
        "from",
        "to",
        "\"fixes\"",
        "400",
        "404",
        "503",
    ]
    .into_iter()
    .filter(|text| !readme.contains(text))
    .collect();

    assert!(
        missing.is_empty(),
        "the README does not mention {missing:?}"
    );
}

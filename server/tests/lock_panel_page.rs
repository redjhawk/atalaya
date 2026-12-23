//! `GET /lock/{device}` and its files on the panel (#130): the page comes
//! from the binary with the map page's headers, and none of it exists on the
//! device API. TC-014..TC-017. The links of TC-018 and TC-019 are built by
//! the page scripts, so they are checked in `lock_panel_browser.rs`.

mod common;

use axum::http::StatusCode;
use common::*;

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

/// The text between `<title>` and `</title>`.
fn title(html: &str) -> String {
    let start = html.find("<title>").map(|at| at + "<title>".len());
    let end = html.find("</title>");
    match (start, end) {
        (Some(start), Some(end)) if start <= end => html[start..end].to_string(),
        _ => String::new(),
    }
}

/// Same origin: an absolute path, not a scheme-relative URL, with no scheme.
fn same_origin(path: &str) -> bool {
    path.starts_with('/') && !path.starts_with("//") && !path.contains("://")
}

async fn given_dev_test() -> Db {
    let db = Db::migrated().await;
    db.cli().enrol("dev-test", NAME, FP_A);
    db
}

/// TC-014
#[tokio::test]
async fn tc_014_the_lock_page_is_html_with_the_map_headers_and_own_files() {
    let db = given_dev_test().await;
    let panel = db.panel_router();
    let map = reply(&panel, get("/map/dev-test", &[])).await;

    let page = reply(&panel, get("/lock/dev-test", &[])).await;
    let html = page.text();
    let (scripts, styles) = page_files(&html);

    assert_eq!(
        (
            page.status,
            page.content_type.clone(),
            title(&html).contains("Bloqueo"),
            page.header("content-security-policy"),
            scripts.is_empty() || styles.is_empty(),
            scripts.iter().chain(&styles).all(|path| same_origin(path)),
            html.contains("<style"),
        ),
        (
            StatusCode::OK,
            Some("text/html; charset=utf-8".to_string()),
            true,
            map.header("content-security-policy"),
            false,
            true,
            false,
        ),
        "{html}"
    );
}

/// TC-014: the page shows the device id (set by its script into `#device`).
#[tokio::test]
async fn tc_014_the_lock_page_has_a_device_heading() {
    let db = given_dev_test().await;

    let page = reply(&db.panel_router(), get("/lock/dev-test", &[])).await;

    assert!(
        page.status == StatusCode::OK && page.text().contains("id=\"device\""),
        "{} {}",
        page.status,
        page.text()
    );
}

/// TC-015
#[tokio::test]
async fn tc_015_the_lock_page_files_are_served_with_their_types() {
    let db = given_dev_test().await;
    let panel = db.panel_router();

    let js = reply(&panel, get("/static/lock.js", &[])).await;
    let css = reply(&panel, get("/static/lock.css", &[])).await;
    let html = reply(&panel, get("/lock/dev-test", &[])).await.text();
    let (scripts, styles) = page_files(&html);

    assert_eq!(
        (
            js.status,
            js.content_type,
            js.body.is_empty(),
            css.status,
            css.content_type,
            css.body.is_empty(),
            scripts.contains(&"/static/lock.js".to_string()),
            styles.contains(&"/static/lock.css".to_string()),
        ),
        (
            StatusCode::OK,
            Some("text/javascript; charset=utf-8".to_string()),
            false,
            StatusCode::OK,
            Some("text/css; charset=utf-8".to_string()),
            false,
            true,
            true,
        )
    );
}

/// TC-016
#[tokio::test]
async fn tc_016_the_lock_page_and_its_files_do_not_exist_on_the_device_api() {
    let db = given_dev_test().await;
    // Given: the panel serves them.
    let panel = db.panel_router();
    for path in ["/lock/dev-test", "/static/lock.js", "/static/lock.css"] {
        assert_eq!(
            reply(&panel, get(path, &[])).await.status,
            StatusCode::OK,
            "{path} on the panel"
        );
    }
    let device = db.device_router();

    let mut found = Vec::new();
    for path in ["/lock/dev-test", "/static/lock.js", "/static/lock.css"] {
        for headers in [&[][..], &[(HEADER, FP_A)][..]] {
            let reply = reply(&device, get(path, headers)).await;
            if reply.status != StatusCode::NOT_FOUND {
                found.push((path, headers.len(), reply.status));
            }
        }
    }

    assert!(found.is_empty(), "served on the device API: {found:#?}");
}

/// TC-016: the device routes the page sits next to are not on the panel.
#[tokio::test]
async fn tc_016_the_device_routes_do_not_exist_on_the_panel() {
    let db = given_dev_test().await;
    let panel = db.panel_router();

    let mut found = Vec::new();
    for path in ["/lock-schedules/dev-test", "/commands/dev-test"] {
        let reply = reply(&panel, get(path, &[(HEADER, FP_A)])).await;
        if reply.status != StatusCode::NOT_FOUND {
            found.push((path, reply.status));
        }
    }

    assert!(found.is_empty(), "served on the panel: {found:#?}");
}

/// TC-017
#[tokio::test]
async fn tc_017_the_lock_page_is_served_for_an_unknown_device() {
    let db = given_dev_test().await;
    let panel = db.panel_router();
    let known = reply(&panel, get("/lock/dev-test", &[])).await;

    let unknown = reply(&panel, get("/lock/unknown-device", &[])).await;

    assert_eq!(
        (known.status, unknown.status, unknown.body == known.body),
        (StatusCode::OK, StatusCode::OK, true)
    );
}

//! `GET /anti-theft-mode/{device}` and its files on the panel (#242, server
//! part of #151): the page comes from the binary with the map page's
//! headers, and none of it exists on the device API. TC-034. The links of
//! TC-035 are built by the page scripts, so they are checked in
//! `anti_theft_alert_browser.rs`.

mod common;

use axum::http::StatusCode;
use common::*;

const PAGE: &str = "/anti-theft-mode/dev-test";
const FILES: [&str; 2] = ["/static/anti_theft.js", "/static/anti_theft.css"];

/// The text between `<title>` and `</title>`.
fn title(html: &str) -> String {
    let start = html.find("<title>").map(|at| at + "<title>".len());
    let end = html.find("</title>");
    match (start, end) {
        (Some(start), Some(end)) if start <= end => html[start..end].to_string(),
        _ => String::new(),
    }
}

async fn given_dev_test() -> Db {
    let db = Db::migrated().await;
    db.cli().enrol("dev-test", NAME, FP_A);
    db
}

/// TC-034
#[tokio::test]
async fn tc_034_the_page_is_html_titled_modo_antirrobo_with_the_map_headers() {
    let db = given_dev_test().await;
    let panel = db.panel_router();
    let map = reply(&panel, get("/map/dev-test", &[])).await;

    let page = reply(&panel, get(PAGE, &[])).await;
    let html = page.text();

    assert_eq!(
        (
            page.status,
            page.content_type.clone(),
            title(&html).contains("Modo antirrobo"),
            html.contains("id=\"device\""),
            page.header("content-security-policy"),
            page.header("x-content-type-options"),
            page.header("referrer-policy"),
            html.contains("<style"),
        ),
        (
            StatusCode::OK,
            Some("text/html; charset=utf-8".to_string()),
            true,
            true,
            map.header("content-security-policy"),
            map.header("x-content-type-options"),
            map.header("referrer-policy"),
            false,
        ),
        "{html}"
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_the_page_uses_its_own_files_from_the_panel() {
    let db = given_dev_test().await;
    let panel = db.panel_router();

    let html = reply(&panel, get(PAGE, &[])).await.text();
    let mut served = Vec::new();
    for path in FILES {
        let file = reply(&panel, get(path, &[])).await;
        served.push((
            path,
            html.contains(&format!("\"{path}\"")),
            file.status,
            file.body.is_empty(),
        ));
    }

    assert_eq!(
        served,
        FILES
            .iter()
            .map(|path| (*path, true, StatusCode::OK, false))
            .collect::<Vec<_>>()
    );
}

/// TC-034
#[tokio::test]
async fn tc_034_the_page_and_its_files_do_not_exist_on_the_device_api() {
    let db = given_dev_test().await;
    let device = db.device_router();

    let mut found = Vec::new();
    for path in [PAGE, FILES[0], FILES[1]] {
        for headers in [&[][..], &[(HEADER, FP_A)][..]] {
            let status = reply(&device, get(path, headers)).await.status;
            if status != StatusCode::NOT_FOUND {
                found.push((path, headers.len(), status));
            }
        }
    }

    assert_eq!(found, vec![]);
}

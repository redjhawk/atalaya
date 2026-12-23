//! `GET /call-policy/{device}` on the panel (#135): the static page, its
//! files, and the link to it on the map page. In process against one
//! temporary database.

mod common;

use axum::http::StatusCode;
use common::*;

/// `dev-a` enrolled with `FP_A`.
async fn given() -> Db {
    let db = Db::migrated().await;
    db.insert_device("dev-a", NAME, Some(FP_A), Some(now_ms()), None)
        .await;
    db
}

/// The literals of the page that are not set by its script.
const PAGE_TEXTS: [&str; 6] = [
    "Política de llamadas",
    "/map/",
    "Región por defecto",
    "Otros números permitidos",
    "Añadir",
    "Guardar",
];

/// The texts of `PAGE_TEXTS` missing from `body`.
fn missing(body: &str) -> Vec<&'static str> {
    PAGE_TEXTS
        .into_iter()
        .filter(|text| !body.contains(text))
        .collect()
}

/// TC-035
#[tokio::test]
async fn tc_035_the_page_is_html_with_its_labels_and_back_link() {
    let db = given().await;

    let page = reply(&db.panel_router(), get("/call-policy/dev-a", &[])).await;

    assert_eq!(
        (
            page.status,
            page.content_type
                .as_deref()
                .is_some_and(|value| value.starts_with("text/html")),
            missing(&page.text())
        ),
        (StatusCode::OK, true, vec![])
    );
}

/// TC-035
#[tokio::test]
async fn tc_035_the_page_is_served_for_an_unknown_device_too() {
    let db = given().await;

    let page = reply(&db.panel_router(), get("/call-policy/nope", &[])).await;

    assert_eq!(
        (page.status, missing(&page.text())),
        (StatusCode::OK, vec![])
    );
}

/// TC-035
#[tokio::test]
async fn tc_035_the_page_loads_its_script_and_style_from_the_panel() {
    let db = given().await;
    let panel = db.panel_router();

    let statuses = [
        reply(&panel, get("/static/call_policy.js", &[]))
            .await
            .status,
        reply(&panel, get("/static/call_policy.css", &[]))
            .await
            .status,
    ];
    let page = reply(&panel, get("/call-policy/dev-a", &[])).await.text();

    assert_eq!(
        (
            statuses,
            page.contains("/static/call_policy.js"),
            page.contains("/static/call_policy.css")
        ),
        ([StatusCode::OK; 2], true, true)
    );
}

/// TC-035
#[tokio::test]
async fn tc_035_the_map_page_links_to_the_call_policy_page() {
    let db = given().await;

    let map = reply(&db.panel_router(), get("/map/dev-a", &[]))
        .await
        .text();

    assert!(
        map.contains("href=\"/call-policy/") && map.contains("Política de llamadas"),
        "{map}"
    );
}

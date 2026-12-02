//! `GET /devices` and the list page at `/` on the panel (#65): every enrolled
//! device with its id and name, revoked ones marked, never a fingerprint; the
//! page links each one to its map. None of it exists on the device API.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

/// Three devices: `dev-b` (name «beta», one fix), `dev-a` («Alfa»), and
/// `dev-c` («gamma», revoked).
async fn given_three() -> Db {
    let db = Db::migrated().await;
    let cli = db.cli();
    cli.enrol("dev-b", "beta", FP_B);
    cli.enrol("dev-a", "Alfa", FP_A);
    cli.enrol("dev-c", "gamma", FP_C);
    cli.revoke("dev-c");
    let fix = fixes_only(&[json!({
        "id": "fix-0001", "lat": 0.001, "lon": 0.001, "acc": 10.0,
        "ts": 1700000001000_i64, "prov": "gps"
    })]);
    let status = post_fix(&db.device_router(), "dev-b", Some(FP_B), &fix).await;
    assert_eq!(status, StatusCode::OK, "the fix must be stored");
    db
}

/// TC-111
#[tokio::test]
async fn the_list_has_every_device_by_name_with_revoked_ones_marked() {
    let db = given_three().await;

    let list = reply(&db.panel_router(), get("/devices", &[])).await;

    assert_eq!(list.status, StatusCode::OK);
    let last_contact = db.last_contact("dev-b").await.expect("dev-b has a contact");
    assert_eq!(
        list.json(),
        json!({"devices": [
            {"id": "dev-a", "name": "Alfa", "revoked": false, "last_contact": null},
            {"id": "dev-b", "name": "beta", "revoked": false, "last_contact": last_contact},
            {"id": "dev-c", "name": "gamma", "revoked": true, "last_contact": null},
        ]})
    );
}

/// TC-112
#[tokio::test]
async fn the_list_never_shows_a_fingerprint() {
    let db = given_three().await;

    let text = reply(&db.panel_router(), get("/devices", &[])).await.text();

    for fingerprint in [FP_A, FP_B, FP_C] {
        assert!(!text.contains(fingerprint), "{text}");
    }
    assert!(!text.contains("fingerprint"), "{text}");
}

/// TC-113
#[tokio::test]
async fn with_no_device_the_list_is_empty() {
    let db = Db::migrated().await;

    let list = reply(&db.panel_router(), get("/devices", &[])).await;

    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.json(), json!({"devices": []}));
}

/// TC-114
#[tokio::test]
async fn the_list_is_not_cached() {
    let db = given_three().await;

    let list = reply(&db.panel_router(), get("/devices", &[])).await;

    assert_eq!(list.header("cache-control").as_deref(), Some("no-store"));
}

/// TC-115
#[tokio::test]
async fn the_panel_root_is_the_list_page_with_its_own_files() {
    let db = given_three().await;
    let panel = db.panel_router();

    let page = reply(&panel, get("/", &[])).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(
        page.content_type
            .as_deref()
            .is_some_and(|value| value.starts_with("text/html"))
    );
    let csp = page.header("content-security-policy").unwrap_or_default();
    assert!(csp.contains("script-src 'self'"), "{csp}");
    let html = page.text();
    for file in ["/static/devices.js", "/static/devices.css"] {
        assert!(
            html.contains(&format!("\"{file}\"")),
            "the page loads {file}: {html}"
        );
        let served = reply(&panel, get(file, &[])).await;
        assert_eq!(served.status, StatusCode::OK, "{file}");
        assert!(!served.body.is_empty(), "{file}");
    }
}

/// TC-116
#[tokio::test]
async fn the_map_page_links_back_to_the_list() {
    let db = given_three().await;

    let html = reply(&db.panel_router(), get("/map/dev-a", &[]))
        .await
        .text();

    assert!(html.contains(r#"<a href="/" id="back">"#), "{html}");
}

/// TC-117
#[tokio::test]
async fn neither_the_list_nor_its_page_exist_on_the_device_api() {
    let db = given_three().await;
    let device = db.device_router();

    for path in ["/", "/devices", "/static/devices.js", "/static/devices.css"] {
        let answer = reply(&device, get(path, &[(HEADER, FP_A)])).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{path}");
    }
}

//! `GET /devices` and the list page at `/` on the panel (#65): every enrolled
//! device with its id and name, revoked ones marked, never a fingerprint; the
//! page links each one to its map. None of it exists on the device API.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

/// Three devices: `dev-a` (name «beta», one fix), `dev-b` («alfa») and
/// `dev-c` («Alfa», revoked). Only name order ignoring case, then id, lists
/// them as `dev-b`, `dev-c`, `dev-a`: by id, or by name with case, does not.
async fn given_three() -> Db {
    let db = Db::migrated().await;
    let cli = db.cli();
    cli.enrol("dev-a", "beta", FP_A);
    cli.enrol("dev-b", "alfa", FP_B);
    cli.enrol("dev-c", "Alfa", FP_C);
    cli.revoke("dev-c");
    let fix = fixes_only(&[json!({
        "id": "fix-0001", "lat": 0.001, "lon": 0.001, "acc": 10.0,
        "ts": 1700000001000_i64, "prov": "gps"
    })]);
    let status = post_fix(&db.device_router(), "dev-a", Some(FP_A), &fix).await;
    assert_eq!(status, StatusCode::OK, "the fix must be stored");
    db
}

/// TC-111
#[tokio::test]
async fn the_list_has_every_device_by_name_with_revoked_ones_marked() {
    let db = given_three().await;

    let list = reply(&db.panel_router(), get("/devices", &[])).await;

    assert_eq!(list.status, StatusCode::OK);
    let last_contact = db.last_contact("dev-a").await.expect("dev-a has a contact");
    assert_eq!(
        list.json(),
        json!({"devices": [
            {"id": "dev-b", "name": "alfa", "revoked": false, "last_contact": null, "deletable": false},
            {"id": "dev-c", "name": "Alfa", "revoked": true, "last_contact": null, "deletable": false},
            {"id": "dev-a", "name": "beta", "revoked": false, "last_contact": last_contact, "deletable": false},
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
    let csp = page.header("content-security-policy");
    let map_csp = reply(&panel, get("/map/dev-a", &[]))
        .await
        .header("content-security-policy");
    assert!(
        csp.as_deref()
            .is_some_and(|csp| csp.contains("script-src 'self'")),
        "{csp:?}"
    );
    assert_eq!(csp, map_csp, "the same limits as the map page");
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

/// TC-121
#[tokio::test]
async fn a_database_failure_is_503() {
    let db = given_three().await;
    let panel = db.panel_router();
    db.pool.close().await;

    let list = reply(&panel, get("/devices", &[])).await;

    assert_eq!(list.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(list.text(), "database unavailable\n");
}

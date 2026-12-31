//! `GET /anti-theft-captures/{device}` and its files on the panel (#267,
//! server part of #156): the page comes from the binary with the headers of
//! the other panel pages plus `media-src 'self'`, links both ways with the
//! anti-theft mode page, and answers for any device. TC-024, the HTML part
//! of TC-025, the INT part of TC-036, and the contract example TC-045. The
//! scripts fill the link targets from the URL, so the targets themselves
//! are checked in `burst_panel_browser.rs`.

mod common;

use atalaya_server::retention::Clock;
use axum::http::StatusCode;
use common::burst_panel::*;
use common::*;

const PAGE: &str = "/anti-theft-captures/dev-example";
const FILES: [&str; 2] = ["/static/captures.js", "/static/captures.css"];
const MEDIA: &str = "media-src 'self'";

/// The directives of a Content-Security-Policy, trimmed and sorted, without
/// `media-src 'self'`.
fn directives_but_media(policy: &str) -> Vec<String> {
    let mut directives: Vec<String> = policy
        .split(';')
        .map(|directive| directive.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|directive| !directive.is_empty() && directive != MEDIA)
        .collect();
    directives.sort();
    directives
}

fn has_directive(policy: &str, wanted: &str) -> bool {
    policy
        .split(';')
        .any(|directive| directive.split_whitespace().collect::<Vec<_>>().join(" ") == wanted)
}

async fn panel_with_devices() -> PanelFx {
    PanelFx::new().await
}

/// TC-024
#[tokio::test]
async fn tc_024_the_page_is_html_with_the_title_capturas_and_the_device() {
    let fx = panel_with_devices().await;

    let page = reply(&fx.panel, get(PAGE, &[])).await;
    let html = page.text();

    assert_eq!(
        (
            page.status,
            page.content_type.clone(),
            html.contains("Capturas"),
            html.contains("id=\"device\""),
        ),
        (
            StatusCode::OK,
            Some("text/html; charset=utf-8".to_string()),
            true,
            true
        ),
        "{html}"
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_the_page_has_the_back_link_modo_antirrobo() {
    let fx = panel_with_devices().await;

    let html = reply(&fx.panel, get(PAGE, &[])).await.text();

    assert!(
        html.contains("id=\"back\"") && html.contains("← Modo antirrobo"),
        "{html}"
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_the_page_has_the_map_page_headers() {
    let fx = panel_with_devices().await;
    let map = reply(&fx.panel, get("/map/dev-example", &[])).await;

    let page = reply(&fx.panel, get(PAGE, &[])).await;

    assert_eq!(
        (
            page.header("x-content-type-options"),
            page.header("referrer-policy")
        ),
        (
            map.header("x-content-type-options"),
            map.header("referrer-policy")
        )
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_the_policy_is_the_map_policy_plus_media_src_self() {
    let fx = panel_with_devices().await;
    let map = reply(&fx.panel, get("/map/dev-example", &[]))
        .await
        .header("content-security-policy")
        .unwrap_or_default();

    let policy = reply(&fx.panel, get(PAGE, &[]))
        .await
        .header("content-security-policy")
        .unwrap_or_default();

    assert_eq!(
        (
            has_directive(&policy, MEDIA),
            policy.contains("img-src 'self'"),
            directives_but_media(&policy)
        ),
        (true, true, directives_but_media(&map)),
        "{policy}"
    );
}

/// TC-024
#[tokio::test]
async fn tc_024_the_page_has_no_inline_style_and_loads_its_own_files() {
    let fx = panel_with_devices().await;

    let html = reply(&fx.panel, get(PAGE, &[])).await.text();
    let mut served = Vec::new();
    for path in FILES {
        let file = reply(&fx.panel, get(path, &[])).await;
        served.push((
            path,
            html.contains(&format!("\"{path}\"")),
            file.status,
            file.body.is_empty(),
        ));
    }

    assert!(!html.contains("<style"), "{html}");
    assert_eq!(
        served,
        FILES
            .iter()
            .map(|path| (*path, true, StatusCode::OK, false))
            .collect::<Vec<_>>()
    );
}

/// TC-025
#[tokio::test]
async fn tc_025_the_anti_theft_mode_page_has_a_link_capturas() {
    let fx = panel_with_devices().await;

    let html = reply(&fx.panel, get("/anti-theft-mode/dev-example", &[]))
        .await
        .text();

    assert!(
        html.contains("id=\"captures-link\"") && html.contains(">Capturas</a>"),
        "{html}"
    );
}

/// TC-036
#[tokio::test]
async fn tc_036_after_deletion_and_enrolment_the_page_opens_and_the_old_file_is_404() {
    let fx = PanelFx::at(Clock::manual(now_ms() + 8 * D)).await;
    fx.b1().await;
    let deleted = delete(&fx.panel, DEV).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{deleted:?}");
    fx.db.cli().enrol(DEV, NAME, FP_A);

    let page = reply(&fx.panel, get(PAGE, &[])).await.status;
    let list = fx.list(DEV).await.text();
    let file = fx.file(DEV, B1, "front_photo").await.status;

    assert_eq!(
        (page, list, file),
        (
            StatusCode::OK,
            r#"{"bursts":[]}"#.to_string(),
            StatusCode::NOT_FOUND
        )
    );
}

// ---------------------------------------------------------------------------
// Contract example
// ---------------------------------------------------------------------------

/// `(status, references both files, has media-src 'self', policy without it)`.
async fn page_of(fx: &PanelFx, path: &str) -> (StatusCode, bool, bool, Vec<String>) {
    let page = reply(&fx.panel, get(path, &[])).await;
    let html = page.text();
    let policy = page.header("content-security-policy").unwrap_or_default();
    (
        page.status,
        FILES
            .iter()
            .all(|file| html.contains(&format!("\"{file}\""))),
        has_directive(&policy, MEDIA),
        directives_but_media(&policy),
    )
}

/// TC-045
#[tokio::test]
async fn tc_045_the_page_answers_200_for_an_existing_and_an_unknown_device() {
    let fx = panel_with_devices().await;
    let lock = reply(&fx.panel, get("/lock/dev-example", &[]))
        .await
        .header("content-security-policy")
        .unwrap_or_default();
    let expected = (StatusCode::OK, true, true, directives_but_media(&lock));

    let existing = page_of(&fx, PAGE).await;
    let unknown = page_of(&fx, "/anti-theft-captures/dev-unknown").await;

    assert_eq!((existing, unknown), (expected.clone(), expected));
}

/// TC-045
#[tokio::test]
async fn tc_045_the_page_files_answer_200_on_the_panel() {
    let fx = panel_with_devices().await;

    let mut statuses = Vec::new();
    for path in FILES {
        statuses.push(reply(&fx.panel, get(path, &[])).await.status);
    }

    assert_eq!(statuses, vec![StatusCode::OK; 2]);
}

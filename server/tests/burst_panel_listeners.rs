//! The burst panel routes exist on the panel listener only (#267, server
//! part of #156): every one is `404` on the device API, with or without the
//! device fingerprint, and the device routes of #155 stay `404` on the
//! panel. TC-022, TC-023.

mod common;

use axum::http::StatusCode;
use common::burst_panel::*;
use common::bursts::{register_request, upload_request};
use common::*;

const PANEL_ONLY: [&str; 5] = [
    "/anti-theft/dev-example/bursts",
    "/anti-theft/dev-example/bursts/burst-0001/front_photo",
    "/anti-theft-captures/dev-example",
    "/static/captures.js",
    "/static/captures.css",
];

/// TC-022
#[tokio::test]
async fn tc_022_no_burst_panel_route_exists_on_the_device_api() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let mut found = Vec::new();
    for path in PANEL_ONLY {
        for headers in [&[][..], &[(HEADER, FP_A)][..]] {
            let answer = reply(&fx.device, get(path, headers)).await;
            let text = answer.text();
            if answer.status != StatusCode::NOT_FOUND
                || text.contains("burst-0001")
                || text.contains("FRONT-FILLER")
            {
                found.push((path, headers.len(), answer.status));
            }
        }
    }

    assert_eq!(found, vec![]);
}

/// TC-023
#[tokio::test]
async fn tc_023_every_burst_panel_route_answers_200_on_the_panel() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let mut seen = Vec::new();
    for path in PANEL_ONLY {
        seen.push((path, reply(&fx.panel, get(path, &[])).await.status));
    }

    assert_eq!(
        seen,
        PANEL_ONLY
            .iter()
            .map(|path| (*path, StatusCode::OK))
            .collect::<Vec<_>>()
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_the_panel_answers_each_route_with_its_kind_of_content() {
    let fx = PanelFx::new().await;
    fx.b1().await;

    let mut kinds = Vec::new();
    for path in PANEL_ONLY {
        let answer = reply(&fx.panel, get(path, &[])).await;
        kinds.push(
            answer
                .content_type
                .unwrap_or_default()
                .split(';')
                .next()
                .unwrap_or_default()
                .to_string(),
        );
    }

    assert_eq!(
        kinds,
        vec![
            "application/json",
            "image/jpeg",
            "text/html",
            "text/javascript",
            "text/css"
        ]
    );
}

/// TC-023
#[tokio::test]
async fn tc_023_the_device_burst_routes_stay_404_on_the_panel() {
    let fx = PanelFx::new().await;
    let body = r#"{"id":"burst-0001","ts":1700000000000,"fix":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"gps"}}"#;

    let registered = reply(&fx.panel, register_request(DEV, Some(FP_A), body)).await;
    let uploaded = reply(
        &fx.panel,
        upload_request(
            DEV,
            B1,
            "front_photo",
            Some(FP_A),
            Some("image/jpeg"),
            FRONT,
        ),
    )
    .await;

    assert_eq!(
        (registered.status, uploaded.status),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
}

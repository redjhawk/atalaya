//! The server side of today's live map: the range query the periodic poll of
//! the map page makes, answered by the panel router. Fixes are stored only
//! through `POST /telemetry/{device}` on the device API.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

/// TC-151
#[tokio::test]
async fn tc_151_the_poll_query_returns_only_the_fixes_after_the_last_shown_one_until_the_end_of_today()
 {
    let db = Db::migrated().await;
    let device = db.device_router();
    let panel = db.panel_router();
    db.cli().enrol(EJEMPLO, NAME, FP_A);
    let fixes = [
        json!({"id": "fix-0001", "lat": 10.0, "lon": 20.0, "acc": 15.0,
               "ts": 1_794_985_200_000_i64, "prov": "gps"}),
        json!({"id": "fix-0002", "lat": 10.01, "lon": 20.01, "acc": 8.0,
               "ts": 1_794_988_800_000_i64, "prov": "gps"}),
        json!({"id": "fix-0003", "lat": 10.03, "lon": 20.03, "acc": 4.0,
               "ts": 1_795_042_800_000_i64, "prov": "gps"}),
    ];
    for fix in fixes {
        let status = post_fix(&device, EJEMPLO, Some(FP_A), &fixes_only(&[fix])).await;
        assert_eq!(status, StatusCode::OK, "the fix must be stored");
    }

    let reply = reply(
        &panel,
        get(
            "/locations/device-ejemplo?from=1794985200001&to=1795042800000",
            &[],
        ),
    )
    .await;
    let shown: Option<Vec<(f64, f64, f64, i64)>> = reply.json()["fixes"].as_array().map(|fixes| {
        fixes
            .iter()
            .map(|fix: &Value| {
                (
                    fix["lat"].as_f64().unwrap_or(f64::NAN),
                    fix["lon"].as_f64().unwrap_or(f64::NAN),
                    fix["acc"].as_f64().unwrap_or(f64::NAN),
                    fix["ts"].as_i64().unwrap_or(-1),
                )
            })
            .collect()
    });

    assert_eq!(
        (reply.status, shown),
        (
            StatusCode::OK,
            Some(vec![(10.01, 20.01, 8.0, 1_794_988_800_000)])
        )
    );
}

//! `GET /devices` on the panel: every enrolled device, to pick one and open
//! its map (#65). Read only; served on the panel listener only, which the
//! edge keeps behind an interactive login (ADR 0003). Fingerprints are never
//! listed.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::{Row, SqlitePool};

#[derive(Serialize)]
struct DeviceList {
    devices: Vec<Device>,
}

/// One device as the list shows it: exactly these four fields.
#[derive(Serialize)]
struct Device {
    id: String,
    name: String,
    /// Revoked devices keep their data and are listed, marked as such.
    revoked: bool,
    /// Unix ms of the last accepted fix; `null` before the first one.
    last_contact: Option<i64>,
}

/// Every device, ordered by name (case-insensitive), then id.
pub async fn list(State(pool): State<SqlitePool>) -> Response {
    let rows = sqlx::query(
        "SELECT id, name, fingerprint IS NULL AS revoked, last_contact FROM devices \
         ORDER BY name COLLATE NOCASE, id",
    )
    .fetch_all(&pool)
    .await;
    let Ok(rows) = rows else {
        return (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n").into_response();
    };
    let devices = rows
        .iter()
        .map(|row| {
            Ok(Device {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                revoked: row.try_get::<i64, _>("revoked")? != 0,
                last_contact: row.try_get("last_contact")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>();
    match devices {
        Ok(devices) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(DeviceList { devices }),
        )
            .into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n").into_response(),
    }
}

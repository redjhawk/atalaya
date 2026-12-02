//! `GET /devices` on the panel: every enrolled device, to pick one and open
//! its map (#65). Read only; served on the panel listener only, which the
//! edge keeps behind an interactive login (ADR 0003). Fingerprints are never
//! listed.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::SqlitePool;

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
    /// The device's last contact (FR-STATUS-009): server time, in Unix ms,
    /// of its last accepted batch; `null` before the first one.
    last_contact: Option<i64>,
}

/// Every device, ordered by name ignoring ASCII case, then id.
pub async fn list(State(pool): State<SqlitePool>) -> Response {
    let rows = sqlx::query_as::<_, (String, String, bool, Option<i64>)>(
        "SELECT id, name, fingerprint IS NULL, last_contact FROM devices \
         ORDER BY name COLLATE NOCASE, id",
    )
    .fetch_all(&pool)
    .await;
    let Ok(rows) = rows else {
        return (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n").into_response();
    };
    let devices = rows
        .into_iter()
        .map(|(id, name, revoked, last_contact)| Device {
            id,
            name,
            revoked,
            last_contact,
        })
        .collect();
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(DeviceList { devices }),
    )
        .into_response()
}

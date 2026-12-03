//! `GET /status/{device}` on the panel: the last contact of one device and
//! its latest sample. Read only; served on the panel listener only.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Serialize)]
struct Status {
    last_contact: Option<i64>,
    sample: Option<Sample>,
}

#[derive(Serialize)]
struct Sample {
    ts: i64,
    battery: Battery,
    network: Network,
    #[serde(skip_serializing_if = "Option::is_none")]
    tracking: Option<Tracking>,
}

#[derive(Serialize)]
struct Tracking {
    state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    since: Option<i64>,
}

#[derive(Serialize)]
struct Battery {
    level: i64,
    charging: bool,
}

#[derive(Serialize)]
struct Network {
    #[serde(rename = "type")]
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    signal: Option<i64>,
}

/// The device's last contact and the columns of its latest sample, all
/// `NULL` when it has none.
type Row = (
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<bool>,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<i64>,
);

/// One statement, so the device row and its sample come from one snapshot.
/// The latest sample has the highest `ts`; ties go to the last stored.
const STATUS_QUERY: &str = "SELECT d.last_contact, \
       s.ts, s.battery_level, s.battery_charging, s.network_type, s.network_signal, \
       s.tracking_state, s.tracking_since \
     FROM devices d \
     LEFT JOIN samples s \
       ON s.id = (SELECT id FROM samples WHERE device_id = d.id \
                  ORDER BY ts DESC, id DESC LIMIT 1) \
     WHERE d.id = ?";

/// A revoked device keeps its row, so it has a status. A segment that does
/// not decode names a device that cannot exist.
pub async fn show(
    State(pool): State<SqlitePool>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return unknown_device();
    };
    let row: Option<Row> = match sqlx::query_as(STATUS_QUERY)
        .bind(&device)
        .fetch_optional(&pool)
        .await
    {
        Ok(row) => row,
        Err(_) => {
            return (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n").into_response();
        }
    };
    let Some(row) = row else {
        return unknown_device();
    };
    ([(header::CACHE_CONTROL, "no-store")], Json(status_of(row))).into_response()
}

fn status_of(
    (last_contact, ts, level, charging, kind, signal, tracking_state, tracking_since): Row,
) -> Status {
    let sample = match (ts, level, charging, kind) {
        (Some(ts), Some(level), Some(charging), Some(kind)) => Some(Sample {
            ts,
            battery: Battery { level, charging },
            network: Network { kind, signal },
            // The database CHECKs keep `since` consistent with the state.
            tracking: tracking_state.map(|state| Tracking {
                state,
                since: tracking_since,
            }),
        }),
        _ => None,
    };
    Status {
        last_contact,
        sample,
    }
}

fn unknown_device() -> Response {
    (StatusCode::NOT_FOUND, "unknown device\n").into_response()
}

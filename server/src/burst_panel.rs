//! Anti-theft capture bursts in the panel (#156): `GET
//! /anti-theft/{device}/bursts` lists the bursts of a device with their fix
//! and received files, `GET /anti-theft/{device}/bursts/{burst}/{file}`
//! serves one stored file. Read-only, served on the panel listener only; the
//! fingerprint header is never read.

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::PanelState;
use crate::bursts::{self, FILES};
use crate::commands::device_not_found;
use crate::identity::database_unavailable;

#[derive(Serialize)]
struct List {
    bursts: Vec<Burst>,
}

#[derive(Serialize)]
struct Burst {
    id: String,
    ts: i64,
    received_at: i64,
    fix: FixOut,
    files: Vec<&'static str>,
}

#[derive(Serialize)]
struct FixOut {
    lat: f64,
    lon: f64,
    acc: f64,
    ts: i64,
    prov: String,
}

type BurstRow = (String, i64, i64, f64, f64, f64, i64, String);

/// Lists every burst of the device, newest first.
pub async fn list(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read_bursts(&state.pool, &device).await {
        Ok(Some(bursts)) => {
            ([(header::CACHE_CONTROL, "no-store")], Json(List { bursts })).into_response()
        }
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// The bursts of the device from one snapshot; `None` for an unknown device.
async fn read_bursts(pool: &SqlitePool, device: &str) -> Result<Option<Vec<Burst>>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Ok(None);
    }
    let rows: Vec<BurstRow> = sqlx::query_as(
        "SELECT id, ts, received_at, lat, lon, acc, fix_ts, prov FROM bursts \
         WHERE device_id = ? ORDER BY ts DESC, received_at DESC, id DESC",
    )
    .bind(device)
    .fetch_all(&mut *tx)
    .await?;
    let names: Vec<(String, String)> =
        sqlx::query_as("SELECT burst_id, name FROM burst_files WHERE device_id = ?")
            .bind(device)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    let mut received: HashMap<String, Vec<String>> = HashMap::new();
    for (burst, name) in names {
        received.entry(burst).or_default().push(name);
    }
    let bursts = rows
        .into_iter()
        .map(|(id, ts, received_at, lat, lon, acc, fix_ts, prov)| {
            let stored = received.get(&id).map(Vec::as_slice).unwrap_or_default();
            let files = FILES
                .iter()
                .map(|(name, _)| *name)
                .filter(|name| stored.iter().any(|s| s == name))
                .collect();
            Burst {
                id,
                ts,
                received_at,
                fix: FixOut {
                    lat,
                    lon,
                    acc,
                    ts: fix_ts,
                    prov,
                },
                files,
            }
        })
        .collect();
    Ok(Some(bursts))
}

/// Serves one received file of a burst of the device, with its type.
pub async fn file(
    State(state): State<PanelState>,
    path: Result<Path<(String, String, String)>, PathRejection>,
) -> Response {
    let Ok(Path((device, burst, file))) = path else {
        return bursts::not_found();
    };
    let Some(&(name, content_type)) = FILES.iter().find(|(name, _)| *name == file) else {
        return bursts::not_found();
    };
    let content: Result<Option<Vec<u8>>, sqlx::Error> = sqlx::query_scalar(
        "SELECT content FROM burst_files WHERE device_id = ? AND burst_id = ? AND name = ?",
    )
    .bind(&device)
    .bind(&burst)
    .bind(name)
    .fetch_optional(&state.pool)
    .await;
    match content {
        Ok(Some(bytes)) => (
            [
                (header::CONTENT_TYPE, content_type),
                (header::CACHE_CONTROL, "no-store"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => bursts::not_found(),
        Err(_) => database_unavailable(),
    }
}

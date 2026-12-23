//! What the panel's call policy page reads besides the policy (#135): the
//! application state of the latest `UPDATE_CALL_POLICY` with the last ack,
//! and the contact photo with its last sync time. Panel listener only;
//! headers are never read and nothing is written.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::PanelState;
use crate::commands::device_not_found;
use crate::identity::database_unavailable;

#[derive(Serialize)]
struct LastAck {
    status: String,
    at: i64,
}

#[derive(Serialize)]
struct CallState {
    state: &'static str,
    last_ack: Option<LastAck>,
}

#[derive(Serialize)]
struct Contact {
    name: String,
    number: String,
}

#[derive(Serialize)]
struct Photo {
    synced_at: Option<i64>,
    contacts: Vec<Contact>,
}

/// `GET /policies/{device}/call-state`.
pub async fn state(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    respond(read_state(&state.pool, &device).await)
}

/// `GET /contacts/{device}`.
pub async fn contacts(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    respond(read_photo(&state.pool, &device).await)
}

fn respond<T: Serialize>(read: Result<Option<T>, sqlx::Error>) -> Response {
    match read {
        Ok(Some(body)) => Json(body).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

async fn exists(conn: &mut SqliteConnection, device: &str) -> Result<bool, sqlx::Error> {
    let row: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(conn)
        .await?;
    Ok(row.is_some())
}

async fn read_state(pool: &SqlitePool, device: &str) -> Result<Option<CallState>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if !exists(&mut tx, device).await? {
        return Ok(None);
    }
    let latest: Option<String> = sqlx::query_scalar(
        "SELECT status FROM commands WHERE device_id = ? AND type = 'UPDATE_CALL_POLICY' \
         ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *tx)
    .await?;
    let state = match latest.as_deref() {
        None => "NONE",
        Some("pending" | "sent") => "PENDING",
        Some("ok") => "APPLIED",
        Some("error") => "ERROR",
        Some(other) => {
            return Err(sqlx::Error::Decode(
                format!("unknown command status {other:?}").into(),
            ));
        }
    };
    let row = sqlx::query(
        "SELECT status, acked_at FROM commands WHERE device_id = ? \
         AND type = 'UPDATE_CALL_POLICY' AND acked_at IS NOT NULL AND status IN ('ok', 'error') \
         ORDER BY acked_at DESC, id DESC LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *tx)
    .await?;
    let last_ack = match row {
        Some(row) => Some(LastAck {
            status: row.try_get("status")?,
            at: row.try_get("acked_at")?,
        }),
        None => None,
    };
    Ok(Some(CallState { state, last_ack }))
}

async fn read_photo(pool: &SqlitePool, device: &str) -> Result<Option<Photo>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let synced_at: Option<Option<i64>> =
        sqlx::query_scalar("SELECT contacts_synced_at FROM devices WHERE id = ?")
            .bind(device)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(synced_at) = synced_at else {
        return Ok(None);
    };
    let rows =
        sqlx::query("SELECT name, number FROM contacts WHERE device_id = ? ORDER BY position")
            .bind(device)
            .fetch_all(&mut *tx)
            .await?;
    let contacts = rows
        .iter()
        .map(|row| {
            Ok(Contact {
                name: row.try_get("name")?,
                number: row.try_get("number")?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
    Ok(Some(Photo {
        synced_at,
        contacts,
    }))
}

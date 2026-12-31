//! `POST /devices/{device}/delete` on the panel (#117): removes a device that
//! has been silent for more than 7 days, with every row of its data. Served
//! on the panel listener only (ADR 0003); no fingerprint is read.

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use sqlx::SqlitePool;

use crate::PanelState;
use crate::commands::device_not_found;
use crate::identity::database_unavailable;

/// Inactivity a device needs before it can be deleted: 7 days in ms.
pub(crate) const INACTIVITY_LIMIT_MS: i64 = 7 * 86_400_000;

/// The rows of every table that references `devices`, deleted before the
/// device row. A new table that references `devices` belongs here.
const CHILD_DELETES: [&str; 16] = [
    "DELETE FROM anti_theft_alarm_pin_failures WHERE alarm_id IN \
     (SELECT id FROM anti_theft_alarms WHERE device_id = ?)",
    "DELETE FROM anti_theft_alarms WHERE device_id = ?",
    "DELETE FROM anti_theft_event_recipients WHERE event_id IN \
     (SELECT e.id FROM anti_theft_events e JOIN anti_theft_activations a \
     ON a.id = e.activation_id WHERE a.device_id = ?)",
    "DELETE FROM anti_theft_alert_numbers WHERE device_id = ?",
    "DELETE FROM anti_theft_events WHERE activation_id IN \
     (SELECT id FROM anti_theft_activations WHERE device_id = ?)",
    "DELETE FROM anti_theft_activations WHERE device_id = ?",
    "DELETE FROM burst_files WHERE device_id = ?",
    "DELETE FROM bursts WHERE device_id = ?",
    "DELETE FROM contacts WHERE device_id = ?",
    "DELETE FROM call_policies WHERE device_id = ?",
    "DELETE FROM fixes WHERE device_id = ?",
    "DELETE FROM samples WHERE device_id = ?",
    "DELETE FROM commands WHERE device_id = ?",
    "DELETE FROM lock_schedules WHERE device_id = ?",
    "DELETE FROM lock_state WHERE device_id = ?",
    "DELETE FROM lock_control WHERE device_id = ?",
];

/// Deletable when `reference` (last contact, else creation) is strictly more
/// than 7 days before `now_ms`.
pub(crate) fn deletable(reference: Option<i64>, now_ms: i64) -> bool {
    reference.is_some_and(|r| now_ms.saturating_sub(r) > INACTIVITY_LIMIT_MS)
}

enum Deletion {
    Deleted,
    NotDeletable,
    NoDevice,
}

/// Deletes the device when the rule allows it, then closes its command
/// connection. The body and the headers are never read.
pub async fn delete(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let now = state.clock.now_ms();
    // A segment that does not decode names a device that cannot exist.
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match delete_device(&state.pool, &device, now).await {
        Ok(Deletion::Deleted) => {
            state.connections.close_device(&device);
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(Deletion::NotDeletable) => {
            (StatusCode::CONFLICT, "device not deletable\n").into_response()
        }
        Ok(Deletion::NoDevice) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// Check and deletion under one write lock, all or nothing.
async fn delete_device(pool: &SqlitePool, device: &str, now: i64) -> Result<Deletion, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let reference: Option<Option<i64>> =
        sqlx::query_scalar("SELECT COALESCE(last_contact, created_at) FROM devices WHERE id = ?")
            .bind(device)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(reference) = reference else {
        return Ok(Deletion::NoDevice);
    };
    if !deletable(reference, now) {
        return Ok(Deletion::NotDeletable);
    }
    for statement in CHILD_DELETES {
        sqlx::query(statement)
            .bind(device)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("DELETE FROM devices WHERE id = ?")
        .bind(device)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Deletion::Deleted)
}

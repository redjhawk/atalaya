//! `POST /contacts/{device}/sync` on the device API (#131): the device sends
//! its whole contact list, which replaces the stored contact photo. Identity
//! is checked exactly as telemetry does (ADR 0003). The panel reads the photo (`call_policy_panel`).

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::identity::{
    self, DeviceState, Identity, database_unavailable, still_enrolled, unauthorized,
};

/// Largest body read, in bytes: 1 MiB.
pub(crate) const BODY_LIMIT: usize = 1024 * 1024;
/// Most contacts in one photo.
const MAX_CONTACTS: usize = 5000;
/// Longest contact name, in characters.
const MAX_NAME_CHARS: usize = 100;

/// An E.164 number: `+`, then 2 to 15 ASCII digits, the first not `0`.
pub(crate) fn is_e164(text: &str) -> bool {
    let Some(digits) = text.strip_prefix('+') else {
        return false;
    };
    (2..=15).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0')
}

struct Contact {
    name: String,
    number: String,
}

/// Replaces the contact photo of the device with the list sent.
pub async fn sync(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let bytes = axum::body::to_bytes(body, BODY_LIMIT).await.ok();
    let Some(contacts) = bytes.as_deref().and_then(parse_contacts) else {
        return (StatusCode::BAD_REQUEST, "invalid contacts\n").into_response();
    };
    match replace(&state.pool, &identity, &contacts, state.clock.now_ms()).await {
        Ok(true) => Json(serde_json::json!({ "contacts": contacts.len() })).into_response(),
        Ok(false) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

/// The whole body, validated before anything is written; other fields are
/// ignored.
fn parse_contacts(bytes: &[u8]) -> Option<Vec<Contact>> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let list = value.get("contacts")?.as_array()?;
    if list.len() > MAX_CONTACTS {
        return None;
    }
    list.iter().map(parse_contact).collect()
}

fn parse_contact(item: &Value) -> Option<Contact> {
    let name = item.get("name")?.as_str()?;
    let number = item.get("number")?.as_str()?;
    let valid_name = !name.trim().is_empty() && name.chars().count() <= MAX_NAME_CHARS;
    (valid_name && is_e164(number)).then(|| Contact {
        name: name.to_owned(),
        number: number.to_owned(),
    })
}

/// Deletes and inserts under one write lock; `false` when the fingerprint no
/// longer matches. A failure drops the transaction and keeps the old photo.
async fn replace(
    pool: &SqlitePool,
    identity: &Identity,
    contacts: &[Contact],
    now: i64,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !still_enrolled(&mut tx, identity).await? {
        return Ok(false);
    }
    sqlx::query("DELETE FROM contacts WHERE device_id = ?")
        .bind(&identity.device)
        .execute(&mut *tx)
        .await?;
    for (position, contact) in contacts.iter().enumerate() {
        sqlx::query("INSERT INTO contacts (device_id, position, name, number) VALUES (?, ?, ?, ?)")
            .bind(&identity.device)
            .bind(i64::try_from(position).unwrap_or(i64::MAX))
            .bind(&contact.name)
            .bind(&contact.number)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE devices SET contacts_synced_at = ? WHERE id = ?")
        .bind(now)
        .bind(&identity.device)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

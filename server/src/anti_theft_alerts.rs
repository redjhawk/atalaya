//! Alerts of the anti-theft mode (#151): the alert numbers of a device, the
//! recipients of each event, the device's query and its results.
//!
//! The panel edits the alert numbers (`GET`/`PUT
//! /anti-theft/{device}/alert-numbers`) and reads the alerts of the most
//! recent activation (`GET /anti-theft/{device}/alerts`). Every registered
//! event snapshots the numbers as its recipients and leaves a
//! `RELOAD_ANTI_THEFT`. The device reads what it has to alert (`GET
//! /anti-theft-alerts/{device}`) and reports how each SMS and call went
//! (`POST /anti-theft-alerts/{device}/results`).

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::PanelState;
use crate::anti_theft::{device_exists, vigente};
use crate::commands::{CommandType, device_not_found};
use crate::identity::{self, DeviceState, database_unavailable, unauthorized};
use crate::lock::insert_command;

/// Largest body read by the `PUT` of the numbers and by the results: 64 KiB.
const BODY_LIMIT: usize = 64 * 1024;

/// Most alert numbers of a device.
const MAX_NUMBERS: usize = 5;

/// Most elements of one results request.
const MAX_RESULTS: usize = 20;

/// Longest name of an alert number or a result, in characters.
const MAX_NAME: usize = 50;

const EVENT_TYPES: [&str; 4] = ["ACTIVATED", "RENEWED", "DEACTIVATED", "EXPIRED"];

const REASONS: [&str; 4] = ["no_service", "radio_off", "no_permission", "error"];

// ---------------------------------------------------------------------------
// Numbers
// ---------------------------------------------------------------------------

/// The E.164 form of an alert number typed in the panel, or `None` when it
/// is not a valid Spanish or French number.
pub fn parse_number(text: &str) -> Option<String> {
    let compact: String = text
        .chars()
        .filter(|c| !matches!(c, ' ' | '.' | '-'))
        .collect();
    let (plus, digits) = match compact.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, compact.as_str()),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (spanish, rest) = if plus {
        match (digits.strip_prefix("34"), digits.strip_prefix("33")) {
            (Some(rest), _) => (true, rest),
            (_, Some(rest)) => (false, rest),
            _ => return None,
        }
    } else if let Some(rest) = digits.strip_prefix("0034") {
        (true, rest)
    } else if let Some(rest) = digits.strip_prefix("0033") {
        (false, rest)
    } else if digits.len() == 9 {
        (true, digits)
    } else if digits.len() == 10 && digits.starts_with('0') {
        (false, &digits[1..])
    } else {
        return None;
    };
    let first = rest.bytes().next()?;
    let valid_first = if spanish {
        (b'6'..=b'9').contains(&first)
    } else {
        (b'1'..=b'9').contains(&first)
    };
    if rest.len() != 9 || !valid_first {
        return None;
    }
    Some(format!("+{}{rest}", if spanish { "34" } else { "33" }))
}

/// Whether `text` is already an E.164 number of Spain or France.
fn is_e164(text: &str) -> bool {
    parse_number(text).as_deref() == Some(text)
}

/// A name trimmed, when it has 1 to `MAX_NAME` characters.
fn valid_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    let length = trimmed.chars().count();
    (1..=MAX_NAME)
        .contains(&length)
        .then(|| trimmed.to_string())
}

/// An alert number as every route shows it.
#[derive(Debug, Clone, Serialize)]
struct AlertNumber {
    name: String,
    number: String,
}

#[derive(Serialize)]
struct Numbers {
    numbers: Vec<AlertNumber>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TypedNumbers {
    numbers: Vec<TypedNumber>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TypedNumber {
    name: String,
    number: String,
}

/// The list of a `PUT`, normalised, or the Spanish text of its first
/// problem.
fn parse_numbers(bytes: &[u8]) -> Result<Vec<AlertNumber>, String> {
    let typed: TypedNumbers =
        serde_json::from_slice(bytes).map_err(|_| "cuerpo no válido".to_string())?;
    let mut list = Vec::with_capacity(typed.numbers.len());
    for (index, entry) in typed.numbers.iter().enumerate() {
        let position = index + 1;
        let name = valid_name(&entry.name).ok_or_else(|| {
            format!(
                "nombre {position} vacío o de más de {MAX_NAME} caracteres: «{}»",
                entry.name
            )
        })?;
        let number = parse_number(&entry.number)
            .ok_or_else(|| format!("número {position} no válido: «{}»", entry.number))?;
        list.push(AlertNumber { name, number });
    }
    if list.len() > MAX_NUMBERS {
        return Err(format!("más de {MAX_NUMBERS} números"));
    }
    for (index, entry) in list.iter().enumerate() {
        if list[..index].iter().any(|seen| seen.number == entry.number) {
            return Err(format!(
                "número {} repetido: «{}»",
                index + 1,
                typed.numbers[index].number
            ));
        }
    }
    Ok(list)
}

async fn read_numbers(
    conn: &mut SqliteConnection,
    device: &str,
) -> Result<Vec<AlertNumber>, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, number FROM anti_theft_alert_numbers WHERE device_id = ? ORDER BY position",
    )
    .bind(device)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(name, number)| AlertNumber { name, number })
        .collect())
}

/// `GET /anti-theft/{device}/alert-numbers`.
pub async fn get_numbers(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let found = async {
        let mut conn = state.pool.acquire().await?;
        if !device_exists(&mut conn, &device).await? {
            return Ok(None);
        }
        read_numbers(&mut conn, &device).await.map(Some)
    };
    match found.await {
        Ok(Some(numbers)) => Json(Numbers { numbers }).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// `PUT /anti-theft/{device}/alert-numbers`: replaces the whole list.
pub async fn put_numbers(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
    body: Body,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    let parsed = match axum::body::to_bytes(body, BODY_LIMIT).await {
        Ok(bytes) => parse_numbers(&bytes),
        Err(_) => Err("cuerpo no válido".to_string()),
    };
    let numbers = match parsed {
        Ok(numbers) => numbers,
        Err(problem) => {
            return (
                StatusCode::BAD_REQUEST,
                format!("invalid alert numbers: {problem}\n"),
            )
                .into_response();
        }
    };
    let now = state.clock.now_ms();
    match replace_numbers(&state.pool, &device, &numbers, now).await {
        Ok(Some(reload)) => {
            if let Some(id) = reload {
                state.connections.deliver(&device, id).await;
            }
            Json(Numbers { numbers }).into_response()
        }
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

/// Stores `numbers` as the whole list of `device` with its
/// `RELOAD_ANTI_THEFT`; `None` for an unknown device.
async fn replace_numbers(
    pool: &SqlitePool,
    device: &str,
    numbers: &[AlertNumber],
    now: i64,
) -> Result<Option<Option<i64>>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if !device_exists(&mut tx, device).await? {
        return Ok(None);
    }
    sqlx::query("DELETE FROM anti_theft_alert_numbers WHERE device_id = ?")
        .bind(device)
        .execute(&mut *tx)
        .await?;
    for (position, entry) in numbers.iter().enumerate() {
        sqlx::query(
            "INSERT INTO anti_theft_alert_numbers (device_id, position, name, number) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(device)
        .bind(i64::try_from(position).unwrap_or(i64::MAX))
        .bind(&entry.name)
        .bind(&entry.number)
        .execute(&mut *tx)
        .await?;
    }
    let reload = create_reload(&mut tx, device, now).await?;
    tx.commit().await?;
    Ok(Some(reload))
}

// ---------------------------------------------------------------------------
// Recording an event's alert
// ---------------------------------------------------------------------------

/// Creates a `RELOAD_ANTI_THEFT` for `device` unless one is pending; returns
/// the id of the new one.
pub(crate) async fn create_reload(
    conn: &mut SqliteConnection,
    device: &str,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let pending: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM commands WHERE device_id = ? AND type = 'RELOAD_ANTI_THEFT' \
         AND status = 'pending' LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *conn)
    .await?;
    if pending.is_some() {
        return Ok(None);
    }
    let command = insert_command(conn, device, CommandType::ReloadAntiTheft, None, now).await?;
    Ok(Some(command.id))
}

/// Gives a just registered event of `device` the current alert numbers as
/// its recipients and creates the `RELOAD_ANTI_THEFT`; returns its id when
/// one was created.
pub(crate) async fn record_alert(
    conn: &mut SqliteConnection,
    device: &str,
    event: i64,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query(
        "INSERT INTO anti_theft_event_recipients (event_id, position, name, number) \
         SELECT ?, position, name, number FROM anti_theft_alert_numbers WHERE device_id = ?",
    )
    .bind(event)
    .bind(device)
    .execute(&mut *conn)
    .await?;
    create_reload(conn, device, now).await
}

// ---------------------------------------------------------------------------
// Panel: GET /anti-theft/{device}/alerts
// ---------------------------------------------------------------------------

/// The state of an SMS or a call.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Status {
    status: String,
    at: Option<i64>,
    reason: Option<String>,
}

#[derive(Serialize)]
struct Recipient {
    name: String,
    number: String,
    sms: Status,
    call: Status,
}

/// An event as the panel and the results show it.
#[derive(Serialize)]
struct AlertEvent {
    #[serde(rename = "type")]
    kind: String,
    at: i64,
    recipients: Vec<Recipient>,
}

#[derive(Serialize)]
struct Alerts {
    activation_id: Option<i64>,
    events: Vec<AlertEvent>,
}

fn status_of(row: &SqliteRow, prefix: &str) -> Result<Status, sqlx::Error> {
    Ok(Status {
        status: row.try_get(format!("{prefix}_status").as_str())?,
        at: row.try_get(format!("{prefix}_at").as_str())?,
        reason: row.try_get(format!("{prefix}_reason").as_str())?,
    })
}

async fn recipients(
    conn: &mut SqliteConnection,
    event: i64,
) -> Result<Vec<Recipient>, sqlx::Error> {
    sqlx::query(
        "SELECT name, number, sms_status, sms_at, sms_reason, call_status, call_at, call_reason \
         FROM anti_theft_event_recipients WHERE event_id = ? ORDER BY position",
    )
    .bind(event)
    .fetch_all(conn)
    .await?
    .iter()
    .map(|row| {
        Ok(Recipient {
            name: row.try_get("name")?,
            number: row.try_get("number")?,
            sms: status_of(row, "sms")?,
            call: status_of(row, "call")?,
        })
    })
    .collect()
}

/// One stored event with its recipients.
async fn read_event(conn: &mut SqliteConnection, event: i64) -> Result<AlertEvent, sqlx::Error> {
    let (kind, at): (String, i64) =
        sqlx::query_as("SELECT type, at FROM anti_theft_events WHERE id = ?")
            .bind(event)
            .fetch_one(&mut *conn)
            .await?;
    Ok(AlertEvent {
        kind,
        at,
        recipients: recipients(conn, event).await?,
    })
}

/// The alerts of the device's most recent activation; `None` for an unknown
/// device. An unclosed activation past its end shows its `EXPIRED`, not yet
/// recorded, without recipients.
async fn read_alerts(
    pool: &SqlitePool,
    device: &str,
    now: i64,
) -> Result<Option<Alerts>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    if !device_exists(&mut conn, device).await? {
        return Ok(None);
    }
    let latest: Option<(i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, ends_at, ended_at FROM anti_theft_activations WHERE device_id = ? \
         ORDER BY started_at DESC, id DESC LIMIT 1",
    )
    .bind(device)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((activation, ends_at, ended_at)) = latest else {
        return Ok(Some(Alerts {
            activation_id: None,
            events: Vec::new(),
        }));
    };
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM anti_theft_events WHERE activation_id = ? ORDER BY at, id",
    )
    .bind(activation)
    .fetch_all(&mut *conn)
    .await?;
    let mut events = Vec::with_capacity(ids.len() + 1);
    for id in ids {
        events.push(read_event(&mut conn, id).await?);
    }
    if ended_at.is_none() && ends_at <= now && !events.iter().any(|e| e.kind == "EXPIRED") {
        events.push(AlertEvent {
            kind: "EXPIRED".to_string(),
            at: ends_at,
            recipients: Vec::new(),
        });
    }
    Ok(Some(Alerts {
        activation_id: Some(activation),
        events,
    }))
}

/// `GET /anti-theft/{device}/alerts`.
pub async fn alerts(
    State(state): State<PanelState>,
    device: Result<Path<String>, PathRejection>,
) -> Response {
    let Ok(Path(device)) = device else {
        return device_not_found();
    };
    match read_alerts(&state.pool, &device, state.clock.now_ms()).await {
        Ok(Some(alerts)) => Json(alerts).into_response(),
        Ok(None) => device_not_found(),
        Err(_) => database_unavailable(),
    }
}

// ---------------------------------------------------------------------------
// Device: GET /anti-theft-alerts/{device}
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct PendingEvent {
    activation_id: i64,
    #[serde(rename = "type")]
    kind: String,
    at: i64,
}

#[derive(Serialize)]
struct DeviceQuery {
    device_name: String,
    activation_id: Option<i64>,
    active: bool,
    ends_at: Option<i64>,
    numbers: Vec<AlertNumber>,
    pending: Vec<PendingEvent>,
}

/// What the device has to alert; `None` when the device is gone.
async fn read_query(
    pool: &SqlitePool,
    device: &str,
    now: i64,
) -> Result<Option<DeviceQuery>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    let Some(device_name) = sqlx::query_scalar("SELECT name FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(&mut *conn)
        .await?
    else {
        return Ok(None);
    };
    let current = vigente(&mut conn, device, now).await?;
    let numbers = read_numbers(&mut conn, device).await?;
    let pending: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT e.activation_id, e.type, e.at FROM anti_theft_events e \
         JOIN anti_theft_activations a ON a.id = e.activation_id \
         WHERE a.device_id = ? AND e.results_received = 0 \
         AND EXISTS (SELECT 1 FROM anti_theft_event_recipients r WHERE r.event_id = e.id) \
         ORDER BY e.at, e.id",
    )
    .bind(device)
    .fetch_all(&mut *conn)
    .await?;
    Ok(Some(DeviceQuery {
        device_name,
        activation_id: current.map(|(id, _)| id),
        active: current.is_some(),
        ends_at: current.map(|(_, ends_at)| ends_at),
        numbers,
        pending: pending
            .into_iter()
            .map(|(activation_id, kind, at)| PendingEvent {
                activation_id,
                kind,
                at,
            })
            .collect(),
    }))
}

/// The device's query, behind the shared identity check; changes nothing.
pub async fn device_query(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    match read_query(&state.pool, &identity.device, state.clock.now_ms()).await {
        Ok(Some(query)) => Json(query).into_response(),
        Ok(None) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

// ---------------------------------------------------------------------------
// Device: POST /anti-theft-alerts/{device}/results
// ---------------------------------------------------------------------------

/// A key that must be present, `null` allowed.
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResultsBody {
    activation_id: i64,
    #[serde(rename = "type")]
    kind: String,
    at: i64,
    results: Vec<ResultBody>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResultBody {
    name: String,
    number: String,
    #[serde(default, deserialize_with = "present_object")]
    sms: Option<StatusBody>,
    #[serde(default, deserialize_with = "present_object")]
    call: Option<StatusBody>,
}

/// An optional key that, when present, must be an object (`null` is refused).
fn present_object<'de, D>(deserializer: D) -> Result<Option<StatusBody>, D::Error>
where
    D: Deserializer<'de>,
{
    StatusBody::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusBody {
    status: String,
    #[serde(deserialize_with = "nullable")]
    at: Option<i64>,
    #[serde(deserialize_with = "nullable")]
    reason: Option<String>,
}

/// One accepted element of a results request.
struct Outcome {
    name: String,
    number: String,
    sms: Option<Status>,
    call: Option<Status>,
}

/// The results of one event.
struct Results {
    activation_id: i64,
    kind: String,
    at: i64,
    outcomes: Vec<Outcome>,
}

/// The status of `body` for the key whose success is `success` (`sent` for
/// the SMS, `done` for the call), when the combination is in the contract.
fn checked_status(body: StatusBody, success: &str) -> Option<Status> {
    let timed = matches!(body.at, Some(at) if at >= 0);
    let valid = match body.status.as_str() {
        "failed" => {
            timed
                && body
                    .reason
                    .as_deref()
                    .is_some_and(|reason| REASONS.contains(&reason))
        }
        "not_sent_offline" => body.at.is_none() && body.reason.is_none(),
        status => status == success && timed && body.reason.is_none(),
    };
    valid.then_some(Status {
        status: body.status,
        at: body.at,
        reason: body.reason,
    })
}

fn parse_results(bytes: &[u8]) -> Result<Results, String> {
    let body: ResultsBody = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if !EVENT_TYPES.contains(&body.kind.as_str()) {
        return Err(format!("unknown type {:?}", body.kind));
    }
    if body.results.is_empty() || body.results.len() > MAX_RESULTS {
        return Err(format!("results must have 1 to {MAX_RESULTS} elements"));
    }
    let mut outcomes: Vec<Outcome> = Vec::with_capacity(body.results.len());
    for (index, element) in body.results.into_iter().enumerate() {
        let position = index + 1;
        let name = valid_name(&element.name).ok_or_else(|| {
            format!("result {position}: name must have 1 to {MAX_NAME} characters")
        })?;
        if !is_e164(&element.number) {
            return Err(format!("result {position}: number is not valid"));
        }
        if outcomes.iter().any(|seen| seen.number == element.number) {
            return Err(format!("result {position}: number is repeated"));
        }
        if element.sms.is_none() && element.call.is_none() {
            return Err(format!("result {position}: needs sms or call"));
        }
        let sms = element
            .sms
            .map(|sms| checked_status(sms, "sent").ok_or(format!("result {position}: bad sms")))
            .transpose()?;
        let call = element
            .call
            .map(|call| checked_status(call, "done").ok_or(format!("result {position}: bad call")))
            .transpose()?;
        outcomes.push(Outcome {
            name,
            number: element.number,
            sms,
            call,
        });
    }
    Ok(Results {
        activation_id: body.activation_id,
        kind: body.kind,
        at: body.at,
        outcomes,
    })
}

fn invalid_result(problem: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        format!("invalid result: {problem}\n"),
    )
        .into_response()
}

/// Stores the results of the device's event, all or nothing; `None` when
/// the device has no such event.
async fn store_results(
    pool: &SqlitePool,
    device: &str,
    results: &Results,
) -> Result<Option<AlertEvent>, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let event: Option<i64> = sqlx::query_scalar(
        "SELECT e.id FROM anti_theft_events e \
         JOIN anti_theft_activations a ON a.id = e.activation_id \
         WHERE a.device_id = ? AND e.activation_id = ? AND e.type = ? AND e.at = ? \
         ORDER BY e.id LIMIT 1",
    )
    .bind(device)
    .bind(results.activation_id)
    .bind(&results.kind)
    .bind(results.at)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(event) = event else {
        return Ok(None);
    };
    for outcome in &results.outcomes {
        store_outcome(&mut tx, event, outcome).await?;
    }
    sqlx::query("UPDATE anti_theft_events SET results_received = 1 WHERE id = ?")
        .bind(event)
        .execute(&mut *tx)
        .await?;
    let shown = read_event(&mut tx, event).await?;
    tx.commit().await?;
    Ok(Some(shown))
}

/// Sets the keys an element brings on its recipient, or appends the number
/// as a new recipient with `pending` in the key it does not bring.
async fn store_outcome(
    conn: &mut SqliteConnection,
    event: i64,
    outcome: &Outcome,
) -> Result<(), sqlx::Error> {
    let known: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM anti_theft_event_recipients WHERE event_id = ? AND number = ?",
    )
    .bind(event)
    .bind(&outcome.number)
    .fetch_optional(&mut *conn)
    .await?;
    if known.is_none() {
        let pending = Status {
            status: "pending".to_string(),
            at: None,
            reason: None,
        };
        let sms = outcome.sms.as_ref().unwrap_or(&pending);
        let call = outcome.call.as_ref().unwrap_or(&pending);
        sqlx::query(
            "INSERT INTO anti_theft_event_recipients \
             (event_id, position, name, number, sms_status, sms_at, sms_reason, \
              call_status, call_at, call_reason) \
             SELECT ?1, COALESCE(MAX(position) + 1, 0), ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9 \
             FROM anti_theft_event_recipients WHERE event_id = ?1",
        )
        .bind(event)
        .bind(&outcome.name)
        .bind(&outcome.number)
        .bind(&sms.status)
        .bind(sms.at)
        .bind(&sms.reason)
        .bind(&call.status)
        .bind(call.at)
        .bind(&call.reason)
        .execute(&mut *conn)
        .await?;
        return Ok(());
    }
    if let Some(sms) = &outcome.sms {
        sqlx::query(
            "UPDATE anti_theft_event_recipients SET sms_status = ?, sms_at = ?, sms_reason = ? \
             WHERE event_id = ? AND number = ?",
        )
        .bind(&sms.status)
        .bind(sms.at)
        .bind(&sms.reason)
        .bind(event)
        .bind(&outcome.number)
        .execute(&mut *conn)
        .await?;
    }
    if let Some(call) = &outcome.call {
        sqlx::query(
            "UPDATE anti_theft_event_recipients SET call_status = ?, call_at = ?, call_reason = ? \
             WHERE event_id = ? AND number = ?",
        )
        .bind(&call.status)
        .bind(call.at)
        .bind(&call.reason)
        .bind(event)
        .bind(&outcome.number)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// The device's results of one event, behind the shared identity check.
pub async fn device_results(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let identity = match identity::authenticate(&state, device, &headers).await {
        Ok(identity) => identity,
        Err(rejection) => return rejection.into_response(),
    };
    let Ok(bytes) = axum::body::to_bytes(body, BODY_LIMIT).await else {
        return invalid_result("body is larger than 64 KiB");
    };
    let results = match parse_results(&bytes) {
        Ok(results) => results,
        Err(problem) => return invalid_result(&problem),
    };
    match store_results(&state.pool, &identity.device, &results).await {
        Ok(Some(event)) => Json(event).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "event not found\n").into_response(),
        Err(_) => database_unavailable(),
    }
}

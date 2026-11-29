//! `POST /telemetry/{device}` on the device API: a batch of fixes and samples
//! is stored only when the fingerprint the edge forwards is the one enrolled
//! for `{device}` (ADR 0003). Served on the device listener only.

pub mod batch;

use std::fmt::Display;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{FromRef, Path, State};
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::SqlitePool;

use batch::Batch;

/// Largest request body read, in bytes: 1 MiB.
const BODY_LIMIT: usize = 1024 * 1024;

/// State of the device router.
#[derive(Clone)]
pub struct DeviceState {
    pub pool: SqlitePool,
    /// Header in which the edge forwards the client certificate fingerprint.
    pub fingerprint_header: HeaderName,
}

impl FromRef<DeviceState> for SqlitePool {
    fn from_ref(state: &DeviceState) -> Self {
        state.pool.clone()
    }
}

/// The success body: the ids of the batch, in request order, new and already
/// received alike.
#[derive(Serialize)]
struct Ack<'a> {
    fixes: Vec<&'a str>,
    samples: Vec<&'a str>,
}

impl<'a> Ack<'a> {
    fn of(batch: &'a Batch) -> Self {
        Self {
            fixes: batch.fixes.iter().map(|fix| fix.id.as_str()).collect(),
            samples: batch
                .samples
                .iter()
                .map(|sample| sample.id.as_str())
                .collect(),
        }
    }
}

/// Receives one batch. Identity is checked before the body is read.
///
/// A `{device}` segment that does not decode (not valid UTF-8) names a
/// device that cannot exist, so it gets the identity-failure response, not
/// the extractor's own rejection.
pub async fn receive(
    State(state): State<DeviceState>,
    device: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let received_at = now_ms();

    let Ok(Path(device)) = device else {
        return unauthorized();
    };
    let Some(fingerprint) = single_header(&headers, &state.fingerprint_header) else {
        return unauthorized();
    };
    match is_enrolled(&state.pool, &device, fingerprint).await {
        Ok(true) => {}
        Ok(false) => return unauthorized(),
        Err(_) => return database_unavailable(),
    }

    let Ok(bytes) = axum::body::to_bytes(body, BODY_LIMIT).await else {
        return invalid("body is larger than 1 MiB");
    };
    let batch = match batch::parse(&bytes) {
        Ok(batch) => batch,
        Err(problem) => return invalid(problem),
    };

    match store(&state.pool, &device, fingerprint, &batch, received_at).await {
        Ok(true) => Json(Ack::of(&batch)).into_response(),
        Ok(false) => unauthorized(),
        Err(_) => database_unavailable(),
    }
}

/// The value of `name` when the request carries it exactly once and it is
/// visible ASCII. It is used as received, never normalised.
fn single_header<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (Some(value), None) => value.to_str().ok(),
        _ => None,
    }
}

async fn is_enrolled(
    pool: &SqlitePool,
    device: &str,
    fingerprint: &str,
) -> Result<bool, sqlx::Error> {
    let row: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ? AND fingerprint = ?")
            .bind(device)
            .bind(fingerprint)
            .fetch_optional(pool)
            .await?;
    Ok(row.is_some())
}

/// Stores the new items of the batch and sets the last contact in one
/// transaction, re-checking the fingerprint so that a replacement or
/// revocation made meanwhile applies. Returns `false`, storing nothing, when
/// it no longer matches. An item whose client id is already stored for the
/// device keeps its first values.
async fn store(
    pool: &SqlitePool,
    device: &str,
    fingerprint: &str,
    batch: &Batch,
    received_at: i64,
) -> Result<bool, sqlx::Error> {
    // Takes the write lock before the first read, so concurrent requests wait
    // on the busy timeout instead of failing on a stale snapshot.
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let enrolled: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ? AND fingerprint = ?")
            .bind(device)
            .bind(fingerprint)
            .fetch_optional(&mut *tx)
            .await?;
    if enrolled.is_none() {
        return Ok(false);
    }
    for fix in &batch.fixes {
        sqlx::query(
            "INSERT INTO fixes (device_id, client_id, lat, lon, acc, ts, prov, received_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (device_id, client_id) DO NOTHING",
        )
        .bind(device)
        .bind(&fix.id)
        .bind(fix.lat)
        .bind(fix.lon)
        .bind(fix.acc)
        .bind(fix.ts)
        .bind(fix.prov.as_str())
        .bind(received_at)
        .execute(&mut *tx)
        .await?;
    }
    for sample in &batch.samples {
        sqlx::query(
            "INSERT INTO samples (device_id, client_id, ts, battery_level, battery_charging, \
             network_type, network_signal, received_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (device_id, client_id) DO NOTHING",
        )
        .bind(device)
        .bind(&sample.id)
        .bind(sample.ts)
        .bind(sample.battery_level)
        .bind(i64::from(sample.charging))
        .bind(sample.network_type.as_str())
        .bind(sample.signal)
        .bind(received_at)
        .execute(&mut *tx)
        .await?;
    }
    // Requests can commit out of order (a slow body, a lock wait), so the last
    // contact only moves forward: it always shows the latest reception.
    // SQLite's multi-argument MAX returns NULL when any argument is NULL.
    sqlx::query("UPDATE devices SET last_contact = MAX(COALESCE(last_contact, 0), ?) WHERE id = ?")
        .bind(received_at)
        .bind(device)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

/// The one response of every identity failure, so that none reveals which
/// devices or fingerprints exist.
fn unauthorized() -> Response {
    (StatusCode::UNAUTHORIZED, "unauthorized\n").into_response()
}

/// A rejected body. The message names the first problem and is the same for
/// the same body, so the device knows a resend cannot succeed.
fn invalid(problem: impl Display) -> Response {
    (
        StatusCode::BAD_REQUEST,
        format!("invalid batch: {problem}\n"),
    )
        .into_response()
}

fn database_unavailable() -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n").into_response()
}

fn now_ms() -> i64 {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{HeaderName, Method, Request, StatusCode};
    use tower::ServiceExt;

    const FP: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const VALID: &str = r#"{"fixes":[{"id":"fix-0001","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"}]}"#;

    /// FR-TELEMETRY-003: a `{device}` that is not valid UTF-8 cannot exist,
    /// so it gets the same 401 as every other identity failure.
    #[tokio::test]
    async fn a_device_segment_that_is_not_utf8_gets_the_identity_failure() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::open_database(&dir.path().join("atalaya.db"))
            .await
            .unwrap();
        let router = crate::device_router(
            pool.clone(),
            HeaderName::from_static("x-client-cert-sha256"),
        );

        for fingerprint in [None, Some(FP)] {
            let mut request = Request::builder()
                .method(Method::POST)
                .uri("/telemetry/%FF")
                .header("content-type", "application/json");
            if let Some(fingerprint) = fingerprint {
                request = request.header("x-client-cert-sha256", fingerprint);
            }
            let response = router
                .clone()
                .oneshot(request.body(Body::from(VALID)).unwrap())
                .await
                .unwrap();

            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
            let body = axum::body::to_bytes(response.into_body(), 1024)
                .await
                .unwrap();
            assert_eq!(&body[..], b"unauthorized\n");
        }
        let fixes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fixes")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(fixes, 0);
    }

    /// TS-TELEMETRY-007: the last contact never moves backwards. A reception
    /// earlier than the stored last contact (as when an older request
    /// commits after a newer one) stores the fix and keeps the later value;
    /// a NULL last contact takes the reception time.
    #[tokio::test]
    async fn the_last_contact_only_moves_forward() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::open_database(&dir.path().join("atalaya.db"))
            .await
            .unwrap();
        let later = super::now_ms() + 86_400_000;
        sqlx::query(
            "INSERT INTO devices (id, name, fingerprint, last_contact) \
             VALUES ('ahead', 'Ahead', ?, ?), ('fresh', 'Fresh', ?, NULL)",
        )
        .bind(FP)
        .bind(later)
        .bind(FP.replace('a', "b"))
        .execute(&pool)
        .await
        .unwrap();
        let router = crate::device_router(
            pool.clone(),
            HeaderName::from_static("x-client-cert-sha256"),
        );

        for (device, fingerprint) in [("ahead", FP.to_owned()), ("fresh", FP.replace('a', "b"))] {
            let before = super::now_ms();
            let request = Request::builder()
                .method(Method::POST)
                .uri(format!("/telemetry/{device}"))
                .header("content-type", "application/json")
                .header("x-client-cert-sha256", fingerprint)
                .body(Body::from(VALID))
                .unwrap();
            let response = router.clone().oneshot(request).await.unwrap();
            let after = super::now_ms();

            assert_eq!(response.status(), StatusCode::OK);
            let received: Vec<i64> =
                sqlx::query_scalar("SELECT received_at FROM fixes WHERE device_id = ?")
                    .bind(device)
                    .fetch_all(&pool)
                    .await
                    .unwrap();
            assert_eq!(received.len(), 1);
            assert!((before..=after).contains(&received[0]));
            let last_contact: Option<i64> =
                sqlx::query_scalar("SELECT last_contact FROM devices WHERE id = ?")
                    .bind(device)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            let expected = if device == "ahead" {
                later
            } else {
                received[0]
            };
            assert_eq!(last_contact, Some(expected));
        }
    }
}

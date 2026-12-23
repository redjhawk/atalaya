//! Device identity on the device API (ADR 0003): a request is accepted only
//! when the fingerprint header the edge forwards is exactly the one enrolled
//! for the `{device}` of the route. Shared by every device route so that all
//! of them reject with the same response.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::rejection::PathRejection;
use axum::extract::{FromRef, Path};
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use sqlx::{SqliteConnection, SqlitePool};

use crate::command_connection::Connections;
use crate::retention::Clock;

/// State of the device router.
#[derive(Clone)]
pub struct DeviceState {
    pub pool: SqlitePool,
    /// Header in which the edge forwards the client certificate fingerprint.
    pub fingerprint_header: HeaderName,
    /// The open command connections, shared with the panel.
    pub connections: Connections,
    /// The server's "now" for acks.
    pub clock: Clock,
}

impl FromRef<DeviceState> for SqlitePool {
    fn from_ref(state: &DeviceState) -> Self {
        state.pool.clone()
    }
}

/// A device whose fingerprint matched when the request arrived.
pub(crate) struct Identity {
    pub device: String,
    pub fingerprint: String,
}

/// Why a request to a device route was turned away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rejection {
    Unauthorized,
    DatabaseUnavailable,
}

impl IntoResponse for Rejection {
    fn into_response(self) -> Response {
        match self {
            Self::Unauthorized => unauthorized(),
            Self::DatabaseUnavailable => database_unavailable(),
        }
    }
}

/// Checks the identity of a request to a device route, before its body.
///
/// A `{device}` segment that does not decode (not valid UTF-8) names a
/// device that cannot exist, so it gets the identity-failure response, not
/// the extractor's own rejection.
pub(crate) async fn authenticate(
    state: &DeviceState,
    device: Result<Path<String>, PathRejection>,
    headers: &HeaderMap,
) -> Result<Identity, Rejection> {
    let Ok(Path(device)) = device else {
        return Err(Rejection::Unauthorized);
    };
    let Some(fingerprint) = single_header(headers, &state.fingerprint_header) else {
        return Err(Rejection::Unauthorized);
    };
    let identity = Identity {
        device,
        fingerprint: fingerprint.to_owned(),
    };
    let mut conn = state
        .pool
        .acquire()
        .await
        .map_err(|_| Rejection::DatabaseUnavailable)?;
    match still_enrolled(&mut conn, &identity).await {
        Ok(true) => Ok(identity),
        Ok(false) => Err(Rejection::Unauthorized),
        Err(_) => Err(Rejection::DatabaseUnavailable),
    }
}

/// Whether the fingerprint is still the one enrolled for the device; run
/// inside a caller's transaction so that a replacement or revocation made
/// meanwhile applies.
pub(crate) async fn still_enrolled(
    conn: &mut SqliteConnection,
    identity: &Identity,
) -> Result<bool, sqlx::Error> {
    let row: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ? AND fingerprint = ?")
            .bind(&identity.device)
            .bind(&identity.fingerprint)
            .fetch_optional(conn)
            .await?;
    Ok(row.is_some())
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

/// The one response of every identity failure, so that none reveals which
/// devices or fingerprints exist.
pub(crate) fn unauthorized() -> Response {
    (StatusCode::UNAUTHORIZED, "unauthorized\n").into_response()
}

pub(crate) fn database_unavailable() -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n").into_response()
}

/// Server clock in Unix milliseconds.
pub(crate) fn now_ms() -> i64 {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

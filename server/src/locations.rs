//! `GET /locations/{device}?from=&to=` on the panel: the fixes of one device
//! with `from <= ts < to`, ordered by `ts` and then by reception. Read only;
//! served on the panel listener only.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

/// The query string. Other parameters are ignored.
#[derive(Deserialize)]
pub struct RangeQuery {
    from: Option<String>,
    to: Option<String>,
}

/// A range of device time in Unix ms: `from` included, `to` excluded.
#[derive(Debug, PartialEq, Eq)]
struct Range {
    from: i64,
    to: i64,
}

impl Range {
    /// Both bounds present, decimal digits only, and `to > from`.
    fn parse(from: Option<&str>, to: Option<&str>) -> Option<Self> {
        let (from, to) = (millis(from?)?, millis(to?)?);
        (to > from).then_some(Self { from, to })
    }
}

/// A non-empty run of ASCII digits that fits in an `i64`.
fn millis(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[derive(Serialize)]
struct Fixes {
    fixes: Vec<FixOut>,
}

#[derive(Serialize, sqlx::FromRow)]
struct FixOut {
    lat: f64,
    lon: f64,
    acc: f64,
    ts: i64,
    prov: String,
}

pub async fn list(
    State(pool): State<SqlitePool>,
    Path(device): Path<String>,
    query: Result<Query<RangeQuery>, QueryRejection>,
) -> Response {
    let Ok(Query(query)) = query else {
        return invalid_range();
    };
    let Some(range) = Range::parse(query.from.as_deref(), query.to.as_deref()) else {
        return invalid_range();
    };
    match device_exists(&pool, &device).await {
        Ok(true) => {}
        Ok(false) => return (StatusCode::NOT_FOUND, "unknown device\n").into_response(),
        Err(_) => return database_unavailable(),
    }
    match fixes_in(&pool, &device, &range).await {
        Ok(fixes) => ([(header::CACHE_CONTROL, "no-store")], Json(Fixes { fixes })).into_response(),
        Err(_) => database_unavailable(),
    }
}

/// A revoked device keeps its row, so it exists.
async fn device_exists(pool: &SqlitePool, device: &str) -> Result<bool, sqlx::Error> {
    let row: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE id = ?")
        .bind(device)
        .fetch_optional(pool)
        .await?;
    Ok(row.is_some())
}

/// Ties on `ts` follow `id`, the insertion (reception) order.
async fn fixes_in(
    pool: &SqlitePool,
    device: &str,
    range: &Range,
) -> Result<Vec<FixOut>, sqlx::Error> {
    sqlx::query_as(
        "SELECT lat, lon, acc, ts, prov FROM fixes \
         WHERE device_id = ? AND ts >= ? AND ts < ? ORDER BY ts, id",
    )
    .bind(device)
    .bind(range.from)
    .bind(range.to)
    .fetch_all(pool)
    .await
}

fn invalid_range() -> Response {
    (StatusCode::BAD_REQUEST, "invalid range\n").into_response()
}

fn database_unavailable() -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n").into_response()
}

#[cfg(test)]
mod tests {
    use super::Range;

    #[test]
    fn only_plain_decimal_bounds_with_to_after_from_parse() {
        assert_eq!(
            Range::parse(Some("007"), Some("10")),
            Some(Range { from: 7, to: 10 })
        );
        for bad in [
            "+5",
            " 5",
            "5 ",
            "-1",
            "1.5",
            "1e3",
            "abc",
            "",
            "99999999999999999999",
        ] {
            assert_eq!(Range::parse(Some(bad), Some("100")), None, "{bad:?}");
        }
        assert_eq!(Range::parse(Some("10"), Some("10")), None);
        assert_eq!(Range::parse(None, Some("10")), None);
        assert_eq!(Range::parse(Some("0"), None), None);
    }
}

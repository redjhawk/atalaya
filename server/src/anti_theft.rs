//! Anti-theft mode cycle (#145): activation, renewal, deactivation and
//! expiry, on the panel; the device reads its state on the device API.
//!
//! Stub of the tests stage: the behaviour is not implemented yet.

use sqlx::SqlitePool;

use crate::retention::Clock;

/// Closes every unclosed activation whose end is at or before `now`.
pub async fn expire_due(_pool: &SqlitePool, _now: i64) -> Result<usize, sqlx::Error> {
    Ok(0)
}

/// One expiry pass at the clock's "now"; a failure is logged to stderr.
pub async fn tick(_pool: &SqlitePool, _clock: &Clock) {}

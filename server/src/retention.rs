//! Retention of fixes and samples: the purge and its time source.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::SqlitePool;
use tokio::sync::watch;

/// Longest time between two purges while the server runs.
pub const PURGE_INTERVAL: Duration = Duration::from_secs(3600);

/// Rows deleted by one purge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Purged {
    pub fixes: u64,
    pub samples: u64,
}

/// Deletes the fixes and samples whose age at `now_ms` is strictly greater
/// than `retention`. The age counts from each row's `ts` (device clock).
pub async fn purge(
    _pool: &SqlitePool,
    _now_ms: i64,
    _retention: Duration,
) -> Result<Purged, sqlx::Error> {
    Err(sqlx::Error::Protocol("purge is not implemented".into()))
}

/// Time source of the purge. Cheap to clone; clones share the same time.
#[derive(Clone)]
pub struct Clock(Source);

#[derive(Clone)]
enum Source {
    System,
    Manual(Arc<watch::Sender<i64>>),
}

impl Clock {
    pub fn system() -> Self {
        Self(Source::System)
    }

    pub fn manual(now_ms: i64) -> Self {
        Self(Source::Manual(Arc::new(watch::channel(now_ms).0)))
    }

    pub fn now_ms(&self) -> i64 {
        match &self.0 {
            Source::System => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as i64)
                .unwrap_or_default(),
            Source::Manual(time) => *time.borrow(),
        }
    }

    pub fn set(&self, now_ms: i64) {
        match &self.0 {
            Source::System => panic!("a system clock cannot be set"),
            Source::Manual(time) => {
                time.send_replace(now_ms);
            }
        }
    }

    pub fn advance(&self, by: Duration) {
        let by = i64::try_from(by.as_millis()).unwrap_or(i64::MAX);
        self.set(self.now_ms().saturating_add(by));
    }

    /// Completes once the clock reads at least `deadline_ms`.
    pub async fn sleep_until(&self, _deadline_ms: i64) {
        // Not implemented yet.
        std::future::pending::<()>().await
    }
}

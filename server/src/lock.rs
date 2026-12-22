//! Lock schedules, manual lock orders and the lock state (#127).

use sqlx::SqlitePool;

use crate::Connections;
use crate::lock_schedule::Zone;
use crate::retention::Clock;

/// What one slot-change tick could not do.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TickReport {
    /// `(device id, error)` of every device whose evaluation failed.
    pub failed: Vec<(String, String)>,
}

/// Evaluates the slot changes of every device at the clock's "now".
pub async fn tick(
    pool: &SqlitePool,
    clock: &Clock,
    zone: &Zone,
    connections: &Connections,
) -> TickReport {
    let _ = (pool, clock, zone, connections);
    TickReport::default()
}

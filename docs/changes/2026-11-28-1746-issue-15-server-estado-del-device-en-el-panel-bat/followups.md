# Follow-ups of #15

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `type Row` in `server/src/status.rs:41` is a 6-tuple; `battery_level` and `netw

**Problem:** `type Row` in `server/src/status.rs:41` is a 6-tuple; `battery_level` and `network_signal` are both `Option<i64>`, so a reordered SELECT would still compile.

**Suggested work:** replace it with `#[derive(sqlx::FromRow)] struct Row { last_contact, ts, battery_level, battery_charging, network_type, network_signal }` and destructure by field name in `status_of`, matching `server/src/locations.rs:48`.

## R1-02 Problem:** `server/src/status.rs:76` duplicates the `database unavailable` 503 response in

**Problem:** `server/src/status.rs:76` duplicates the `database unavailable` 503 response inline; `server/src/locations.rs:109` has another private copy.

**Suggested work:** call the existing `crate::identity::database_unavailable()` from `status.rs` (and `locations.rs`), so the panel's error bodies cannot drift.

## R1-03 Problem:** `server/src/status.rs:69` mixes the SQL read with HTTP mapping in `show`, unlik

**Problem:** `server/src/status.rs:69` mixes the SQL read with HTTP mapping in `show`, unlike `server/src/locations.rs:80-89`.

**Suggested work:** extract `async fn status_row(pool: &SqlitePool, device: &str) -> Result<Option<Row>, sqlx::Error>` and match on its result in `show`.

## R1-04 Problem:** in `server/tests/browser/mod.rs:655`, `routed` is computed for every request an

**Problem:** in `server/tests/browser/mod.rs:655`, `routed` is computed for every request and then discarded for non-panel hosts, which makes the precedence harder to read.

**Suggested work:** fold the lookup into one `if host != self.panel_host { None } else if let Some(..) = self.routes.iter().find(..) { .. } else if path.starts_with("/locations/") { .. } else { .. }` chain.

# Follow-ups of #16

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** TC-029 (`server/tests/commands.rs:523`) closes the pool, so query and ack fail 

**Problem:** TC-029 (`server/tests/commands.rs:523`) closes the pool, so query and ack fail in `identity::authenticate` and never reach the transaction in `commands::deliver` / `commands::apply` (`server/src/commands.rs:223`, `:291`). The 'no partial change' half of FR-COMMAND-022 is shown by code inspection, not by the test.

**Suggested work:** if a later change touches the delivery path, add a test case where authentication succeeds and the failure happens inside the transaction (for example, another connection holds a write lock past the busy timeout), then check the command is still `pending`.

## R1-02 Problem:** `telemetry::store` repeats the `SELECT 1 FROM devices WHERE id = ? AND fingerpr

**Problem:** `telemetry::store` repeats the `SELECT 1 FROM devices WHERE id = ? AND fingerprint = ?` check that `identity::still_enrolled` now provides, and `receive` destructures `Identity` into `(device, fingerprint)` (`server/src/telemetry.rs:58`, `:80-98`).

**Suggested work:** make `store` take `&Identity`, call `still_enrolled(&mut tx, identity)` in place of the inline query, and bind `&identity.device` in the inserts, as `commands::deliver` and `commands::apply` do.

## R1-03 Problem:** the column list read by `Command::from_row` is written out in three SQL strings

**Problem:** the column list read by `Command::from_row` is written out in three SQL strings in `server/src/commands.rs` (lines 165, 233, 301).

**Suggested work:** define `const COMMAND_COLUMNS` next to `Command::from_row` and build the queries from it, or name the three dependent queries in the `from_row` doc comment.

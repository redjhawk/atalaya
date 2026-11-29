# Follow-ups of #17

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Problem:** `try_send_command` (`server/src/command_connection.rs:399`) returns `Result<Res

**Problem:** `try_send_command` (`server/src/command_connection.rs:399`) returns `Result<Result<Delivery, End>, sqlx::Error>`, flattened by `send_command` with `.unwrap_or(Ok(Delivery::NotSent))`. The caller has to decode three outcomes from the shape alone.

**Suggested work:** Introduce a private `SendOutcome` enum, or return `Result<Delivery, End>` and map `sqlx::Error` to `Delivery::NotSent` through a small helper.

## R1-03 Problem:** All four fields of `Command` (`server/src/commands.rs:70`) are `pub`, but outsi

**Problem:** All four fields of `Command` (`server/src/commands.rs:70`) are `pub`, but outside the module only `refresh` uses `id` and `status`.

**Suggested work:** Keep `kind` and `created_at` private, or add a `with_status(self, CommandStatus) -> Self` method so that all the fields can stay private.

## R1-04 Problem:** `panel_router` (`server/src/lib.rs:122`) builds its own `Connections`, which no

**Problem:** `panel_router` (`server/src/lib.rs:122`) builds its own `Connections`, which no device router registers in. `device_router` and `panel_router` built separately therefore do not work together for refresh delivery.

**Suggested work:** Make `routers` the public way to build both routers, and remove or deprecate the separate constructors. At least, document them as meant for tests that ignore command connections.

## R1-05 Problem:** `close_all` runs both in the shutdown task (`server/src/lib.rs:215`) and after

**Problem:** `close_all` runs both in the shutdown task (`server/src/lib.rs:215`) and after `try_join!` (`server/src/lib.rs:221`), and nothing says why.

**Suggested work:** Add a comment saying that the second call covers a `serve` that returns an error without a shutdown signal, or drop one of the two calls.

## R1-06 Problem:** `latest` (`server/src/locations.rs:132`) repeats the sequence from `list` (`ser

**Problem:** `latest` (`server/src/locations.rs:132`) repeats the sequence from `list` (`server/src/locations.rs:69`): decode the path, run `device_exists`, then answer `unknown_device` or `database_unavailable`.

**Suggested work:** Extract `async fn require_device(pool, device) -> Result<(), Response>` and use it in both handlers.

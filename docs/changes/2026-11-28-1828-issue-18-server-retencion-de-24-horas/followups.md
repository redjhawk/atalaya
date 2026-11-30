# Follow-ups of #18

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Reuse `crate::identity::now_ms()` in `Clock::now_ms` for `Source::System` (server/src/rete

Reuse `crate::identity::now_ms()` in `Clock::now_ms` for `Source::System` (server/src/retention.rs:69) instead of re-implementing it.

## R1-02 Expose `retention::millis` as `pub(crate)` or a ms constant and use it in server/src/lib.r

Expose `retention::millis` as `pub(crate)` or a ms constant and use it in server/src/lib.rs:270.

## R1-03 Use `u64::try_from(wait).unwrap_or_default()` at server/src/retention.rs:93.

Use `u64::try_from(wait).unwrap_or_default()` at server/src/retention.rs:93.

## R1-04 Consider a separate `ManualClock` handle so `set`/`advance` cannot be called on the system

Consider a separate `ManualClock` handle so `set`/`advance` cannot be called on the system clock (server/src/retention.rs:61).

## R1-05 Move the CLI-specific config rule into `config.rs` (e.g. `Config::for_cli_from_env`) inste

Move the CLI-specific config rule into `config.rs` (e.g. `Config::for_cli_from_env`) instead of filtering `RETENTION_HOURS` in server/src/main.rs:42.

## R1-06 Add `DEFAULT_RETENTION_HOURS: u32 = 24` next to `MAX_RETENTION_HOURS` in server/src/config

Add `DEFAULT_RETENTION_HOURS: u32 = 24` next to `MAX_RETENTION_HOURS` in server/src/config.rs:119.

## R1-07 Derive test epochs from `common::T` and `H` (server/tests/retention.rs:15, server/tests/re

Derive test epochs from `common::T` and `H` (server/tests/retention.rs:15, server/tests/retention_server.rs:14).

## R1-08 Replace the word-based checks in server/tests/retention_readme.rs:22 with an assertion on

Replace the word-based checks in server/tests/retention_readme.rs:22 with an assertion on the documented `RETENTION_HOURS` row (default and range), or drop the negative `forever` test.

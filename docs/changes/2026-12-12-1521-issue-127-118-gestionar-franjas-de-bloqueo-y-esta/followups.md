# Follow-ups of #127

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 `server/src/lock.rs:172`: replace `i64::try_from(position).unwrap_or(i64::MAX)` with an `e

`server/src/lock.rs:172`: replace `i64::try_from(position).unwrap_or(i64::MAX)` with an `expect` stating the schedule count is bounded, so an impossible case is not silently masked.

## R1-02 `server/src/lock.rs:101`: match `Lock`/`Unlock` explicitly (or return `Option<Self>`) in `

`server/src/lock.rs:101`: match `Lock`/`Unlock` explicitly (or return `Option<Self>`) in `Desired::of` so the precondition is visible.

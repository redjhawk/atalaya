# Follow-ups of #263

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Re-wrap the doc comment on `Command::from_row` in `server/src/commands.rs:120` to 100 colu

Re-wrap the doc comment on `Command::from_row` in `server/src/commands.rs:120` to 100 columns.

## R1-02 Consider extracting a shared helper for `show` and `replies` in `server/src/device_info.rs

Consider extracting a shared helper for `show` and `replies` in `server/src/device_info.rs:331` (path check, acquire, device_exists, query, read_response) when a third read appears.

## R1-03 Avoid `object.clone()` in `object` at `server/src/device_info.rs:532` by borrowing or taki

Avoid `object.clone()` in `object` at `server/src/device_info.rs:532` by borrowing or taking ownership.

## R1-04 Introduce a `RequestStatus` enum for the request statuses used in `store_reply`, `ensure_r

Introduce a `RequestStatus` enum for the request statuses used in `store_reply`, `ensure_request` and `apply_ack_error` in `server/src/device_info.rs` (around line 434), following `CommandStatus` in `server/src/commands.rs`.

# Follow-ups of #131

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `Mode` wire strings are written twice (serde renames and `as_str`) in `server/s

**Problem:** `Mode` wire strings are written twice (serde renames and `as_str`) in `server/src/call_policy.rs:25-48`.

**Suggested work:** use `#[serde(rename_all = "SCREAMING_SNAKE_CASE")]` or serialize through `as_str`, so names live in one place.

## R1-02 Problem:** `server/src/call_policy.rs:19` imports `BODY_LIMIT` and `is_e164` from `contact

**Problem:** `server/src/call_policy.rs:19` imports `BODY_LIMIT` and `is_e164` from `contact_sync`, coupling two feature modules.

**Suggested work:** move shared phone validation and body limit to a neutral module used by both.

## R1-03 Problem:** `CommandType::parse` in `server/src/commands.rs:38` repeats the wire names of i

**Problem:** `CommandType::parse` in `server/src/commands.rs:38` repeats the wire names of its serde renames.

**Suggested work:** keep one source for the names, as for `Mode`.

# Follow-ups of #232

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Consider replacing `by: &str` in `change` (server/src/anti_theft.rs:277) with a small `Act

Consider replacing `by: &str` in `change` (server/src/anti_theft.rs:277) with a small `Actor { Panel, Device }` enum exposing `as_str()`.

## R1-02 In `device_activate` (server/src/anti_theft.rs:480) split the NoActive arm from `Err(_)` f

In `device_activate` (server/src/anti_theft.rs:480) split the NoActive arm from `Err(_)` for readability.

## R1-03 Re-wrap the new `events` bullet in server/README.md:597 to 120 columns.

Re-wrap the new `events` bullet in server/README.md:597 to 120 columns.

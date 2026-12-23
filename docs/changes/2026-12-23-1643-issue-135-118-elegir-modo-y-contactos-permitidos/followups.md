# Follow-ups of #135

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Extract a shared `device_exists` helper for `SELECT 1 FROM devices WHERE id = ?` (server/s

Extract a shared `device_exists` helper for `SELECT 1 FROM devices WHERE id = ?` (server/src/call_policy_panel.rs:71, call_policy.rs:161 and :215, commands.rs:206, locations.rs:86, lock.rs:119) and reuse it.

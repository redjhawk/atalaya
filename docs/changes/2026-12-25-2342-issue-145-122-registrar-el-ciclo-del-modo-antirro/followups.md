# Follow-ups of #145

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Single source for the vigente anti-theft query

Issue: https://github.com/redjhawk/atalaya/issues/224

**Problem:** `server/src/anti_theft.rs:123` (`vigente`) and `:437` (`device_status`) each contain the SQL `device_id = ? AND ended_at IS NULL AND ends_at > ?`.

**Work:** Write one helper that returns the vigente row (or its `ends_at`) and use it in both places.

**If left as is:** If someone edits the vigente rule in one copy only, device_status will report a different anti-theft state than the rest of the module.

## R1-02 In `server/src/anti_theft.rs` around lines 295-321, replace the literals 'ACTIVATED', 'REN

In `server/src/anti_theft.rs` around lines 295-321, replace the literals 'ACTIVATED', 'RENEWED', 'DEACTIVATED' and 'panel' with consts or an enum, matching how EXPIRED is already handled.

## R1-03 In `server/src/anti_theft.rs` around line 350, pull the clock read and the PathRejection t

In `server/src/anti_theft.rs` around line 350, pull the clock read and the PathRejection to device_not_found mapping shared by `show`, `history` and `act` into one helper.

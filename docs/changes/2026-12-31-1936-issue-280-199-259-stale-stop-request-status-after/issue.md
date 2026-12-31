# Issue #280 [#199 › #259] Stale stop_request.status after an annulled STOP_ALARM

**Problem:** `server/src/anti_theft_alarm.rs:90` falls back to `pending` when the STOP_ALARM row was deleted on alarm end (FR-ALARM-022).

**Work:** keep the stop request's last known status on the alarm row (or report a terminal state when the command is gone), and add a test: stop requested while offline, then device reports STOPPED/timeout.

**If left as is:** The API reports stop_request.status = pending forever for an ended alarm whose STOP_ALARM was annulled; any client reading it after the end gets a stale, wrong value.

Part of #259. From review finding R1-01 on #279 (`docs/changes/2026-12-31-1718-issue-259-142-199-142-hacer-sonar-y-parar-la-alar/followups.md`).

## Comments by trusted authors


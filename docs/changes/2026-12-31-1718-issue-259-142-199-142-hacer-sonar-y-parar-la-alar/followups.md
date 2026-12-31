# Follow-ups of #259

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Stale stop_request.status after an annulled STOP_ALARM

Issue: https://github.com/redjhawk/atalaya/issues/280

**Problem:** `server/src/anti_theft_alarm.rs:90` falls back to `pending` when the STOP_ALARM row was deleted on alarm end (FR-ALARM-022).

**Work:** keep the stop request's last known status on the alarm row (or report a terminal state when the command is gone), and add a test: stop requested while offline, then device reports STOPPED/timeout.

**If left as is:** The API reports stop_request.status = pending forever for an ended alarm whose STOP_ALARM was annulled; any client reading it after the end gets a stale, wrong value.

## R1-02 Bind `ALARM_MS` in the DUE_ORDERS SQL instead of the `900000` literal (`server/src/anti_th

Bind `ALARM_MS` in the DUE_ORDERS SQL instead of the `900000` literal (`server/src/anti_theft_alarm.rs:260`).

## R1-03 Consider an `AlarmStatus` enum with `parse`/`as_str` like `CommandStatus` in `server/src/a

Consider an `AlarmStatus` enum with `parse`/`as_str` like `CommandStatus` in `server/src/anti_theft_alarm.rs:63`.

## R1-04 Comment why `anti_theft_alarm::expire_device` errors are ignored in `server/src/command_co

Comment why `anti_theft_alarm::expire_device` errors are ignored in `server/src/command_connection.rs:315`.

## R1-05 Keep a single `anti_theft_alarm::expire_in` call on the Activate path in `server/src/anti_

Keep a single `anti_theft_alarm::expire_in` call on the Activate path in `server/src/anti_theft.rs:352`.

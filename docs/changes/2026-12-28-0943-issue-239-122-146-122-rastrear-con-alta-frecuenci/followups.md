# Follow-ups of #239

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Problem:** `TrackingStatus` (apps/locator/app/src/main/java/com/jorge/locator/tracking/Tra

**Problem:** `TrackingStatus` (apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingStatus.kt:6) takes three adjacent Boolean parameters (`location`, `highFrequency`, `reduced`), which are easy to swap at a call site.

**Suggested work:** use named arguments in `LocationServiceCore.trackingState()`.

## R1-03 Problem:** `applyMode(initial: Boolean = false)` in apps/locator/app/src/main/java/com/jor

**Problem:** `applyMode(initial: Boolean = false)` in apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt:215 is a flag argument.

**Suggested work:** have `watchAntiTheft()` set `highFrequency` and call `tracker.setHighFrequency` directly, then drop the flag (and update TS-ATTRACK-008).

## R1-04 Problem:** `known.isActiveAt(now) || endsAt == null` in apps/locator/app/src/main/java/com

**Problem:** `known.isActiveAt(now) || endsAt == null` in apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt:230 checks endsAt twice.

**Suggested work:** read `val endsAt = known.endsAt ?: return` first, so there is a single null check.

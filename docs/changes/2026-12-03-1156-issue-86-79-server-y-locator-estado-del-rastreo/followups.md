# Follow-ups of #86

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `TrackingState.state` is a free `String` with companion constants; the `since`

**Problem:** `TrackingState.state` is a free `String` with companion constants; the `since` only with STILL invariant lives in KDoc.

**Suggested work:** Use an enum with `@SerialName` wire values, or a sealed type where only `Still` carries `since`.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/location/Report.kt:8`

## R1-02 Problem:** `stateForSample()` reads like a query but mutates `lastSent`, hidden behind the

**Problem:** `stateForSample()` reads like a query but mutates `lastSent`, hidden behind the `tracking` lambda passed to OneShot.

**Suggested work:** Rename after the effect or set `lastSent` where the report is emitted.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt:179`

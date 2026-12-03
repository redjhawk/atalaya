# Follow-ups of #85

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** reduced branch of `openMoving()` duplicates `openMovingRequest()`.

**Problem:** reduced branch of `openMoving()` duplicates `openMovingRequest()`.
**Work:** build the `ActiveRequest` once and share one subscribe helper.
**Where:** apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt:131

## R1-02 Problem:** reduced mode held in `LocationServiceCore` and `Tracker`, reset separately.

**Problem:** reduced mode held in `LocationServiceCore` and `Tracker`, reset separately.
**Work:** keep a single source of truth or document why both exist.
**Where:** apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt:52

## R1-03 Problem:** RuntimeException caught in both `AndroidBatteryMonitor.start` and `LocationServ

**Problem:** RuntimeException caught in both `AndroidBatteryMonitor.start` and `LocationServiceCore.watchBattery`.
**Work:** keep the guard only in the Android adapter.
**Where:** apps/locator/app/src/main/java/com/jorge/locator/service/AndroidBatteryMonitor.kt:23

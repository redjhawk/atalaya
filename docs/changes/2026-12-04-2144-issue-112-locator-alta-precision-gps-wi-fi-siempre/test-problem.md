# Locked tests that contradict the specification (#112)

The implementation (`Tracker.kt`, `TrackingLocation.kt`, `AndroidTrackingLocation.kt`) already follows
TS-HIACC-001 – TS-HIACC-006. The suite (`assembleDebug lintDebug testDebugUnitTest`) builds and lints. 338 of 344
tests pass. Five of the six failures are wrong locked tests, and the sixth checks the README:

## 1. `opened.none { HIGH }` after `reducedMoving()` (4 tests)

`TrackingHarness.reducedMoving()` does `start(BOOT)` with a normal battery, then `at(60_000)` and `battery(14, false)`.
So the device spends 60 s in normal tracking, moving, with Play services. By FR-HIACC-001 / TS-HIACC-001 (and TC-001),
it must open a HIGH moving request then. `tracking.opened` records every request ever opened, so it always holds that
HIGH request, and `opened.none { it.kind == HIGH }` cannot be true:

- `LowBatteryMovingTest` TC-223 (line 23 / 26)
- `LowBatteryNotificationTest` TC-235 (line 52 / 56)
- `LowBatteryStillTest` TC-231 "still in reduced tracking takes the balanced stop point" (line 91 / 97)
- `LowBatteryModeTest` TC-218 (line 156 / 162). This test also plugs in at 120 000, which returns to normal tracking
  while moving. By TS-HIACC-005 that opens a HIGH request (and the test's own `plugged` shape is `"moving"`, which the
  harness defines as HIGH), so "none HIGH" is false for two reasons.

Fix: check only the requests opened after the drop to reduced tracking (for example, record `tracking.opened.size`
after `reducedMoving()` and check the rest). In TC-218, check only the window before plug-in and after unplugging. Or
start these tests with `batteryAtStart(14)`, as `HighReducedTest` does.

## 2. `HighReducedTest` TC-005 "battery recovering to the threshold" (line 36)

The test raises the battery to 15 % unplugged and expects normal tracking. The reduced mode has hysteresis
(`LowBattery.kt`: it enters below 15 % and leaves at 20 % or when charging, FR-LOWBATT). At 15 % it stays reduced. The
issue puts "Cambiar los umbrales del modo reducido" out of scope, so the code must not change. Fix: use 20 % (the exit
threshold) or `battery(15, true)`.

## 3. Fixed in this run: `HighAccuracyDocsTest` TC-023

The test looks for the literal text "`dumpsys batterystats`". I reworded checklist item 54 in `apps/locator/README.md`
to contain it.

# Follow-ups of #83

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `playServices` travels through LocationServiceCore into Tracker and AndroidTrac

**Problem:** `playServices` travels through LocationServiceCore into Tracker and AndroidTrackingLocation although the caller already selects `UnavailableActivityRecognition`.

**Suggested work:** let `recognition.start` signal unavailability and move the request-kind choice into the TrackingLocation adapter, so the flag no longer crosses the core.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt:37`, `tracking/Tracker.kt:22,28,41`.

## R1-02 Problem:** `add(fix: Fix)` repeats the store, IOException/SecurityException handling and d

**Problem:** `add(fix: Fix)` repeats the store, IOException/SecurityException handling and dropOld logic of `add(report)`.

**Suggested work:** extract a private `storeAndTrim(element)` used by both overloads.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt:54`.

## R1-03 Problem:** `settle()`, `stop()` and the STOPPING branch of `onActivity` each cancel `stopT

**Problem:** `settle()`, `stop()` and the STOPPING branch of `onActivity` each cancel `stopTimeout` and close `active` inline.

**Suggested work:** add a private `closeActive()` that cancels and nulls `stopTimeout` and closes and nulls `active`, and call it from all three.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt:44-64,111-117`.

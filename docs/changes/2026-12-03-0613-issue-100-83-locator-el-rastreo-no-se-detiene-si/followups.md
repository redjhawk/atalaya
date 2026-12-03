# Follow-ups of #100

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `noMovement?.cancel(); noMovement = null` is repeated in `stop()` and `startSto

**Problem:** `noMovement?.cancel(); noMovement = null` is repeated in `stop()` and `startStopping()`.

**Work:** extract a private `cancelNoMovement()` helper in `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` (around line 151).

## R1-02 Problem:** `FusedRequestMappingTest` asserts priority against the literal `102`.

**Problem:** `FusedRequestMappingTest` asserts priority against the literal `102`.

**Work:** use `Priority.PRIORITY_BALANCED_POWER_ACCURACY` in `apps/locator/app/src/test/java/com/jorge/locator/service/FusedRequestMappingTest.kt` line 22.

## R1-03 Problem:** `recorded` in `FusedRequestMappingTest.kt` (line 12) hand-copies Tracker's requ

**Problem:** `recorded` in `FusedRequestMappingTest.kt` (line 12) hand-copies Tracker's request values and the comment claims they are what TC-174 recorded.

**Work:** reword the comment or derive the inputs from the fake provider's `opened` list after a tracking run.

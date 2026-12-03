# Follow-ups of #84

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Rename parameter `k` in `openMovingRequest` to `requestKind` in apps/locator/app/src/main/

Rename parameter `k` in `openMovingRequest` to `requestKind` in apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt:120.

## R1-02 Extract a `resetAccuracy()` helper or fold `high`/`goodInRow` into one state in apps/locat

Extract a `resetAccuracy()` helper or fold `high`/`goodInRow` into one state in apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt:86.

## R1-03 Give `RequestKind` `fused`/`high` properties to replace `FUSED_KINDS`/`HIGH_KINDS` sets, i

Give `RequestKind` `fused`/`high` properties to replace `FUSED_KINDS`/`HIGH_KINDS` sets, in apps/locator/app/src/main/java/com/jorge/locator/service/AndroidTrackingLocation.kt:83.

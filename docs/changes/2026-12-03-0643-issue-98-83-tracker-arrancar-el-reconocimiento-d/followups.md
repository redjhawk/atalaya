# Follow-ups of #98

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Remove the 'Issue #98: TC-182 ...' comment in `apps/locator/app/src/test/java/com/jorge/lo

Remove the 'Issue #98: TC-182 ...' comment in `apps/locator/app/src/test/java/com/jorge/locator/Fakes.kt:77`; the TC mapping lives in the change folder's testcases.md.

## R1-02 Consider keeping `subscribe` in `apps/locator/app/src/main/java/com/jorge/locator/tracking

Consider keeping `subscribe` in `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt:213` a pure guard and calling `tryRecognition()` explicitly at the reading handlers that need it.

## R1-03 Move the `!recognizing && playServices` precondition into `launchRecognitionCheck()` in `a

Move the `!recognizing && playServices` precondition into `launchRecognitionCheck()` in `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt:67` so `start()` calls it unconditionally.

## R1-04 Replace the `Pair<TrackingHarness, List<Any>>` from `stillAfterLateGrant()` in `apps/locat

Replace the `Pair<TrackingHarness, List<Any>>` from `stillAfterLateGrant()` in `apps/locator/app/src/test/java/com/jorge/locator/tracking/LateGrantTest.kt:36` with a data class with named fields.

## R1-05 Carry the expected one-shot result in the case table, or split the 'other start' case, in

Carry the expected one-shot result in the case table, or split the 'other start' case, in `apps/locator/app/src/test/java/com/jorge/locator/tracking/LateGrantTest.kt:91`.

## R1-06 Rename `collapsed()` to `withoutConsecutiveRepeats()` or add a KDoc in `apps/locator/app/s

Rename `collapsed()` to `withoutConsecutiveRepeats()` or add a KDoc in `apps/locator/app/src/test/java/com/jorge/locator/tracking/LateGrantTest.kt:52`.

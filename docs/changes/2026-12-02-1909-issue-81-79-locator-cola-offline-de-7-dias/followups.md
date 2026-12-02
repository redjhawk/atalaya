# Follow-ups of #81

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Rename test constant `H` to `HOUR` in `apps/locator/app/src/test/java/com/jorge/locator/qu

Rename test constant `H` to `HOUR` in `apps/locator/app/src/test/java/com/jorge/locator/queue/QueueHarness.kt:49` for consistency with `DAY`/`WEEK`.

## R1-02 In `apps/locator/app/src/test/java/com/jorge/locator/queue/DiscardTest.kt` (~47, 163, 177,

In `apps/locator/app/src/test/java/com/jorge/locator/queue/DiscardTest.kt` (~47, 163, 177, 191) express clock inputs as offsets from T0 (e.g. `at(T0 + WEEK)`, `at(T0 + 167 * HOUR)`) so boundaries are visible.

## R1-03 Write `MAX_AGE_MS` in `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue

Write `MAX_AGE_MS` in `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt:150` as `7L * 24 * 60 * 60 * 1000` or `TimeUnit.DAYS.toMillis(7)`.

# Follow-ups of #25

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `StatusActivity.onCreate` calls `screen.shown()` + `render()`, and `onResume` r

**Problem:** `StatusActivity.onCreate` calls `screen.shown()` + `render()`, and `onResume` runs right after it and calls `returnedToForeground()` + `render()`, so the first launch does the work twice.

**Suggested work:** refresh and render only in `onResume`, and let `onCreate` just build the view.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/StatusActivity.kt:27`

## R1-02 Problem:** `StatusPresenter.kt` has twelve public top-level text constants (`VERSION_PREFI

**Problem:** `StatusPresenter.kt` has twelve public top-level text constants (`VERSION_PREFIX`, `GRANTED`, `NO_DATA`, ...) that pollute the `com.jorge.locator.status` package.

**Suggested work:** make them `private` or group them in a private `object Texts`.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/status/StatusPresenter.kt:8`

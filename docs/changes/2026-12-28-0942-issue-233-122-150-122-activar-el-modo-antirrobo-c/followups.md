# Follow-ups of #233

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `StatusActivity.render()` (apps/locator/app/src/main/java/com/jorge/locator/Sta

**Problem:** `StatusActivity.render()` (apps/locator/app/src/main/java/com/jorge/locator/StatusActivity.kt:79) recomputes `presentAntiTheft(antiTheft.view, ZoneId.systemDefault())` while `StatusScreen` already exposes `content.antiTheft`.
**Work:** use one path: either render from `screen.content.antiTheft` or drop the field and parameter from `StatusScreen`.

## R1-03 Problem:** `AntiTheft.start` (apps/locator/app/src/main/java/com/jorge/locator/antitheft/A

**Problem:** `AntiTheft.start` (apps/locator/app/src/main/java/com/jorge/locator/antitheft/AntiTheft.kt:49) hardcodes `Dispatchers.Main` inside a scope that is already Main.
**Work:** rely on the injected scope's dispatcher and drop `withContext`.

## R1-04 Problem:** `LocatorApplication.kt:155` repeats the lookup and fallback in `status()` and `

**Problem:** `LocatorApplication.kt:155` repeats the lookup and fallback in `status()` and `activate()`.
**Work:** extract a helper taking the call as a lambda, or move the adapter into the `antitheft` package.

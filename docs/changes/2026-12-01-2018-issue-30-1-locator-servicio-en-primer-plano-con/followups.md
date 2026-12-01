# Follow-ups of #30

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Drop unused `ServiceNotification.actions`, `expandedText` and `Importance.DEFAULT`/`HIGH`

Drop unused `ServiceNotification.actions`, `expandedText` and `Importance.DEFAULT`/`HIGH` in `apps/locator/app/src/main/java/com/jorge/locator/foreground/NotificationSurface.kt` until a spec needs them.

## R1-03 Map `LocationServiceCore.CHANNEL.importance` to the Android constant in `apps/locator/app/

Map `LocationServiceCore.CHANNEL.importance` to the Android constant in `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt:47`, or remove `importance` from `Channel`.

## R1-04 Extract a private `tryStartForeground(notification, type): Boolean` in `apps/locator/app/s

Extract a private `tryStartForeground(notification, type): Boolean` in `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` and use it from `Surface.startForeground` and `satisfyForegroundContract`; merge the identical catch bodies.

## R2-01 Problem:** `ServiceNotification.actions`, `expandedText` and `Importance.DEFAULT/HIGH` (`a

**Problem:** `ServiceNotification.actions`, `expandedText` and `Importance.DEFAULT/HIGH` (`apps/locator/app/src/main/java/com/jorge/locator/foreground/NotificationSurface.kt:5-12`) are never set by production code and ignored by `LocationService.build`.

**Suggested work:** Remove them together with the assertions in `LocationServiceCoreTest.kt:170-172`, or render them in `build`, when a spec touches the notification next.

## R2-02 Problem:** `LocationService.kt:47` hardcodes `NotificationManager.IMPORTANCE_LOW` instead

**Problem:** `LocationService.kt:47` hardcodes `NotificationManager.IMPORTANCE_LOW` instead of mapping `LocationServiceCore.CHANNEL.importance`.

**Suggested work:** Map `Importance` to the Android constant so the core's channel is the single source of truth.

## R2-03 Problem:** `Surface.startForeground` and `satisfyForegroundContract` in `apps/locator/app/

**Problem:** `Surface.startForeground` and `satisfyForegroundContract` in `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` (around line 89) repeat the same guarded `startForeground` call.

**Suggested work:** Extract `tryStartForeground(notification, type): Boolean` and use it in both places.

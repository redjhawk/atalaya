# Follow-ups of #30

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Drop unused `ServiceNotification.actions`, `expandedText` and `Importance.DEFAULT`/`HIGH`

Drop unused `ServiceNotification.actions`, `expandedText` and `Importance.DEFAULT`/`HIGH` in `apps/locator/app/src/main/java/com/jorge/locator/foreground/NotificationSurface.kt` until a spec needs them.

## R1-03 Map `LocationServiceCore.CHANNEL.importance` to the Android constant in `apps/locator/app/

Map `LocationServiceCore.CHANNEL.importance` to the Android constant in `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt:47`, or remove `importance` from `Channel`.

## R1-04 Extract a private `tryStartForeground(notification, type): Boolean` in `apps/locator/app/s

Extract a private `tryStartForeground(notification, type): Boolean` in `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` and use it from `Surface.startForeground` and `satisfyForegroundContract`; merge the identical catch bodies.

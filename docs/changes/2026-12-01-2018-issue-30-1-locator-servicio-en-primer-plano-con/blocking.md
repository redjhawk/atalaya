# Blocking review findings (round 1)

## R1-01 [spec] `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt:78`

FR-FGSERVICE-018 / SCOPE.md (the locator never runs hidden; TC-083: a late dismissal leaves the service stopped). The dismissal arrives through PendingIntent.getService, so Android starts LocationService with ACTION_DISMISSED. When the core is STOPPED (for example in a new process after the permission-missing stop), onDismissed does nothing: it does not call surface.stop(), and onStart returns RESTART (START_STICKY). The service is then left started, with no notification, until Android kills it. The JVM fake only records surface calls, so TC-083 passes even though Android is left with a started service that has no notification. Suggested fix: when state is STOPPED, call stop() (or stopSelf in the adapter) in onDismissed and return DO_NOT_RESTART for that start.

Triage: Confirmed: onDismissed (LocationServiceCore.kt:77-79) does nothing when STOPPED, yet onStart returns RESTART, and the PendingIntent.getService delivery starts LocationService; the adapter never calls stopSelf, so the service stays started without a notification and sticky, against FR-FGSERVICE-018 and SCOPE.md (never runs hidden).


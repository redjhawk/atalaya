# Blocking review findings (round 1)

## R1-01 [spec] `apps/locator/app/src/main/java/com/jorge/locator/kiosk/KioskController.kt:65`

FR-KIOSK-007 / FR-KIOSK-012: «con NORMAL lo quita si está visible» and «Al pasar a NORMAL, el kiosko desaparece». The controller only calls surface.hide() when surface.isInFront, and AndroidKioskSurface.isInFront is ClockLockActivity.inFront, which is false whenever the activity is paused or stopped: behind an incoming call or an alarm screen (FR-KIOSK-027), after Home, or with the screen off/behind the Android lock screen (FR-KIOSK-028). If the state goes NORMAL in that moment (UNLOCK, end of slot, RELOAD), the activity is never finished and the kiosk comes back when the call/alarm ends or after unlocking the screen, although the state is NORMAL. Fix: when !locked always call surface.hide() (finishIfShown is already a no-op when no kiosk exists), or base the hide check on 'kiosk exists' rather than 'kiosk resumed'. Add a test where the fake surface exists but is not in front and the state becomes NORMAL.

Triage: Confirmed: KioskController.kt:65 hides only when surface.isInFront, which is ClockLockActivity.inFront, cleared in onPause (ClockLockActivity.kt:52). A paused kiosk (call, alarm, screen off) is never finished when the state goes NORMAL, violating FR-KIOSK-007/012. hide() is already a no-op without a kiosk, so calling it whenever !locked fixes it.


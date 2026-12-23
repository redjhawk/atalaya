# Follow-ups of #128

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Rename the local `val zone = zone.zone()` in `apps/locator/app/src/main/java/com/jorge/loc

Rename the local `val zone = zone.zone()` in `apps/locator/app/src/main/java/com/jorge/locator/kiosk/KioskController.kt:57` (e.g. `tz`) to avoid shadowing.

## R1-03 Rename the private field `set` in `apps/locator/app/src/main/java/com/jorge/locator/kiosk/

Rename the private field `set` in `apps/locator/app/src/main/java/com/jorge/locator/kiosk/KioskController.kt:42` to `current` to avoid `this.set` disambiguation.

## R1-04 In `apps/locator/app/src/main/java/com/jorge/locator/kiosk/Schedules.kt:97` and `KioskCont

In `apps/locator/app/src/main/java/com/jorge/locator/kiosk/Schedules.kt:97` and `KioskController.reevaluate`, consider computing the next boundary once instead of twice.

## R1-05 Move `ACTION_KIOSK_CHANGE` to the top of `apps/locator/app/src/main/java/com/jorge/locator

Move `ACTION_KIOSK_CHANGE` to the top of `apps/locator/app/src/main/java/com/jorge/locator/kiosk/AndroidKiosk.kt` or next to `KioskReceiver`.

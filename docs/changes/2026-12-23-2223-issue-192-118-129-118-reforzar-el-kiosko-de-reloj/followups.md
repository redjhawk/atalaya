# Follow-ups of #192

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** top-level factory `kioskController(...)` shares its name with the `kioskControl

**Problem:** top-level factory `kioskController(...)` shares its name with the `kioskController` property in `LocatorApplication`, and its one-line body exceeds 120 characters.

**Suggested work:** rename to `createKioskController` (or give the constructor a default `KioskStateStore`) and wrap the body.

**Where:** `apps/locator/app/src/main/java/com/jorge/locator/kiosk/KioskController.kt:44`.

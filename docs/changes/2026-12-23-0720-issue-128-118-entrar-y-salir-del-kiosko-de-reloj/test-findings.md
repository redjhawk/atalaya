# Blocking review findings about the tests (round 2)

## R2-01 [standards] `apps/locator/app/src/main/java/com/jorge/locator/kiosk/KioskController.kt:12`

The R1-01 fix adds `KioskSurface.exists`, but `FakeKioskSurface` (src/test/.../kiosk/KioskHarness.kt:65) does not override it, so it falls back to the default `isInFront`. No test covers a paused kiosk that must be finished when the state goes NORMAL (factory-testing-rules). Add a fake state 'exists but not in front' and a test for it. Also, the default body `get() = isInFront` is speculative generality that hides this gap; make `exists` abstract so every fake has to set it.

Triage: Verified: KioskController.kt:68 hides on `surface.exists`, but FakeKioskSurface (KioskHarness.kt:67) only has `isInFront` and inherits `exists = isInFront`, so no test can express a paused kiosk that must be finished on NORMAL; the round-1 blocking fix is unproven. Making `exists` abstract (code side) is optional once the fake overrides it.


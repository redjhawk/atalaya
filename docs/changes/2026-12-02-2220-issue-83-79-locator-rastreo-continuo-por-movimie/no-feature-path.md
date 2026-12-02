# No feature path

The change is confined to the locator (`apps/locator/`): continuous tracking, activity recognition and the offline
queue entry of tracking points. The server and its contract do not change, so the verifier, which only reaches the
running server over HTTP, has no surface to drive. The behaviour is covered by the JVM tests of FR-TRACKING-020 and by
the manual checklist of FR-TRACKING-023 in `apps/locator/README.md` (walk on the reference device, phone still on a
table with `dumpsys location`, walk without network, reboot).

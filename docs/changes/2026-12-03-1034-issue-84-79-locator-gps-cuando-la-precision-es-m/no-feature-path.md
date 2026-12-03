# No feature path

The change is confined to the locator (`apps/locator/`): it only changes which accuracy the tracking request uses on
the device. The server and its API are unchanged, so the verifier, which only reaches the running server over HTTP,
has no surface that shows it. The behaviour is covered by the JVM tests of FR-HYBRID-010 (fake location source,
activity recognition and clock) and by the manual checklist in `apps/locator/README.md` (FR-HYBRID-013).

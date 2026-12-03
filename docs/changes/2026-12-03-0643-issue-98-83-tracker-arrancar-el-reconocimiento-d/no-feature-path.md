# No feature path

Issue #98 changes only the locator (`apps/locator/`): the tracker starts activity recognition when the permission is
granted with tracking already running (FR-TRACKING-025, FR-TRACKING-026). The server, its API and the panel do not
change, and the verify stage can only reach the running server over HTTP, so there is no surface it can drive.

The behaviour is covered by the JVM tests of FR-TRACKING-020 item 11 (fake activity recognition, permission state and
clock) and by the manual check on the reference device in `apps/locator/README.md` (FR-TRACKING-027).

# No feature path

Issue #128 changes only the locator (`apps/locator/`): the clock kiosk, the saved lock schedules applied in the
device's local time, and how the locator handles `LOCK`, `UNLOCK` and `RELOAD_LOCK_SCHEDULES`. The server, its API and
the panel do not change (#127 already built them), and the verifier only reaches the running server over HTTP, so there
is no surface it can drive to see this change.

The behaviour is covered by the JVM tests of the acceptance criteria in
`docs/specifications/locator-clock-kiosk/functional.md` (fake clock and time zone, local HTTP/WebSocket server, fake
kiosk surface) and by the manual checklist of FR-KIOSK-030 in `apps/locator/README.md` on the reference device.

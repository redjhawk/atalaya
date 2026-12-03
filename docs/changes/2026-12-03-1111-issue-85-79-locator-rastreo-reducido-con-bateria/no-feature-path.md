# No feature path

Issue #85 changes only the locator (`apps/locator/`): the reduced tracking mode, its battery thresholds, the
15 min moving request and the service notification text. The server, its API and the panel do not change, and the
verifier only reaches the running server over HTTP, so there is no surface it can drive to see this change.

The behaviour is covered by the JVM tests of FR-LOWBATT-020 (fake battery, activity recognition, location source and
clock) and by the manual checklist of FR-LOWBATT-023 in `apps/locator/README.md` (`dumpsys battery set level 10`,
`unplug`, `reset` on the reference device).

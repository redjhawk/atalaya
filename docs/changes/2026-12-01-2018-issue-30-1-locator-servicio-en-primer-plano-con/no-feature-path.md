# No feature path

This change is confined to the locator (`apps/locator/`): a foreground service, its notification, start at device boot,
shell commands on the device and the manifest permissions. The verify stage only reaches the running server over HTTP,
which this change does not touch, so there is no surface it can drive. The behaviour is covered by the JVM tests
(including the manifest permission check, FR-FGSERVICE-009) and by the manual checklist in `apps/locator/README.md`
(FR-FGSERVICE-011).

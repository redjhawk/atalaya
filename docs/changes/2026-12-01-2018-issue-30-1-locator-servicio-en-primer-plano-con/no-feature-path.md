# No feature path

This change is confined to the locator (`apps/locator/`): an always-on foreground service, its notification (idle and
one-shot texts, re-shown on dismissal), start at device boot and after a process kill, shell commands on the device,
the cases without location or notifications permission, and the manifest permissions. The verify stage only reaches the
running server over HTTP, which this change does not touch, so there is no surface it can drive. The behaviour is
covered by the JVM tests (FR-FGSERVICE-009 manifest check and FR-FGSERVICE-020) and by the manual checklist in
`apps/locator/README.md` (FR-FGSERVICE-011).

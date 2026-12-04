# No feature path

The change is confined to the locator (`apps/locator/`): it only changes the priority of the locator's location
requests. The verify stage reaches only the running server over HTTP, and the server and panel do not change, so there
is no surface it can drive. The behaviour is covered by the JVM tests of FR-HIACC-012 and by the manual checklist in
`apps/locator/README.md` (FR-HIACC-015).

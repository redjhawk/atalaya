# No feature path

This change is confined to the locator (`apps/locator/`): how long incoming calls are let through after an outgoing
emergency call. The verify stage only reaches the running server over HTTP, which has no surface for this behaviour.
It is covered by the locator's JVM tests (fake clock, fake emergency-number detector) and by the manual checklist in
`apps/locator/README.md`.

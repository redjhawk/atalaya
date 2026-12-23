# No feature path

This change is confined to the locator (`apps/locator/`): it reads the device's contacts and sends them with the
existing `POST /contacts/{device}/sync` route of the server, which does not change. The verify stage only reaches the
running server over HTTP, so it has no surface to drive this change. Its behaviour is covered by the JVM tests
(fake contacts, replaceable clock, local test server) and by the manual checklist in `apps/locator/README.md`
(FR-LOCCONTACTS-024).

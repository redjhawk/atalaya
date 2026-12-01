# No feature path for #27

The change is confined to the locator (`apps/locator/`): the offline queue, batching, resending and discarding run on
the device. The verify stage only reaches the running server over HTTP, and the server and its batch contract (#13)
do not change, so there is no surface it can drive. The behaviour is covered by the JVM tests against a local test
HTTP server with an injected clock (FR-OFFQUEUE-020) and by the manual checklist in `apps/locator/README.md`.

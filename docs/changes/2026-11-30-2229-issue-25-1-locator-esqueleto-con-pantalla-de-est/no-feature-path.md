# No feature path

This change is confined to the locator (apps/locator/): a status screen on the device and its JVM tests. The verify stage only reaches the running server over HTTP, which this change does not touch, so there is no surface it can drive. The behaviour is covered by the JVM unit tests and by the manual checklist in apps/locator/README.md.

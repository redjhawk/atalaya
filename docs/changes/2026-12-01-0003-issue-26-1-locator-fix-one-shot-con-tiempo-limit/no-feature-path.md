# No feature path

This change is confined to the locator (apps/locator/): the location service that runs a one-shot fix with its 30 s time limit and fallback, the report with battery and network, the cache of the last fix and their JVM tests. It sends nothing to the server, and the verify stage only reaches the running server over HTTP, so there is no surface it can drive. The behaviour is covered by the JVM unit tests and, on the device, by the manual checklist in apps/locator/README.md.

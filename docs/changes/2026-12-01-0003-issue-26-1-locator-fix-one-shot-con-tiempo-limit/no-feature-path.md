# No feature path

This change is confined to the locator (apps/locator/): the one-shot fix with its time limit and fallback, the report with battery and network, the cache of the last fix and their JVM tests. It sends nothing to the server, and the verify stage only reaches the running server over HTTP, so there is no surface it can drive. The behaviour is covered by the JVM unit tests and by apps/locator/README.md.

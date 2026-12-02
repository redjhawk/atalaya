# No feature path

The change is confined to the locator (`apps/locator/`): the offline queue keeps unsent elements for 7 days instead of
24 hours. The verifier only reaches the running server over HTTP and cannot drive the locator, switch off the network
or advance the clock, so it has no surface to show this change. The behaviour is covered by the JVM tests with the
injected clock (FR-OFFQUEUE-020, item 5: 167 h and exactly 168 h are sent, 169 h is discarded) and by the manual
checklist in `apps/locator/README.md`. The issue's journey (request a location in airplane mode, turn it off, the point
reaches the server) needs the device and is checked by hand.

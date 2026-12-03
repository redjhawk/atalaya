# No feature path

Issue #100 changes only the locator (`apps/locator/`): the no-movement timeout, the return to moving on a passive
reading at 50 m or more, and the tracking request built without `waitForAccurateLocation`. The server, its API and the
panel do not change, so the verifier, which only reaches the running server over HTTP, has no surface to drive.

The behaviour is covered by the locator JVM tests of FR-TRACKING-020 items 11 to 14 and by the manual checklist in
`apps/locator/README.md` (FR-TRACKING-023, last item).

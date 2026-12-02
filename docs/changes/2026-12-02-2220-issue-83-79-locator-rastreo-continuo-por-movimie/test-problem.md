# Locked test problem

## `LocationServiceCoreTest` — `TC-064 idle asks no further one-shot and keeps tracking open over ten minutes`

The test asserts `s.source.requests == 1` (testcases.md: "one high-accuracy request in total and no last-known or
network request"). The actual value is `3`, and that comes from the one-shot alone, not from tracking.

`OneShot.locate` (`apps/locator/app/src/main/java/com/jorge/locator/location/OneShot.kt:40-44`, unchanged since #30
and #31) always runs `source.lastKnown()` and `source.network()` in parallel with `source.highAccuracy()`.
`FakeLocationSource.requests` counts all three operations ("Requests of the three operations together"). So one
one-shot always gives `requests == 3`. Before this change the test captured `requestsAtIdle` (also 3) instead of a
literal.

The technical specification says the one-shot does not change (TS-TRACKING-015: "`OneShot` is unchanged"; "`OneShot`
... do not change"), and the tracker never uses the one-shot source (it has its own `TrackingLocation` seam). No
implementation that follows the specification can make `requests == 1`.

Fix: in the test, expect the one-shot's own count (`3`, or capture it at idle as before:
`val requestsAtIdle = s.source.requests` after `s.at(40_000)`), and keep the new assertion
`s.tracking.activeRequests.size == 1`. In testcases.md, TC-064 should read "no further request to the one-shot source
after idle" instead of "no last-known or network request".

## State of the implementation

Everything else is implemented per the technical specification (`Tracker`, `Points.kt`, core wiring, `IDLE_TEXT`,
`OfflineQueue.add(fix)`, `QueueSender.enqueue(fix)`, Android adapters, manifest). With it, the whole locator suite
passes except this case (238 of 239 relevant tests). One unrelated test,
`MutualTlsTest.nothing is sent until enrolment is complete and an address is provisioned`, failed once in the full
run and passes when run alone; it does not touch any file of this change. The README update (TS-TRACKING-020) is
not done yet.

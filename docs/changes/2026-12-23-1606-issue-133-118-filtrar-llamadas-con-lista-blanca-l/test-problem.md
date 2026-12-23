# Locked test contradicts the specification and another locked test

Test: `EmergencyTest` › `TC-022 a failing agenda never stops an emergency call and restricts the others without throwing`
(`apps/locator/app/src/test/java/com/jorge/locator/calls/EmergencyTest.kt:124`).

The test dials `r.out("112")` first and then, at the same clock instant, expects `r.inc("+34600000001")` and
`r.inc(null)` to be `BLOCK`.

But an outgoing emergency call opens the 5-minute return window:

- Technical specification, "The decision", step 2: an outgoing emergency number → `ALLOW` and it calls
  `emergencyCallEnded()`; step 4: `INCOMING` with the window open → `ALLOW`, hidden callers too (FR-CALLSCREEN-011).
- `EmergencyTest` › `TC-018` relies on exactly that: after `r.out("112")`, `r.inc("+34600000002")` and `r.inc(null)` at
  4:59 must be `ALLOW`.

So in TC-022 both incoming calls fall inside the return window and must be `ALLOW` (the agenda is never read for
them); the test expects `BLOCK`. No implementation can satisfy TC-018 and TC-022 together without reading the agenda
for incoming calls inside the window and letting a read failure override the window, which would also have to block a
hidden caller that needs no agenda read: that contradicts FR-CALLSCREEN-011 and the specified order.

Suggested fix: in TC-022, decide the incoming calls before `r.out("112")`, or move the clock past the window
(`r.at(5 * MINUTE + 1 * SECOND)`) before them, e.g.
`listOf(r.inc("+34600000001"), r.inc(null), r.out("112"), r.out("+34600000001"))` with the expected values reordered.

Every other test of the suite passes with the implementation in this branch (484 run, this 1 failed).

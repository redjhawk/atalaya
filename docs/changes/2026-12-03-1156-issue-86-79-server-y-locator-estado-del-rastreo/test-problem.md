# Locked tests that still contradict the no-movement timer (#100)

The implementation (the earlier one, restored unchanged) passes the whole server suite and every locator test except
3. TC-137 now passes. The readings added to `TrackingStatusScenarios.kt` to keep the no-movement timer from firing
do not do it, because of two rules of `docs/specifications/locator-tracking/technical.md`:

- **TS-TRACKING-022**: the count restarts only when a reading is stored **and there was a previous point**
  (`last != null`). The first point of the process does not touch the timer.
- The timer lasts 10 min (`NO_MOVEMENT_MS = 600000`) and fires when due. `at(ms)` runs `advanceTimeBy` and then
  `runCurrent()`, so a timer due exactly at `ms` fires before a reading delivered at that same `ms`.

## 1. TC-273, both cases (`offlineRun()`)

No point is stored before P1: the `STILL` at T0+300000 gets no stop reading, so `last` is `null`. `WALKING` at
T0+900000 arms the timer to T0+1500000. P1 at T0+1100000 is the first point of the process and, under TS-TRACKING-022,
does not re-arm it. The timer fires at T0+1500000 and sends `still` with `since = 1000001500000`. P2 comes at T0+1600000,
too late.

- Actual: `[1, [still(…300000), moving, still(…1500000)], false, 0]` and `[1, 1, 1]`.
- Fix: deliver a point before the resume (for example a stop point P0 at T0+301000, as `backToMovingRun` does), or a
  second point before T0+1500000 (for example P2 at T0+1400000).

## 2. TC-269, `backToMovingRun(passive = false)`

`WALKING` at T0+3600000 arms the timer to T0+4200000. P2 at T0+3900000 (111 m from P0) re-arms it to T0+4500000. P3 is
delivered at T0+4500000, the instant the timer is due: `at(4_500_000)` fires the timer first, so the tracker goes still
with `since = 1000004500000` and P3 then counts as a far reading in still. The `STILL` at T0+5400000 changes nothing.

- Actual (passive = false): `[moving, still(…300000), moving, still(1000004500000)]`; expected `still(1000005400000)`.
- Fix: points less than 10 min apart, for example P2 at T0+3900000, P3 at T0+4400000, P4 at T0+4900000 (each re-arms
  the timer before it is due, and the last re-arm, to T0+5500000, outlasts the `STILL` at T0+5400000).

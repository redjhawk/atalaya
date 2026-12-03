# Locked tests that contradict the specifications

The implementation follows `docs/specifications/tracking-status/technical.md`. The server suite passes completely.
The locator suite passes except for 4 tests, and those 4 are wrong. Three of them ignore the no-movement timer of #100,
and one was never amended for the start sample.

## 1. TC-269 and TC-273 ignore the no-movement timer (#100)

`TS-TRACKING-011` and `TS-TRACKING-021` (`docs/specifications/locator-tracking/technical.md`) say that `resume()`
re-arms the no-movement timer. With recognition on, 10 min in moving without a point at 50 m or more makes the tracker
go still again, as if it had received `STILL`. `TS-TRKSTATUS-011` says this stop also sets `stillSince` and produces a
`still` sample. TC-268 checks exactly that rule, and it passes.

- **TC-269** (`TrackingStatusChangeTest.kt:81`, `backToMovingRun(passive = false)`): `WALKING` arrives at T0+3600000 and
  no reading follows. The timer fires at T0+4200000 and sends `still` with `since = 1000004200000`. The `STILL` at
  T0+5400000 changes nothing, because the tracker is already still. The test expects
  `stillSince(1_000_005_400_000L)`.
  - Actual: `[MOV, still(…300000), MOV, still(1000004200000)]`.
- **TC-273**, both cases (`TrackingStatusQueueTest.kt:25` and `:39`, `offlineRun()`): `WALKING` arrives at T0+900000
  and no reading follows. The timer fires at T0+1500000 and adds a third state sample, `still` with
  `since = 1000001500000`. The tests expect exactly two samples after the start one (`still`, `moving`), and the 503
  case expects `[1, 1]`.
  - Actual: `[still(…300000), MOV, still(…1500000)]` and `[1, 1, 1]`.

Possible fixes, either one:

- the runs feed far readings after the resume, or turn recognition off where the timer is not under test;
- or the runs end before the timer fires (TC-269: `STILL` before T0+4200000; TC-273: end the run, or move `WALKING`,
  so that no 10 min pass without a point);
- or the expectations include the timer's `still` sample.

## 2. TC-137 was not amended for the start sample

`MovingTest.kt:142`, "TC-137 an unconfirmed point is retried with the same client id". The test queues one `503` and
then starts the service with `BOOT`. Under `TS-TRKSTATUS-014`, a boot start now sends a start sample at once. That
request takes the `503`, so the request that carries P0 gets `200` on its first send and is never retried. The
assertion `withP0.size >= 2` fails: the actual outcome is `[false, 1, 0]`.

The technical specification ("Notes for the tests stage") asks to amend the counting of existing cases that the start
sample affects. This case also needs its `503` moved after the start sample has been confirmed. For example:
`d.start(BOOT); d.at(30_000); d.responses.answer(status(503)); d.at(60_000); d.active(P0)…`.

# Technical specification: locator hybrid accuracy

> Retired by issue #112: see `../locator-high-accuracy/technical.md`. Kept for history.

Functional specification: `functional.md` (this folder). Origin: issue #84 (parent #79). Use cases:
`docs/use-cases/locator-hybrid-accuracy/` (UC-HYBRID-001 to UC-HYBRID-004). Test cases:
`docs/changes/2026-12-03-1034-issue-84-79-locator-gps-cuando-la-precision-es-m/testcases.md` (TC-188 – TC-212).
Builds on `../locator-tracking/technical.md` (#83, #100) and amends TS-TRACKING-004, TS-TRACKING-016 and
TS-TRACKING-025 there (see "Amended technical requirements").

Issue #85 (`../locator-low-battery/technical.md`) amends TS-HYBRID-002: the accuracy rule runs only in normal
tracking, never in reduced tracking (TS-LOWBATT-009). That closes manual follow-up 3 below.

## Prerequisites

None missing. #83 (`Tracker`, `TrackingLocation`, `AndroidTrackingLocation`) and #100 (no-movement timer,
`toFusedRequest()`) are merged on `main` (PR #97 and PR #101).

No new dependency. `PRIORITY_HIGH_ACCURACY` is in `play-services-location` 21.3.0; `LocationManager.GPS_PROVIDER` and
`LocationRequest.QUALITY_HIGH_ACCURACY` are platform API 31. No new permission: `ACCESS_FINE_LOCATION`, which both
need, is already declared.

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (`tracking`) | `RequestKind` gains `HIGH` and `GPS`. `Tracker` tracks the accuracy of the moving request (balanced / high) and a count of good readings in a row; it switches the moving request on moving-request readings only. |
| Locator Android adapters (`service`) | `AndroidTrackingLocation` maps `HIGH` to the fused client with `PRIORITY_HIGH_ACCURACY` and `GPS` to `LocationManager.GPS_PROVIDER`. `toFusedRequest()` takes the priority from the kind. |
| Locator foreground core, queue, persistence | Not affected: the core already owns the tracker; points are ordinary fixes; accuracy state is in memory. No migration. |
| Locator UI and notification | Not affected: no new screen; the notification keeps «Rastreo activo» in both accuracies (FR-HYBRID-007 flows). |
| Locator manifest | Not affected: `ACCESS_FINE_LOCATION` is already declared; the manifest checker's list stays at ten. |
| Locator network | Not affected: the batch contract of #13 is unchanged. |
| Server, panel, agent | Not affected: the issue is the locator part of #79; points are normal fixes and the panel draws them as before. |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`. |
| Reduced mode (battery) | Not affected: it does not exist yet (functional Exclusiones); nothing reads the battery. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-HYBRID-001 | FR-HYBRID-001 | `Tracker` holds `high: Boolean` (false) and `goodInRow: Int` (0). `openMoving()` always opens the balanced moving request (`kind` = `BALANCED` / `NETWORK`) and sets `high = false`, `goodInRow = 0`. It runs at `start()` and in `resume()`, so every start (boot, restart, new process) and every return to `MOVING` begins balanced. |
| TS-HYBRID-002 | FR-HYBRID-002, FR-HYBRID-008 | In `MOVING` with `high == false`, a valid (`isValidPoint()`) reading of the current moving request with `acc > BAD_ACC_M = 100.0` calls `goHigh()`: close `active`, open `ActiveRequest(highKind, MOVING_INTERVAL_MS, MIN_DISTANCE_M)` with the same moving-reading callback, `high = true`, `goodInRow = 0`. `highKind` = `HIGH` when `playServices`, else `GPS`. `acc == 100.0` or less changes nothing. |
| TS-HYBRID-003 | FR-HYBRID-003 | In `MOVING` with `high == true`, each valid reading of the current moving request updates the count: `acc <= GOOD_ACC_M = 50.0` → `goodInRow++`; otherwise `goodInRow = 0`. When `goodInRow == GOOD_IN_ROW = 3`, `goBalanced()`: close `active`, `openMoving()`. Readings while balanced never touch the count. |
| TS-HYBRID-004 | FR-HYBRID-004, FR-TRACKING-027 | The high request has the moving request's `intervalMs` (`MOVING_INTERVAL_MS`, 120 000) and `minDistanceM` (50.0). `toFusedRequest()` maps `HIGH` to `Priority.PRIORITY_HIGH_ACCURACY` and `BALANCED` to `Priority.PRIORITY_BALANCED_POWER_ACCURACY`, both with `setWaitForAccurateLocation(false)`. The platform `GPS` request uses `LocationManager.GPS_PROVIDER` with `QUALITY_HIGH_ACCURACY`, same interval and minimum distance. |
| TS-HYBRID-005 | FR-HYBRID-005 | The moving-reading handler first applies the existing store rule (`onFarReading`: valid, 50 m from `last`, re-arm of the no-movement timer) and only then the accuracy rule, so the reading that triggers the switch is stored and sent like any other. The accuracy rule does not depend on whether the reading was stored (a valid reading under 50 m from `last` still counts). |
| TS-HYBRID-006 | FR-HYBRID-006, FR-HYBRID-008 | `startStopping()` (on `STILL` or the no-movement timer) closes `active` whatever its kind and opens the stop request with the base `kind` (`BALANCED` / `NETWORK`), never `highKind`; it sets `high = false`, `goodInRow = 0`. `onStopReading` and the stop timeout are unchanged, so after the stop point no active request stays open. `stop()` also resets `high` and `goodInRow`. |
| TS-HYBRID-007 | FR-HYBRID-007 | Every switch closes the previous `active` before assigning the new one; there is a single `active` field, so at most one active tracking request is open. The subscription check (`current() === sub`) ignores any reading of the closed request delivered after the switch. |
| TS-HYBRID-008 | FR-HYBRID-002, FR-HYBRID-003, Exclusiones | Passive readings and stop readings never run the accuracy rule: the passive listener keeps `onFarReading`; only the moving request (balanced or high) uses the new `onMovingReading`. Invalid readings (`isValidPoint()` false) neither raise, count nor reset. |
| TS-HYBRID-009 | FR-HYBRID-009, FR-TRACKING-018 | Nothing is logged on a switch: the tracking classes and adapters keep logging nothing (TS-TRACKING-016). FR-HYBRID-009 allows a log of the new accuracy and `acc`, but none is needed and none is added. |
| TS-HYBRID-010 | FR-HYBRID-010, FR-HYBRID-011 | JVM tests through `TrackingHarness` with `FakeTrackingLocation`, `FakeActivityRecognition` and virtual time; readings on the fake `Pk` grid. No `android.*` in `Tracker`, `TrackingLocation` or `RequestKind` signatures (TS-TRACKING-019). |
| TS-HYBRID-011 | FR-HYBRID-012, FR-HYBRID-013 | `apps/locator/README.md`: the "Continuous tracking" section describes hybrid accuracy and drops "never asks for high accuracy … never switches GPS on"; the manual checklist adds the steps of TC-211 and TC-212. |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `tracking/TrackingLocation.kt`

```kotlin
/** BALANCED and HIGH go to the fused client (Google Play services); NETWORK and GPS to the platform provider. */
enum class RequestKind { BALANCED, NETWORK, HIGH, GPS }
```

`ActiveRequest`, `Subscription` and `TrackingLocation` do not change.

### `tracking/Tracker.kt`

New state: `high: Boolean = false`, `goodInRow: Int = 0`; `highKind = if (playServices) HIGH else GPS`. New
constants in the companion: `BAD_ACC_M = 100.0`, `GOOD_ACC_M = 50.0`, `GOOD_IN_ROW = 3`.

| Event | State | Effect |
| --- | --- | --- |
| `start()`, `resume()` | — | `openMoving()` opens the balanced moving request; `high = false`, `goodInRow = 0`. Rest unchanged. |
| moving reading (current `active`, balanced or high) | `MOVING` | `onFarReading(reading)` as today; then, if `state == MOVING` and the reading is valid, the accuracy rule (TS-HYBRID-002, -003). |
| moving reading | other | ignored (as today: the subscription is no longer current). |
| passive reading | any | `onFarReading` as today; no accuracy rule. |
| `STILL` or no-movement timer | `MOVING` | `startStopping()` as today with the base `kind`; plus `high = false`, `goodInRow = 0`. |
| `stop()` | any | as today; plus `high = false`, `goodInRow = 0`. |

Sketch:

```kotlin
private fun openMoving() = openMovingRequest(kind).also { high = false; goodInRow = 0 }

private fun openMovingRequest(k: RequestKind) {
    val request = ActiveRequest(k, MOVING_INTERVAL_MS, MIN_DISTANCE_M)
    active = subscribe({ location.request(request, it) }, { active }, ::onMovingReading)
}

private fun onMovingReading(reading: Reading) {
    onFarReading(reading)
    if (state != State.MOVING || !reading.isValidPoint()) return
    if (!high) {
        if (reading.acc > BAD_ACC_M) { active?.close(); openMovingRequest(highKind); high = true; goodInRow = 0 }
    } else {
        goodInRow = if (reading.acc <= GOOD_ACC_M) goodInRow + 1 else 0
        if (goodInRow >= GOOD_IN_ROW) { active?.close(); openMoving() }
    }
}
```

The switch does not touch the no-movement timer: only stored points re-arm it (TS-TRACKING-022). The doc comment of
`Tracker` names hybrid accuracy.

### `service/AndroidTrackingLocation.kt`

- `request()`: `kind in {BALANCED, HIGH} && playServices` → fused client with `request.toFusedRequest()`. Otherwise
  the platform request: provider `GPS_PROVIDER` and quality `QUALITY_HIGH_ACCURACY` when `kind` is `GPS` or `HIGH`
  (the tracker never builds `HIGH` without Play services), else `NETWORK_PROVIDER` and
  `QUALITY_BALANCED_POWER_ACCURACY` as today. Same interval and minimum distance.
- `toFusedRequest()`: priority `PRIORITY_HIGH_ACCURACY` for `HIGH`, `PRIORITY_BALANCED_POWER_ACCURACY` otherwise; the
  rest unchanged (`setMinUpdateDistanceMeters`, `setWaitForAccurateLocation(false)`). The doc comment drops
  "balanced".
- Without a GPS provider on the device, `requestLocationUpdates` throws `IllegalArgumentException`; the existing
  `guarded` returns a no-op subscription. Tracking then stays in high with no readings until still or the next
  `resume()` (same as TC-203: high gives no readings).

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Moving-request reading with `acc` > 100 m while balanced | Stored per FR-TRACKING-005; moving request replaced by the high one. |
| Reading with `acc` in (50, 100] | No switch; while high, resets the good count. |
| Invalid reading (bad provider, coordinates, `acc` < 0 or missing) | Not stored; no switch; count untouched. |
| Passive or stop-point reading with any `acc` | Stored or not as today; never switches. |
| High request gives no readings (no sky view) | Stays high while moving; the no-movement timer (with recognition) or `STILL` ends it. |
| GPS provider missing or location permission revoked | `guarded` no-op subscription; nothing delivered. |

## Persistence

Not affected. `high` and `goodInRow` are in memory; a process restart starts balanced (TC-188). No migration, no data
at risk.

## Concurrency

Unchanged model: readings, activities and timers run on the core scope's single thread (main on the device), so the
switch inside `onMovingReading` cannot interleave with `startStopping()` or a timer. `onFarReading` runs first and
cannot leave `MOVING` (it only re-arms the timer), so the `state == MOVING` check after it is a guard, not a race.

## Compatibility

- minSdk 31: `GPS_PROVIDER`, `LocationRequest.Builder` and `QUALITY_HIGH_ACCURACY` exist on API 31.
- Existing installs pick up hybrid accuracy at the next service start; nothing is stored.
- Battery: GPS is on only while moving after a bad reading and until 3 good readings or still. Threshold tuning after
  the consumption measurement (#89) is out of scope; the constants are in one place (`Tracker` companion).
- `dumpsys location` shows a `PRIORITY_HIGH_ACCURACY` fused request (or a `gps` request without Play services) while
  high; the TC-186 checklist step (device still: no `gps` or high-accuracy request) still holds.

## Amended technical requirements (`../locator-tracking/technical.md`)

- **TS-TRACKING-004**: `RequestKind` now has `HIGH` and `GPS`; tracking opens them only per TS-HYBRID-002. The moving
  request opened at `start()` and `resume()` is still `BALANCED` / `NETWORK`.
- **TS-TRACKING-016**: unchanged; TS-HYBRID-009 confirms no log is added.
- **TS-TRACKING-025**: `toFusedRequest()` takes the priority from the kind (`HIGH` → `PRIORITY_HIGH_ACCURACY`); every
  `BALANCED` request (moving and stop) keeps `PRIORITY_BALANCED_POWER_ACCURACY`; all keep
  `setWaitForAccurateLocation(false)`.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingLocation.kt` | `RequestKind` gains `HIGH`, `GPS`; doc comment. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | `high`, `goodInRow`, `highKind`, constants, `onMovingReading`, `openMovingRequest`; resets in `openMoving()`, `startStopping()`, `stop()`; doc comment. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidTrackingLocation.kt` | `HIGH` → fused high accuracy; `GPS` → `GPS_PROVIDER`; `toFusedRequest()` priority by kind. |
| `apps/locator/README.md` | Hybrid accuracy in "Continuous tracking"; checklist steps TC-211, TC-212. |
| `docs/specifications/locator-tracking/technical.md` | Header note pointing to this file for the amended TS-TRACKING-004 and -025 (done by this stage). |

`LocationServiceCore`, `LocationService`, `PlayServicesActivityRecognition`, the queue, the manifest and the Gradle
files do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, virtual time, `TemporaryFolder`,
`MockWebServer`, through `TrackingHarness` unless said otherwise.

| File | Test cases | Level |
| --- | --- | --- |
| `tracking/HybridRaiseTest.kt` (new) | TC-188 – TC-191 | integration (JVM) |
| `tracking/HybridLowerTest.kt` (new) | TC-192 – TC-195 | same |
| `tracking/HybridStillTest.kt` (new) | TC-196 – TC-200 | same |
| `tracking/HybridEdgesTest.kt` (new) | TC-201 – TC-204 | same; TC-202 with `playServices = false` and recognition unavailable |
| `service/FusedRequestMappingTest.kt` | TC-205 (added); TC-184 stays | unit (JVM): `toFusedRequest()` with the real Play services classes |
| `tracking/LogPrivacyTest.kt` | TC-206 (added); TC-158 stays | same; `System.out`/`System.err` captured as in TC-158 |
| `tracking/TrackingHarness.kt` | — | helpers: `L0`… grid for TC-206 may live in the test; an `acc` parameter on `active(p, readAt, prov, acc)` and `passive(...)` (default 25.0); `isHigh(kind = HIGH)` = `kind` and `intervalMs <= 300_000` and `minDistanceM == 50.0` |
| `Fakes.kt` | — | `FakeTrackingLocation` may record an ordered open/close event list, so TC-204 checks "never two open" and "high only after a bad moving reading while moving" over the whole run; manual-case note for TC-207 – TC-212 |
| `apps/locator/README.md` | TC-209, TC-210 | review |
| — | TC-208 | review of the test sources |
| — | TC-207 | the Gradle build command |
| — | TC-211, TC-212 | manual device checklist |

Notes:

- TC-189 – TC-195: a reading at `Pk` with `acc` a is `d.active(d.reading(Pk).copy(acc = a))` or the harness `acc`
  parameter. All `Pk` are about 55.6 m apart, so every valid reading is stored.
- TC-197: the no-movement timer is re-armed by the stored `P1` at T0+120000, so it fires at T0+720000 (open at
  T0+719999). Going high does not re-arm it.
- TC-198: the stop timeout closes the stop request at T0+210000.
- TC-202: `playServices = false` → moving kind `NETWORK`, high kind `GPS`; `P1`–`P3` use `prov` "gps", which is
  valid.
- TC-204: either a per-step `activeRequests.size <= 1` assertion in each listed run or the optional fake event list.
- TC-205: `ActiveRequest(HIGH, 120_000, 50.0).toFusedRequest()` → `priority` 100, `intervalMillis` 120000,
  `minUpdateDistanceMeters` 50.0, `isWaitForAccurateLocation` false; `ActiveRequest(BALANCED, 120_000, 50.0)` → 102,
  false. Relies on `unitTests.isReturnDefaultValues = true` (already set).
- Existing tests: every #83/#100 reading uses `acc` 25 (`TrackingHarness.reading`), so none goes high; assertions that
  every recorded kind is `BALANCED` (TC-126, TC-143, TC-185) stay valid without change.

## Refactoring

None beyond the feature: `openMoving()` splits into `openMoving()` (balanced, resets the count) and
`openMovingRequest(kind)`; the moving request gets its own callback `onMovingReading` that delegates to
`onFarReading`. Risk low: the #83/#100 tests cover the unchanged path.

## Manual follow-ups

1. Run TC-211 and TC-212 on the reference device before deployment (`no-feature-path.md`: the verify stage has no
   surface for it).
2. Tune the thresholds after the battery measurement (#89): out of scope for this change.
3. When the reduced mode (low battery) is specified, it must keep the tracker out of high accuracy (issue rule 3);
   this change adds no hook for it.

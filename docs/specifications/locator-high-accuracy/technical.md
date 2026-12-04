# Technical specification: locator high accuracy in motion

Functional specification: `functional.md` (this folder). Origin: issue #112 (follows #79, #89). Use cases:
`docs/use-cases/locator-high-accuracy/` (UC-HIACC-001 to UC-HIACC-004). Test cases:
`docs/changes/2026-12-04-2144-issue-112-locator-alta-precision-gps-wi-fi-siempre/testcases.md` (TC-001 – TC-024).
Replaces `../locator-hybrid-accuracy/technical.md` (TS-HYBRID-001 – TS-HYBRID-011 are retired) and amends
TS-TRACKING-004, TS-TRACKING-007 and TS-TRACKING-025 in `../locator-tracking/technical.md`, and TS-LOWBATT-009 /
the stop-point part of `../locator-low-battery/technical.md`.

## Prerequisites

None missing. #83, #100 (tracker), #84 (hybrid accuracy) and #85 (reduced mode) are merged on `main`. No new
dependency, no new permission (`ACCESS_FINE_LOCATION` already declared; `PRIORITY_HIGH_ACCURACY` is already used by
the hybrid code).

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (`tracking`) | `Tracker` drops the accuracy rule (`high`, `goodInRow`, `BAD_ACC_M`, `GOOD_ACC_M`, `GOOD_IN_ROW`, `onMovingReading` switch). Normal tracking with Play services opens `HIGH` for the moving request and the stop-point request; reduced tracking and no-Play-services keep `BALANCED` / `NETWORK`. `RequestKind.GPS` is removed. |
| Locator Android adapters (`service`) | `AndroidTrackingLocation`: `HIGH` → fused client (already); the platform branch always uses `NETWORK_PROVIDER` with balanced quality (no `GPS_PROVIDER`). `toFusedRequest()` unchanged. |
| Foreground core, queue, persistence, UI, manifest, network | Not affected: points are ordinary fixes; no state is stored. No migration. |
| Server, panel, agent | Not affected (issue out of scope). |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-HIACC-001 | FR-HIACC-001, FR-HIACC-002 | `openMoving()` in normal tracking opens `ActiveRequest(moveKind, MOVING_INTERVAL_MS, MIN_DISTANCE_M)` with `moveKind = if (playServices) HIGH else NETWORK`. `MOVING_INTERVAL_MS` (120 000, at most 5 min) and `MIN_DISTANCE_M` (50.0) do not change. `toFusedRequest()` keeps `HIGH` → `PRIORITY_HIGH_ACCURACY` (100) and `setWaitForAccurateLocation(false)`; `BALANCED` → 102. `openMoving()` runs at `start()`, `resume()` and when `setReduced(false)` happens while moving, so every entry to `MOVING` is high. |
| TS-HIACC-002 | FR-HIACC-003, FR-HIACC-004 | The moving request's callback is `onFarReading` directly (as the passive one): store rule of FR-TRACKING-005/012, no read of `acc` for any decision. `onMovingReading`, `high`, `goodInRow` and the three accuracy constants are deleted. |
| TS-HIACC-003 | FR-HIACC-005, FR-HIACC-006, FR-HIACC-008 | `startStopping()` closes `active` and opens the stop request `ActiveRequest(stopKind, STOP_INTERVAL_MS, 0.0)`, `waitForAccurate` false, with `stopKind = if (reduced) kind else moveKind`, `kind` = `BALANCED` / `NETWORK` as today. `onStopReading`, `settle()` and the 30 s `STOP_TIMEOUT_MS` (virtual clock) are unchanged, so after the reading or the timeout `active == null`. |
| TS-HIACC-004 | FR-HIACC-007 | Single `active` field; every transition closes the previous `active` before assigning the new one (as now). A stop reading or `onActivity` leaving `STOPPING` closes the stop request first (existing `active?.close()` before `resume()`); the `current() === sub` check drops late readings of closed requests. |
| TS-HIACC-005 | FR-HIACC-008 | `setReduced(on)` while `MOVING`: close `active`, `openMoving()` (reduced → balanced 15 min; normal → HIGH), re-arm the no-movement timer, as today. While `STOPPING` and `on == true`: `settle()` (closes the HIGH stop request, no point, `STILL`, no active request). While `STOPPING` and `on == false`, or `STILL`: only the flag changes; a running stop request is not reopened. |
| TS-HIACC-006 | FR-HIACC-009 | Without Play services `moveKind = stopKind = NETWORK`; the adapter requests `NETWORK_PROVIDER` only. `RequestKind` becomes `{ BALANCED, NETWORK, HIGH }`; `HIGH_KINDS` and `GPS_PROVIDER` / `QUALITY_HIGH_ACCURACY` are removed from `AndroidTrackingLocation`. |
| TS-HIACC-007 | FR-HIACC-010 | Follows from TS-HIACC-001/003/005: a `HIGH` request exists only in normal tracking with Play services, in `MOVING` or `STOPPING`; `STILL` has none. The one-shot (`location/`) is untouched. |
| TS-HIACC-008 | FR-HIACC-011 | No log is added; tracking classes and adapters log nothing (TS-TRACKING-016). |
| TS-HIACC-009 | FR-HIACC-012, FR-HIACC-013 | JVM tests through `TrackingHarness` with `FakeTrackingLocation`, `FakeActivityRecognition`, fake battery and virtual time; fictitious coordinates (the `Pk` grid). No `android.*` in `Tracker`, `TrackingLocation`, `RequestKind`. |
| TS-HIACC-010 | FR-HIACC-014, FR-HIACC-015 | `apps/locator/README.md`: "Continuous tracking" describes high accuracy in motion and the HIGH stop point and drops the hybrid text; the manual checklist replaces the FR-HYBRID-013 items with the three of FR-HIACC-015 and rewords the `gps` line. |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `tracking/Tracker.kt`

```kotlin
private val kind = if (playServices) RequestKind.BALANCED else RequestKind.NETWORK
private val moveKind = if (playServices) RequestKind.HIGH else RequestKind.NETWORK

private fun openMoving() {
    val request = if (reduced) ActiveRequest(kind, REDUCED_INTERVAL_MS, MIN_DISTANCE_M, REDUCED_INTERVAL_MS)
    else ActiveRequest(moveKind, MOVING_INTERVAL_MS, MIN_DISTANCE_M)
    active = subscribe({ location.request(request, it) }, { active }, ::onFarReading)
}

private fun startStopping() {   // request kind only differs
    val request = ActiveRequest(if (reduced) kind else moveKind, STOP_INTERVAL_MS, 0.0)
    ...
}

fun setReduced(on: Boolean) {
    if (on == reduced) return
    reduced = on
    when (state) {
        State.MOVING -> { active?.close(); openMoving(); armNoMovement() }
        State.STOPPING -> if (on) settle()
        else -> Unit
    }
}
```

Remove `highKind`, `high`, `goodInRow`, `openMovingRequest`, `onMovingReading`, `BAD_ACC_M`, `GOOD_ACC_M`,
`GOOD_IN_ROW` and the resets in `stop()` / `startStopping()`. Update the class doc comment: high accuracy in motion and
for the stop point in normal tracking, no accuracy rule, reduced tracking never high.

### `tracking/TrackingLocation.kt`

`enum class RequestKind { BALANCED, NETWORK, HIGH }`; doc: BALANCED and HIGH go to the fused client, NETWORK to the
platform provider.

### `service/AndroidTrackingLocation.kt`

`FUSED_KINDS` stays `{BALANCED, HIGH}`. The `else` branch always uses `QUALITY_BALANCED_POWER_ACCURACY` and
`NETWORK_PROVIDER`. Delete `HIGH_KINDS`. Update the class doc comment ("balanced and high from the fused client;
network and passive from `LocationManager`").

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Moving reading with any `acc` (8, 150, 12, 0, 101) | Stored by the existing rule; request untouched. |
| Invalid reading (bad provider, coordinates, `acc` < 0 or missing) | Not stored (FR-TRACKING-005); request untouched. |
| Stop point with `acc` 150 | Stored (FR-HIACC-005). |
| No reading in 30 s of stop request | No point; request closed; `STILL`. |
| Battery drop while the HIGH stop request is open | `settle()`: request closed, no point, no request active (TC-015). |
| Fused HIGH gives no readings (no sky view) | Stays open while moving; `STILL` or the no-movement timer ends it. |
| Location permission revoked / refused | `guarded` returns a no-op subscription, as now. |

## Persistence, concurrency, compatibility

- Persistence: not affected; nothing stored about accuracy. No migration, no data at risk.
- Concurrency: unchanged; all callbacks and timers run on the core scope's single thread, so `setReduced`, activity
  and timers cannot interleave.
- Compatibility: minSdk 31; no API beyond what the fused client already offers. Existing installs pick up the change
  at the next service start. Battery: GPS may be on for as long as the device is moving plus up to 30 s per stop;
  #89 measured 9 mAh in 22.5 h with 8 min of GPS, and the manual check (TC-023) confirms the new cost.

## Amended technical requirements

- **TS-TRACKING-004 / TS-TRACKING-025** (`../locator-tracking/technical.md`): in normal tracking with Play services
  the moving request is `HIGH` (`PRIORITY_HIGH_ACCURACY`); `BALANCED` remains for the reduced request and the reduced
  stop point.
- **TS-TRACKING-007**: the stop-point request is `HIGH` in normal tracking with Play services, `BALANCED` / `NETWORK`
  otherwise.
- **TS-LOWBATT** (stop-point and `setReduced`): `setReduced(true)` while `STOPPING` now settles; the reduced stop
  point is `BALANCED` (unchanged).
- `../locator-hybrid-accuracy/technical.md`: retired by this change.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | As above. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingLocation.kt` | Remove `GPS`; doc comment. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidTrackingLocation.kt` | Network-only platform branch; doc comment. |
| `apps/locator/README.md` | FR-HIACC-014, FR-HIACC-015. |
| `docs/specifications/locator-hybrid-accuracy/technical.md` | Header note: retired by `locator-high-accuracy` (done by this stage's follow-up note below). |

Not changed: `LocationServiceCore`, `LocationService`, the queue, the manifest, Gradle files, `location/` (one-shot).

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, virtual time, through
`TrackingHarness`.

| File | Test cases | Level |
| --- | --- | --- |
| `tracking/HighMovingTest.kt` (new) | TC-001 – TC-005, TC-006, TC-007 | integration (JVM) |
| `tracking/HighStopTest.kt` (new) | TC-008 – TC-012 | same; TC-010 with the fake clock at 29 s / 30 s |
| `tracking/HighReducedTest.kt` (new) | TC-005 (battery recovery), TC-013 – TC-015 | same, with the fake battery |
| `tracking/HighNoPlayServicesTest.kt` (new) | TC-016, TC-017 | same, `playServices = false` |
| `tracking/HighDayTest.kt` (new) | TC-012 (all transitions), TC-019 | same; peak active-request count and priority per request |
| `service/FusedRequestMappingTest.kt` | TC-018 (added) | unit (JVM) |
| `tracking/LogPrivacyTest.kt` | TC-020 (added) | same; stdout/stderr captured |
| `tracking/HybridRaiseTest.kt`, `HybridLowerTest.kt`, `HybridStillTest.kt`, `HybridEdgesTest.kt` | TC-024 | deleted (list in `delete.txt`) |
| `tracking/TrackingHarness.kt`, `Fakes.kt` | — | helpers: `isHigh` = `kind == HIGH` and `intervalMs <= 300_000` and `minDistanceM == 50.0`; the fake records every request's priority/kind and the peak open count |
| Existing tracking / low-battery tests | TC-024 | update expectations from `BALANCED` to `HIGH` in normal tracking (moving and stop point) |
| `apps/locator/README.md` | TC-022, TC-023 | review; device checks manual |
| test sources | TC-021 | review of coordinates |

Note: test files are the locked `*_test`/`.test.` patterns only if they match the regex; Kotlin `*Test.kt` files do not
match it, so the tests stage owns them by review and by the Gradle run. The code stages may edit only `src/**` and
`tests/**` per the run context, while the locator paths are under `apps/locator/`: see manual follow-up 1.

## Refactoring

Removal of the hybrid code (`high`, `goodInRow`, `onMovingReading`, `GPS`) is the point of the issue. `openMoving()`
collapses to one request builder. Risk low: the #83/#100/#85 tests cover the unchanged paths; the ones asserting
`BALANCED` in normal tracking change to `HIGH`.

## Manual follow-ups

1. The run context lists `src/** tests/**` as editable paths, which do not exist in this monorepo's locator
   (`apps/locator/app/src/**`). If the code stages cannot edit `apps/locator/**`, the owner widens the editable paths.
2. Owner, on the reference device: TC-023 (`dumpsys location` while moving and after the stop point; a day with
   `dumpsys batterystats` as in #89; review of the panel day trace).
3. `delete.txt` lists the four retired hybrid tests.

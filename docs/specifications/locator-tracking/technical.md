# Technical specification: locator continuous tracking

Functional specification: `functional.md` (this folder). Origin: issue #83 (parent #79). Use cases:
`docs/use-cases/locator-tracking/` (UC-TRACKING-001 to UC-TRACKING-008). Test cases:
`docs/changes/2026-12-02-2220-issue-83-79-locator-rastreo-continuo-por-movimie/testcases.md` (TC-126 – TC-173, and the
#30 cases it redefines). Decisions: ADR 0005 (always on, never hidden), ADR 0006 (tracking has no switch). Amends
TS-FGSERVICE-003, TS-FGSERVICE-014 and TS-FGSERVICE-015 of `../locator-foreground-service/technical.md` and
TS-OFFQUEUE-004 of `../locator-offline-queue/technical.md`.

Issue #100 (part of #83) adds going still by no-movement timeout, resuming moving on a far passive reading and the
fused request without `waitForAccurateLocation`: TS-TRACKING-021 to TS-TRACKING-027, and changes to TS-TRACKING-003,
-008, -009, -011, -012 and -020. Use case UC-TRACKING-008. Test cases:
`docs/changes/2026-12-03-0613-issue-100-83-locator-el-rastreo-no-se-detiene-si/testcases.md` (TC-174 – TC-187 and the
#83 cases it redefines).

Issue #98 (part of #83) amends TS-TRACKING-001, TS-TRACKING-003 and TS-TRACKING-008 and adds TS-TRACKING-028 to
TS-TRACKING-032 (section "Late grant of activity recognition (#98)"). Its use case is UC-TRACKING-009; its test cases
are `docs/changes/2026-12-03-0643-issue-98-83-tracker-arrancar-el-reconocimiento-d/testcases.md` (TC-188 – TC-197).

Issue #86 gives `Tracker` a clock, `stillSince` and an `onStillChange` callback, and the core produces a sample on each
tracking state change: `../tracking-status/technical.md` (TS-TRKSTATUS-010 – -017).

Issue #84 (hybrid accuracy, `../locator-hybrid-accuracy/technical.md`) amends TS-TRACKING-004 (`RequestKind` gains
`HIGH` and `GPS`, opened only by TS-HYBRID-002) and TS-TRACKING-025 (`toFusedRequest()` maps `HIGH` to
`PRIORITY_HIGH_ACCURACY`; `BALANCED` stays balanced power). Where the rows below say tracking cannot ask for high
accuracy, the hybrid accuracy specification prevails.

Issue #85 (reduced tracking on low battery, `../locator-low-battery/technical.md`) amends TS-TRACKING-018 (the idle
text is «Rastreo reducido: batería baja» in reduced tracking), TS-TRACKING-022 (in reduced tracking the first stored
point also re-arms the no-movement count, which lasts 30 min) and TS-TRACKING-025 (`toFusedRequest()` applies
`ActiveRequest.minIntervalMs` when set).

## Prerequisites

None missing. #82 (the agent grants `ACTIVITY_RECOGNITION`) is merged on `main` (PR #90). #30 (`LocationServiceCore`),
#27 (offline queue) and #31 (command fix) are on `main`. #100 builds on the `Tracker` of #83, which is on `main`.
#98 depends on nothing else and builds on the same `Tracker`; no new dependency.

No new dependency. `play-services-location` 21.3.0 is already an `implementation` dependency and contains both the
fused location client and the activity recognition client (`ActivityRecognition`, `ActivityTransitionRequest`,
`ActivityTransitionResult`). The platform part uses `android.location.LocationManager` and
`android.location.LocationRequest` (API 31). `androidx.core` (`ContextCompat.registerReceiver`) is already there.

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (new `tracking` package, plain Kotlin) | New `Tracker`: still / moving state, active request, stop point, passive listener, reading validation, 50 m rule, points handed to the queue. Seams `TrackingLocation` and `ActivityRecognition`. JVM-tested with fakes. #100: no-movement timeout and resume on a far passive reading inside `Tracker`; seams unchanged. |
| Locator domain (`foreground`) | `LocationServiceCore` owns a `Tracker`, starts it whenever the service runs with location and notifications, stops it when the service stops; idle text becomes «Rastreo activo». |
| Locator domain (`queue`) | `OfflineQueue.add(fix: Fix)` and `QueueSender.enqueue(fix: Fix)`: a fix without sample enters the queue and triggers an attempt. Sending, retries and discard rules are unchanged. |
| Locator Android adapters (`service`) | New `AndroidTrackingLocation` (fused client for balanced requests, `LocationManager` for network and passive) and `PlayServicesActivityRecognition` (activity transitions through a dynamically registered receiver). `LocationService` wires them. #100: the fused request mapping becomes an `internal` function with `setWaitForAccurateLocation(false)`; the transition list and mapping become `internal` for unit tests. |
| Locator manifest | Adds `android.permission.ACTIVITY_RECOGNITION`. Nothing else. |
| Locator persistence | Not affected: points use the existing `queue/` files; `last.json` is not touched by tracking. No migration. The last stored point (for the 50 m rule) lives in memory only. |
| Locator UI | Not affected: no new screen or action; the status screen already counts queued elements. Only the notification text changes. |
| Locator network | Not affected: points are ordinary fixes of the batch contract of #13. |
| Server, agent | Not affected (issue `[#79]` locator part; server contract unchanged; the agent's grant is #82). `agent/README.md` («Atalaya activo» check) is updated by the owner outside this change. |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`. |

#100 touches only `Tracker` and the two Play services adapters, plus the README. Not affected: `LocationServiceCore`
and `LocationService` (no new parameter: the timer uses the scope the tracker already has), the queue, persistence
(timer state is in memory; no migration), the UI and notification, the manifest (no new permission), the network
contract, the server, the agent and CI.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-TRACKING-001 | FR-TRACKING-001 | `Tracker` has `start()` and `stop()` only; neither `LocationServiceCore`, `LocationService`, `StatusScreen` nor any intent action, extra or command calls `stop()` except the core's own stop path (service stopping for missing permissions, ADR 0005). A fix start (any action or extras, `REQUEST_LOCATION`) never calls `stop()`, and `start()` on a started tracker opens, closes or reopens no request and no listener (TC-129); since #98 its only effect is the recognition attempt of TS-TRACKING-021. |
| TS-TRACKING-002 | FR-TRACKING-002, FR-TRACKING-003 | The core calls `tracker.start()` each time it leaves `STOPPED` or ends a one-shot with `canRunIdle(permissions)` true (location and notifications): boot, restart (`null` intent), fix start, command fix. Without `canRunIdle` the tracker is never started, so the tracking provider records no request and no passive listener (TC-128). Every `surface.stop()` path calls `tracker.stop()` first. |
| TS-TRACKING-003 | FR-TRACKING-002, FR-TRACKING-004, FR-TRACKING-025 | `start()` enters `MOVING` (no activity data counts as moving), opens the moving request and the passive listener, then starts recognition (TS-TRACKING-008) and, when recognition is on, arms the no-movement timer (TS-TRACKING-021). |
| TS-TRACKING-004 | FR-TRACKING-004, FR-TRACKING-005, FR-TRACKING-006 | Moving request: `ActiveRequest(kind, intervalMs = MOVING_INTERVAL_MS = 120_000, minDistanceM = MIN_DISTANCE_M = 50.0)`, `kind = BALANCED` when `playServices`, else `NETWORK`. There is no high-accuracy kind in `RequestKind`; tracking cannot ask for one. |
| TS-TRACKING-005 | FR-TRACKING-005, FR-TRACKING-011, FR-TRACKING-012 | A moving or passive reading is stored as a point when it is valid (TS-TRACKING-006) and there is no last point or `distanceM(last, reading) >= 50.0`. Otherwise it is dropped. `last` is the last point stored by any path (moving, passive, stop) in this process; a one-shot fix never sets it. |
| TS-TRACKING-006 | FR-TRACKING-012 | Valid reading: `prov` in `{gps, fused, network}`; `lat`, `lon`, `acc` finite; `lat` in [-90, 90]; `lon` in [-180, 180]; `acc >= 0`. The adapters keep Android's provider string as is (no mapping to `fused`), and a location without accuracy gets `acc = -1.0`, so both are rejected here. |
| TS-TRACKING-007 | FR-TRACKING-005 | `distanceM` is the haversine distance with Earth radius 6 371 008.8 m (plain Kotlin, no `android.location.Location`). The `Pk` grid of the test cases gives 55.6 m per step and `NEAR0`/`FAR1` 44.5 m. |
| TS-TRACKING-008 | FR-TRACKING-009, FR-TRACKING-010 | Recognition is started only when `playServices` and `permissions.isGranted(ACTIVITY_RECOGNITION)` at `start()`; `recognition.start(listener)` returning `false` also means unavailable. The tracker keeps the outcome in `recognizing` (true only when started and `start` returned `true`; false again after `stop()`). Without recognition no activity reaches the tracker and the no-movement timer is never armed, so it stays `MOVING` for the whole run. A later grant takes effect at the next `start()` from `STOPPED` (next service start or process). |
| TS-TRACKING-009 | FR-TRACKING-007, FR-TRACKING-008 | `STILL` while `MOVING`, or the no-movement timer firing (TS-TRACKING-021): cancel the no-movement timer; close the moving request; open the stop request `ActiveRequest(kind, intervalMs = STOP_INTERVAL_MS = 1_000, minDistanceM = 0.0)`; launch a `delay(STOP_TIMEOUT_MS = 30_000)` job on the core scope; state `STOPPING`. The first valid reading of the stop request is stored as a point whatever its distance, then the request is closed and the timeout cancelled; state `STILL`. When the timeout fires first, the request is closed with no point; state `STILL`. In `STILL` no active request is open; the passive listener stays. |
| TS-TRACKING-010 | FR-TRACKING-007 | `STILL` while `STOPPING` or `STILL` does nothing (one stop point per stop, TC-142). Readings delivered to a closed subscription are ignored (each subscription's callback checks that it is still the current one), so a late stop reading is never stored (TC-140). |
| TS-TRACKING-011 | FR-TRACKING-009 | Any other activity (including `UNKNOWN`, which is what leaving `STILL` maps to, TS-TRACKING-024) while `STOPPING` (cancel timeout, close the stop request, no stop point) or `STILL`, whatever made it still (`STILL` or no-movement timeout): `resume()` = open the moving request, state `MOVING`, arm the no-movement timer (TS-TRACKING-021). Any other activity while `MOVING` does nothing (it does not restart the no-movement count). |
| TS-TRACKING-012 | FR-TRACKING-011, FR-TRACKING-008 | The passive listener is opened at `start()` and closed only at `stop()`; it is not an `ActiveRequest`. Passive readings follow TS-TRACKING-005 in every state; in `STILL` a stored one also resumes moving (TS-TRACKING-023). Our own active readings that Android also delivers passively are 0 m from the stored point and are dropped by the same rule. |
| TS-TRACKING-013 | FR-TRACKING-013, FR-TRACKING-014 | A stored point is `reading.toFix()` (`ts` = reading time) handed to `onPoint(fix)`; `LocationService` passes `QueueSender::enqueue(Fix)`. `OfflineQueue.add(fix)` stores one `QueuedFix` with a new UUID id and no sample, then applies the age and size drops of `add(report)` (the new fix is never dropped for size). `QueueSender.enqueue(fix)` adds it, ensures the device id exists and triggers an attempt, as `enqueue(report)`. |
| TS-TRACKING-014 | FR-TRACKING-015 | Nothing new: without network or address the attempt does nothing; the network return triggers; the queue's order, persistence and id reuse apply to points as to any fix. |
| TS-TRACKING-015 | FR-TRACKING-016, FR-TRACKING-017 | `OneShot` is unchanged and still writes `last.json` and calls `onReport`. `Tracker` has no access to `LastFixCache` or `OneShot`; its points go only to `onPoint`. The one-shot source and the tracking provider are separate seams. |
| TS-TRACKING-016 | FR-TRACKING-018 | No locator code logs (no `android.util.Log`, `println`, `printStackTrace`) a `Reading`, `Fix`, `QueuedFix` or batch, nor an exception message that could carry one. The tracking classes and adapters log nothing. |
| TS-TRACKING-017 | FR-TRACKING-019 | `AndroidManifest.xml` adds `<uses-permission android:name="android.permission.ACTIVITY_RECOGNITION" />`. The manifest checker's allowed list becomes ten. `play-services-location` merges no `uses-permission` (the merged manifest of #30 already passes with nine), and the Play services `com.google.android.gms.permission.ACTIVITY_RECOGNITION` is not declared (it is only needed below API 29). |
| TS-TRACKING-018 | FR-TRACKING-024 | `LocationServiceCore.IDLE_TEXT = "Rastreo activo"`; `BUSY_TEXT` unchanged. The core shows `IDLE_TEXT` at rest whatever the tracker's state; the tracker never touches the surface. `LocationService.satisfyForegroundContract` keeps using `IDLE_TEXT`. |
| TS-TRACKING-019 | FR-TRACKING-020, FR-TRACKING-021 | `Tracker`, `TrackingLocation`, `ActivityRecognition`, `ActiveRequest`, `Activity` and the core have no `android.*` in their signatures. Timeouts use `delay` on the injected scope; tests run under `runTest` with `VirtualClock`. Test coordinates are the fake grid of the test cases. |
| TS-TRACKING-028 | FR-TRACKING-028 | (#98) `start()` on a started tracker calls `tryRecognition()`. The core already calls `tracker.start()` on every order with `canRunIdle` (shell command, other start including the agent's, fix command `REQUEST_LOCATION`, «Actualizar ahora») and at each one-shot end, so a grant is used at the first order after it without waiting for the clock. A boot, restart or dismissal of a running service is not an order and does not call it. |
| TS-TRACKING-029 | FR-TRACKING-028, FR-TRACKING-010 | (#98) Recognition check: while the tracker is started, not recognising and `playServices` is true, a job on the core scope runs `delay(RECOGNITION_CHECK_MS = 300_000)` then `tryRecognition()`, in a loop that ends once recognition runs. Launched at `start()` from `OFF`, so the marks fall at start + k·5 min and a grant at any time is used at most 5 min later. Not launched without Play services (TC-194). Cancelled by `stop()`. At most one such job exists. |
| TS-TRACKING-030 | FR-TRACKING-029 | (#98) Starting recognition late only registers the activity listener: it opens, closes and reopens no request, keeps `state`, `active`, `passive` and `last`, and never touches the core state or the notification. `recognition.start` is called once per successful start (the `recognising` flag), so repeated orders and marks after the grant neither register twice nor give a second stop point. |
| TS-TRACKING-031 | FR-TRACKING-028 | (#98) Every reading delivered to a current subscription (moving, stop or passive) also calls `tryRecognition()` before it is handled. Not needed by the JVM cases; it gives the device more wake-up points than the 5-min check (see Compatibility). |
| TS-TRACKING-020 | FR-TRACKING-022, FR-TRACKING-023 | `apps/locator/README.md`: new "Continuous tracking" section, renamed idle text, permission list and commands, checklist steps (section `apps/locator/README.md` below). #100 adds to that section and to the checklist (TS-TRACKING-027). |
| TS-TRACKING-021 | FR-TRACKING-025, FR-TRACKING-008, FR-TRACKING-010 | No-movement timer: `noMovement: Job?`, `NO_MOVEMENT_MS = 600_000`. `armNoMovement()` cancels the previous job and launches `scope.launch { delay(NO_MOVEMENT_MS); if (state == MOVING) startStopping() }`; it does nothing unless `recognizing`. It is armed on entering `MOVING` (`start()` after recognition starts, `resume()`) and re-armed by TS-TRACKING-022. It is cancelled on leaving `MOVING` (`startStopping()`) and in `stop()`. When it fires, the tracker goes still exactly as on `STILL` (TS-TRACKING-009, -010): stop request, 30 s stop timeout, then `STILL` with no active request. So with no report and no movement the last active request closes at most `NO_MOVEMENT_MS + STOP_TIMEOUT_MS` (10 min 30 s) after the start. |
| TS-TRACKING-022 | FR-TRACKING-025 | The count restarts (`armNoMovement()`) only when, in `MOVING`, a moving or passive reading is stored and there was a previous point (`last != null`) at 50 m or more from it. The first point of the process (no `last`) and dropped readings (under 50 m or invalid) do not touch the timer. A reported activity while `MOVING` does not touch it either. |
| TS-TRACKING-023 | FR-TRACKING-026, FR-TRACKING-011 | In `STILL`, a passive reading stored by TS-TRACKING-005 (valid and 50 m or more from `last`) is stored first and then `resume()` runs (moving request open, `MOVING`, timer armed). A passive reading under 50 m is dropped and changes nothing. In `STOPPING` a stored passive reading does not resume: the stop request's own reading also reaches the passive listener and could arrive first, which would cancel the stop; `STOPPING` lasts at most 30 s and ends in `STILL`, where the rule applies. In `MOVING` a stored passive reading only restarts the count (TS-TRACKING-022); no second moving request is opened. |
| TS-TRACKING-024 | FR-TRACKING-009 | `PlayServicesActivityRecognition`: the transition list and the transition → `Activity` mapping move out of the private companion as `internal val ACTIVITY_TRANSITIONS: List<ActivityTransition>` and `internal fun toActivity(type: Int, transition: Int): Activity`, unchanged in content: EXIT of any type → `UNKNOWN`; ENTER `STILL`/`WALKING`/`RUNNING`/`ON_BICYCLE`/`IN_VEHICLE` → the same `Activity`; the list holds ENTER for those five and EXIT `STILL`. `start()` uses them. |
| TS-TRACKING-025 | FR-TRACKING-027, FR-TRACKING-004 | `AndroidTrackingLocation`: the fused request is built by `internal fun ActiveRequest.toFusedRequest(): com.google.android.gms.location.LocationRequest` = `Builder(Priority.PRIORITY_BALANCED_POWER_ACCURACY, intervalMs).setMinUpdateDistanceMeters(minDistanceM.toFloat()).setWaitForAccurateLocation(false).build()`. `request()` uses it for every `BALANCED` request (moving and stop). The priority is a constant: no `ActiveRequest` can map to `PRIORITY_HIGH_ACCURACY`. The platform `NETWORK` request has no such flag and stays as is. |
| TS-TRACKING-026 | FR-TRACKING-020 | Not used: reading the current activity once at start (issue option "initial state"). The timer alone meets FR-TRACKING-025, and a one-off read needs a second Play services registration (`requestActivityUpdates` with its own `PendingIntent` and receiver) that the JVM tests cannot reach. The `ActivityRecognition` seam does not change. |
| TS-TRACKING-027 | FR-TRACKING-022, FR-TRACKING-023 | `apps/locator/README.md`, "Continuous tracking": the moving request does not wait for an accurate location (`waitForAccurateLocation` off; GPS never switched on by tracking); with recognition, 10 min in moving without a point at 50 m or more from the previous one go still as with `STILL` (stop point, then no active request; at most 10 min 30 s after a start already still); moving resumes on an activity other than `STILL`, on leaving `STILL`, or on a passive reading at 50 m or more from the last point; without recognition the timeout does not apply. Manual checklist: the steps of TC-186 (restart while on the table, `su -c dumpsys location` at about 1, 11 and 30 min: no active request of `com.jorge.locator` at 11 and 30 min, no `gps` or high-accuracy request in any) and TC-187 (walk 5 min: a balanced active request is listed). |
| TS-TRACKING-032 | FR-TRACKING-030 | (#98) `apps/locator/README.md`: the late-grant sentence in "Continuous tracking" and checklist step 59 (section `apps/locator/README.md` below). |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `tracking/` (new, plain Kotlin, JVM-testable)

```kotlin
// TrackingLocation.kt
enum class RequestKind { BALANCED, NETWORK }

/** An active location request: never the passive one. */
data class ActiveRequest(val kind: RequestKind, val intervalMs: Long, val minDistanceM: Double)

/** An open request or listener; closing twice is harmless. */
fun interface Subscription { fun close() }

/** Where tracking readings come from. Callbacks run on the scope's thread (main on the device). */
interface TrackingLocation {
    fun request(request: ActiveRequest, onReading: (Reading) -> Unit): Subscription
    fun listenPassive(onReading: (Reading) -> Unit): Subscription
}

// ActivityRecognition.kt
enum class Activity { STILL, WALKING, RUNNING, ON_BICYCLE, IN_VEHICLE, UNKNOWN }

interface ActivityRecognition {
    /** Starts reporting activities to [onActivity]; false when it cannot (no permission, no Play services, error). */
    fun start(onActivity: (Activity) -> Unit): Boolean
    fun stop()
}

// Tracker.kt
class Tracker(
    private val location: TrackingLocation,
    private val recognition: ActivityRecognition,
    private val permissions: PermissionState,
    private val playServices: Boolean,
    private val scope: CoroutineScope,
    private val onPoint: (Fix) -> Unit,
) {
    fun start()
    fun stop()
    companion object {
        const val MOVING_INTERVAL_MS = 120_000L
        const val STOP_INTERVAL_MS = 1_000L
        const val STOP_TIMEOUT_MS = 30_000L
        const val MIN_DISTANCE_M = 50.0
        const val NO_MOVEMENT_MS = 600_000L // #100
        const val RECOGNITION_CHECK_MS = 300_000L // #98
    }
}

// Points.kt
internal fun Reading.isValidPoint(): Boolean
internal fun distanceM(aLat: Double, aLon: Double, bLat: Double, bLon: Double): Double
```

`Reading` and `Fix` are the existing types of `location/`; `PermissionState` is the one of `status/`.

#### State and transitions

State: `OFF` (initial), `MOVING`, `STOPPING`, `STILL`; `active: Subscription?`, `passive: Subscription?`,
`stopTimeout: Job?`, `noMovement: Job?` (#100), `recognizing: Boolean` (#100), `last: Fix?`.
`moving()` = `location.request(ActiveRequest(kind, 120_000, 50.0), ::onFarReading)`.

| Event | State | Effect |
| --- | --- | --- |
| `start()` | `OFF` | `MOVING`; `active = moving()`; `passive = location.listenPassive(::onFarReading)`; `recognizing` = recognition allowed (TS-TRACKING-008) `&& recognition.start(::onActivity)`; `armNoMovement()`. |
| `start()` | other | nothing. |
| `stop()` | any | `recognition.stop()`; `recognizing = false`; cancel `stopTimeout` and `noMovement`; close `active` and `passive`; `OFF`. `last` is kept. |
| activity `STILL` or `noMovement` fires | `MOVING` | `startStopping()`: cancel `noMovement`; close `active`; `active = location.request(ActiveRequest(kind, 1_000, 0.0), ::onStopReading)`; `stopTimeout = scope.launch { delay(30_000); settle() }`; `STOPPING`. |
| activity `STILL` | `STOPPING`, `STILL`, `OFF` | nothing. |
| other activity | `STOPPING` | cancel `stopTimeout`; close `active`; `resume()`. |
| other activity | `STILL` | `resume()`. |
| other activity | `MOVING`, `OFF` | nothing. |
| moving reading | `MOVING`, from the current `active` | store if valid and ≥ 50 m from `last` (or no `last`); when stored with a `last` before it, `armNoMovement()`. |
| stop reading | `STOPPING`, from the current `active` | if valid: store (no distance rule); `settle()`. Invalid: keep waiting. |
| passive reading | `MOVING` | as a moving reading (store, and re-arm when stored with a `last` before it). |
| passive reading | `STOPPING` | store if valid and ≥ 50 m from `last` (or no `last`); state unchanged (TS-TRACKING-023). |
| passive reading | `STILL` | store if valid and ≥ 50 m from `last` (or no `last`); when stored, `resume()`. |

`resume()`: `active = moving()`; `MOVING`; `armNoMovement()`. `armNoMovement()`: when `recognizing`, cancel
`noMovement` and `noMovement = scope.launch { delay(NO_MOVEMENT_MS); if (state == MOVING) startStopping() }`; else
nothing. `settle()`: cancel `stopTimeout`, close `active`, `active = null`, `STILL`. "Store" = `last = reading.toFix()`;
`onPoint(last)`. Each subscription callback first checks that its subscription is still the current one (`active` /
`passive`), so readings after `close()` are ignored whatever the provider does.

`onFarReading` serves the moving request and the passive listener; it computes "stored" and "had a previous point"
before storing, then applies the state rule above. A sketch:

```kotlin
private fun onFarReading(reading: Reading) {
    if (state == State.OFF || !reading.isValidPoint()) return
    val prev = last
    if (prev != null && distanceM(prev.lat, prev.lon, reading.lat, reading.lon) < MIN_DISTANCE_M) return
    store(reading)
    when (state) {
        State.MOVING -> if (prev != null) armNoMovement()
        State.STILL -> resume()
        else -> Unit
    }
}
```

### `foreground/LocationServiceCore.kt`

Constructor gains, after `scope`:

```kotlin
tracking: TrackingLocation,
recognition: ActivityRecognition,
playServices: Boolean,
onReport: (Report) -> Unit = {},
onPoint: (Fix) -> Unit = {},
```

It builds `Tracker(tracking, recognition, permissions, playServices, scope, onPoint)` next to its `OneShot`.

- `onBootOrRestart`: in the `STOPPED` + `canRunIdle` branch, after `foreground()`, `tracker.start()`.
- `onFixStart` with notifications: after `foreground()`, `if (canRunIdle(permissions)) tracker.start()`.
- `ended`: in the `canRunIdle` branch, `tracker.start()` (no-op when started).
- `stop()`: `tracker.stop()` before `surface.stop()`.
- `IDLE_TEXT = "Rastreo activo"`.

The tracker never changes the state or the notification.

### `queue/`

- `OfflineQueue.add(fix: Fix)` (`@Synchronized`): `store(QueuedFix(newId(), fix.lat, fix.lon, fix.acc, fix.ts, fix.prov))`
  inside the same `IOException`/`SecurityException` guard as `add(report)`, then `dropExpired()` and the size loop with
  `firstNew` as in `add(report)`. Extract the shared tail into a private function.
- `QueueSender.enqueue(fix: Fix)`: `queue.add(fix)`, the same device id attempt, `trigger()`.

### `service/` (Android adapters, not JVM-tested)

`AndroidTrackingLocation(context, playServices: Boolean) : TrackingLocation`, `@SuppressLint("MissingPermission")`:

- `request(r, cb)`:
  - `BALANCED` (only built when `playServices`): `fused.requestLocationUpdates(r.toFusedRequest(),
    context.mainExecutor, listener)`; close → `fused.removeLocationUpdates(listener)`. `toFusedRequest()` is the
    top-level `internal` mapping of TS-TRACKING-025 (`PRIORITY_BALANCED_POWER_ACCURACY`, `r.intervalMs`,
    `setMinUpdateDistanceMeters(r.minDistanceM.toFloat())`, `setWaitForAccurateLocation(false)`); it takes no
    `Context`, so a JVM test calls it with the real Play services classes. No `setMaxUpdateDelayMillis`, so readings
    are not batched (≤ 1 min).
  - `NETWORK`: `manager.requestLocationUpdates(LocationManager.NETWORK_PROVIDER,
    android.location.LocationRequest.Builder(r.intervalMs).setMinUpdateDistanceMeters(r.minDistanceM.toFloat())
    .setQuality(LocationRequest.QUALITY_BALANCED_POWER_ACCURACY).build(), context.mainExecutor, listener)`; close →
    `manager.removeUpdates(listener)`.
- `listenPassive(cb)`: `manager.requestLocationUpdates(LocationManager.PASSIVE_PROVIDER,
  LocationRequest.Builder(0).build(), context.mainExecutor, listener)`; close → `removeUpdates`.
- Without location permission, or on `SecurityException`/`IllegalArgumentException` (provider missing), return a
  no-op `Subscription` and deliver nothing.
- Readings: `Reading(lat, lon, acc = if (hasAccuracy()) accuracy.toDouble() else -1.0, prov = provider.orEmpty(),
  timeMs = time)`, a new `Location.toRawReading()` (the one-shot's `toReading()` maps unknown providers to `fused` and
  stays as is).

`PlayServicesActivityRecognition(context) : ActivityRecognition`, `@SuppressLint("MissingPermission")`:

- `start(cb)`: if `ACTIVITY_RECOGNITION` is not granted return `false`. Register a `BroadcastReceiver` with
  `ContextCompat.registerReceiver(context, receiver, IntentFilter(ACTION_TRANSITION), RECEIVER_NOT_EXPORTED)`; build
  `PendingIntent.getBroadcast(context, 0, Intent(ACTION_TRANSITION).setPackage(packageName), FLAG_UPDATE_CURRENT or
  FLAG_MUTABLE)` (mutable: Play services fills the result extras); call
  `ActivityRecognition.getClient(context).requestActivityTransitionUpdates(ActivityTransitionRequest(transitions),
  pendingIntent)` with transitions ENTER for `STILL`, `WALKING`, `RUNNING`, `ON_BICYCLE`, `IN_VEHICLE` and EXIT for
  `STILL`. A `SecurityException` returns `false` after unregistering. `ACTION_TRANSITION =
  "com.jorge.locator.action.ACTIVITY_TRANSITION"`.
- `onReceive`: `ActivityTransitionResult.extractResult(intent)?.transitionEvents?.lastOrNull()` mapped: ENTER `X` → `X`;
  EXIT `STILL` → `UNKNOWN`. Delivered on the main thread. #100: the list of transitions and the mapping are the
  top-level `internal val ACTIVITY_TRANSITIONS` and `internal fun toActivity(type, transition)` of TS-TRACKING-024.
- `stop()`: `removeActivityTransitionUpdates(pendingIntent)`, `unregisterReceiver` (each in `try`).

`UnavailableActivityRecognition : ActivityRecognition` (`start` returns `false`), used without Play services.

The backup geofence of #79 is not used: activity transitions already report the exit from `STILL`, and the functional
specification makes it optional.

### `LocationService.kt`

`onCreate`: `val playServices = isGooglePlayServicesAvailable(this) == SUCCESS` (already computed for the one-shot
source); pass `AndroidTrackingLocation(this, playServices)`, `if (playServices) PlayServicesActivityRecognition(this)
else UnavailableActivityRecognition`, `playServices`, `onReport = sender::enqueue`, `onPoint = sender::enqueue`
(the `Fix` overload). No new start action, extra or notification action.

### `AndroidManifest.xml`

```xml
<uses-permission android:name="android.permission.ACTIVITY_RECOGNITION" />
```

### `apps/locator/README.md`

- New "Continuous tracking" section: always on while the service runs, with no command, setting or button to switch
  it off (ADR 0006); still and moving from activity recognition (`STILL` = still; anything else, no data or no
  recognition = moving); the moving request (balanced, every 2 min at most, 50 m; platform network provider without
  Google Play services); the stop point (balanced reading within 30 s, stored whatever its distance); no active
  request while still; passive readings stored at 50 m or more from the last point; points enter the offline queue as
  fixes without sample and are sent at once with network; `last.json` stays the last one-shot; no coordinate in logs;
  `ACTIVITY_RECOGNITION` granted by the agent (#82).
- Every «Atalaya activo» becomes «Rastreo activo» (service section, one-shot section and every checklist step that
  names it, such as 8, 9, 10, 12, 20, 21, 23 and 24).
- The declared permissions list has ten entries.
- Tests paragraph: the fake tracking provider and activity recognition.
- Manual checklist: new steps for TC-162 – TC-168 (walk 20 min with the map open; 1 h still with `su -c dumpsys
  location` at about 2, 30 and 60 min; resume walking; walk without network; reboot without opening the app;
  `logcat` search for coordinates; notification texts).
- #100 (TS-TRACKING-027): the "Continuous tracking" section adds the request without accurate-location wait, the
  no-movement timeout (10 min, only with recognition) and the resume on leaving `STILL` or on a passive reading at
  50 m or more; the manual checklist adds the steps of TC-186 and TC-187.

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Reading with provider `passive`, empty or unknown | Not stored. |
| Reading with `lat`/`lon` out of range, NaN, or `acc` negative or missing | Not stored. |
| Moving or passive reading under 50 m from the last point | Not stored. |
| No stop reading within 30 s | No stop point; request closed; `STILL`. |
| Recognition without permission, without Play services or failing to register | Always `MOVING`; the no-movement timer is never armed. |
| Recognition registered but never reporting (device already still at start) | The no-movement timer goes still after 10 min without a point at 50 m or more from the previous one. |
| Passive reading with network jitter of 50 m or more while still | Stored and resumes moving (FR-TRACKING-026); the timer brings it back to still after 10 min without movement. |
| Location permission revoked while running | Adapters catch `SecurityException`; requests deliver nothing. The core stops the service at the next one-shot end or start that finds `canRunIdle` false (TS-FGSERVICE-012), which stops the tracker. |
| Queue write fails | The point is lost (same as a report, TS-OFFQUEUE-006); tracking goes on. |
| Server `503`/cut/`400` | Queue rules unchanged (retry with the same id; `400` drops the batch). |

## Persistence

- Points: `queue/<seq>-f.json` as any fix; no sample file. Age (24 h) and size (5000) limits apply.
- `last.json`: unchanged by tracking.
- Tracker state and `last` are in memory; after a process restart tracking begins in `MOVING` with no last point, so
  the first valid reading is stored. No migration, no data at risk.
- #100: the no-movement timer and `recognizing` are in memory only; after a process restart the count starts again
  at the start (TC-174 restart run). No migration.

## Concurrency

- On the device the core's scope is `Dispatchers.Main.immediate`; the adapters deliver readings and activities on
  the main executor / main thread, so the tracker has no lock. `onPoint` does the small blocking queue write on the
  main thread, as `onReport` already does.
- The stop timeout and the no-movement timer are coroutines on the core scope; cancelling the scope (process death)
  cancels them. Both run on the same thread as the callbacks, so a timer firing and a reading cannot interleave; the
  no-movement job checks `state == MOVING` before stopping, and every state change out of `MOVING` cancels it.
- Tests: `backgroundScope` of `runTest`, single thread, virtual time; the fake provider and recognition call back
  synchronously.

## Compatibility

- minSdk 31: `LocationRequest.Builder`, `LocationManager.requestLocationUpdates(String, LocationRequest, Executor,
  LocationListener)` and `PASSIVE_PROVIDER` are API 31. `ACTIVITY_RECOGNITION` is a runtime permission (API 29+),
  granted by the agent (#82); `ContextCompat.registerReceiver` handles the API 33 export flag.
- A foreground service of type `location` keeps location updates and activity transitions in Doze.
- `dumpsys location` lists the passive listener as a passive request; FR-TRACKING-008 and TC-163 accept it.
- Existing installs: the notification text changes in place (same id and channel).
- Battery: balanced requests every 2 min with 50 m, nothing active while still. `MOVING_INTERVAL_MS` is 2 min, not
  5 min: with a 5 min interval a 20 min walk could give exactly 4 points, with no margin for FR-TRACKING-006.
- #100: `LocationRequest.Builder.setWaitForAccurateLocation` and `isWaitForAccurateLocation()` are in
  `play-services-location` 21.3.0 (already a dependency). Existing installs pick up the timer and the new fused request
  at the next service start; nothing is stored. A walk that keeps giving points at 50 m or more never hits the timer
  (TC-134 re-arms it at each step); a slow walk under 50 m in 10 min with recognition reporting no transition goes
  still and resumes on the next transition or far passive reading, which FR-TRACKING-025 accepts.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingLocation.kt` | New: `RequestKind`, `ActiveRequest`, `Subscription`, `TrackingLocation`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/ActivityRecognition.kt` | New: `Activity`, `ActivityRecognition`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Points.kt` | New: validation and distance. |
| `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt` | Owns the tracker; new constructor parameters; `IDLE_TEXT`. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt` | `add(fix: Fix)`. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/QueueSender.kt` | `enqueue(fix: Fix)`. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidTrackingLocation.kt` | New adapter, `toRawReading()`. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/PlayServicesActivityRecognition.kt` | New adapter and `UnavailableActivityRecognition`. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` | Wiring. |
| `apps/locator/app/src/main/AndroidManifest.xml` | `ACTIVITY_RECOGNITION`. |
| `apps/locator/README.md` | Tracking section, texts, permissions, checklist. |

`OneShot`, `LastFixCache`, the one-shot sources, `BootReceiver`, the status screen, `build.gradle.kts` and
`libs.versions.toml` do not change.

#100 changes:

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | `NO_MOVEMENT_MS`, `noMovement`, `recognizing`, `armNoMovement()`, `resume()`; `onFarReading` per state; timer cancelled in `startStopping()` and `stop()`; doc comment updated. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidTrackingLocation.kt` | `internal fun ActiveRequest.toFusedRequest()` with `setWaitForAccurateLocation(false)`, used by `request()`. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/PlayServicesActivityRecognition.kt` | `ACTIVITY_TRANSITIONS` and `toActivity` become top-level `internal`; behaviour unchanged. |
| `apps/locator/README.md` | TS-TRACKING-027. |

`TrackingLocation.kt`, `ActivityRecognition.kt`, `Points.kt`, `LocationServiceCore.kt`, `LocationService.kt`, the
manifest, the queue and the Gradle files do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, `TemporaryFolder`, `MockWebServer`.

| File | Test cases | Level |
| --- | --- | --- |
| `tracking/TrackingStartTest.kt` | TC-126 – TC-132 | integration (JVM), `LocationServiceCore` through `TrackingHarness` |
| `tracking/MovingTest.kt` | TC-133 – TC-138 | same |
| `tracking/StillTest.kt` | TC-139 – TC-146 | same |
| `tracking/PassiveTest.kt` | TC-147 – TC-150 | same |
| `tracking/OfflineTrackingTest.kt` | TC-151 – TC-153 | same, network lost and restart over the same folder |
| `tracking/OneShotTrackingTest.kt` | TC-154 – TC-157 | same |
| `tracking/LogPrivacyTest.kt` | TC-158 | same, `System.out`/`System.err` replaced by capturing streams for the run |
| `tracking/TrackingHarness.kt` | — | Helpers (below) |
| `ManifestTest.kt` | TC-089 – TC-094 (ten permissions), TC-159 – TC-161 | integration (JVM): merged manifest and fixtures |
| `foreground/ServiceHarness.kt` | TC-061 – TC-084 | `IDLE = "Rastreo activo"`; builds the core with a `FakeTrackingLocation`, unavailable recognition and `playServices = true` |
| `Fakes.kt` | — | Adds `FakeTrackingLocation` and `FakeActivityRecognition`; manual-case note for #83 |
| `foreground/LocationServiceCoreTest.kt` | TC-064, TC-074, TC-077 – TC-079 | updated per "Existing cases changed" |
| `apps/locator/README.md` | TC-105, TC-107, TC-170 – TC-172 | review |
| — | TC-052 – TC-054, TC-056, TC-096, TC-098, TC-100, TC-101, TC-104, TC-162 – TC-169 | manual device checklist |
| — | TC-173 | the Gradle build command |

`FakeTrackingLocation`: records every `request` as `Opened(request, at)` and every close; `activeRequests` = open
non-passive subscriptions; `passiveRegistered`; `deliver(reading)` calls the callback of the open active request (none
open → dropped); `deliverPassive(reading)` calls the passive callback when registered.

`FakeActivityRecognition(available: Boolean)`: `start` returns `available` and keeps the callback; `report(activity)`
calls it when started (else nothing); `stop` drops it. "Recognition unavailable for lack of permission" is
`ACTIVITY_RECOGNITION` missing from `FakePermissionState`; "no Google Play services" is `playServices = false` with an
unavailable fake.

`TrackingHarness`: one `ServiceHarness`-like device whose core gets `onReport = sender::enqueue` and
`onPoint = sender::enqueue` of a real `QueueSender`/`OfflineQueue`/`DeviceIdStore` over the same temporary folder
(as `QueueHarness`), the `ScriptedServer` dispatcher, `FakeConnectivity`, `VirtualClock` at T0, and helpers `at(ms)`,
`report(activity)`, `active(Pk, t)`, `passive(Pk, t, prov)`, `serverFixes()`, `restartInNewProcess()` (new core,
queue and sender over the same folder). Readings are delivered synchronously, then `runCurrent()`.

Notes for specific cases:

- TC-126, TC-143: "interval at most 300000 ms" is asserted on `ActiveRequest.intervalMs` (120 000), "minimum distance
  50 m" on `minDistanceM == 50.0`; "no high-accuracy" holds by type and is asserted as every recorded kind being
  `BALANCED`.
- TC-140, TC-141: the boundaries are the stop timeout `delay(30_000)` from the `STILL` report: open at T0+129999,
  closed at T0+130000.
- TC-159 – TC-161: `ALLOWED_PERMISSIONS` gains `ACTIVITY_RECOGNITION`; the TC-160 look-alike is
  `com.google.android.gms.permission.ACTIVITY_RECOGNITION`.

### #100 test files

Under `apps/locator/app/src/test/java/com/jorge/locator/`. The fakes and `TrackingHarness` need no change:
`FakeTrackingLocation.opened` / `activeRequests` / `passiveRegistered` and `FakeActivityRecognition` that never
reports already express "no activity is ever reported" and "the stop request never answers".

| File | Test cases | Level |
| --- | --- | --- |
| `tracking/NoMovementTest.kt` (new) | TC-174 – TC-178, TC-183; TC-185 for the TC-174 runs | integration (JVM) through `TrackingHarness` |
| `tracking/ResumeTest.kt` (new) | TC-179, TC-181, TC-182; TC-185 for the TC-179 and TC-181 runs | same |
| `service/ActivityTransitionMappingTest.kt` (new) | TC-180 | unit (JVM): `toActivity` and `ACTIVITY_TRANSITIONS` with the real Play services `ActivityTransition` and `DetectedActivity` |
| `service/FusedRequestMappingTest.kt` (new) | TC-184 | unit (JVM): `ActiveRequest.toFusedRequest()` for the moving request (`BALANCED`, 120 000 or 300 000 ms, 50 m) and the stop request (`BALANCED`, `Tracker.STOP_INTERVAL_MS`, 0 m); asserts `isWaitForAccurateLocation` false, `priority` 102, `intervalMillis`, `minUpdateDistanceMeters` |
| `tracking/PassiveTest.kt` | TC-148 (changed) | the active-request count after the passive `P1` becomes 1 and it is the moving request |
| `tracking/OneShotTrackingTest.kt` | TC-155 (changed) | after the passive `P3` exactly one moving request |
| `tracking/StillTest.kt` | TC-145 (changed) | already holds: one hour without readings, one moving request throughout (no assertion change needed; a comment names FR-TRACKING-010) |
| `apps/locator/README.md` | TC-170, TC-171 (changed) | review |
| — | TC-186, TC-187 | manual device checklist |
| — | TC-173 (changed) | the Gradle build command |

Notes:

- Boundaries: the no-movement timer is `delay(600_000)` from the start or the last restart: TC-174 open at
  T0+599999, closed at T0+600000; TC-176 restarted by `P1` at T0+300000, so closed at T0+900000; TC-179 restarted by
  the resume at T0+1200000, so closed at T0+1800000 and the stop request gone at T0+1830000.
- TC-174 "restart in a new process": `restartInNewProcess()` at T0 before the readings; the new tracker starts its own
  count.
- TC-180 and TC-184 rely on `unitTests.isReturnDefaultValues = true` (already set in `app/build.gradle.kts`) for any
  `android.*` stub the Play services builders touch (for example `WorkSource`).
- No other #83 test changes: the ones that run past 10 min with recognition either report `STILL` first (TC-139,
  TC-143, TC-144), run without recognition (TC-127, TC-145, `OfflineTrackingTest`), or store a point at 50 m or more
  at least every 10 min (TC-134).

## Refactoring

- **Reason**: tracking points are fixes without a sample; the queue only accepted a `Report` (always with a sample).
- **Scope**: `OfflineQueue.add` splits into `add(report)` and `add(fix)` sharing the drop logic; `QueueSender` gains the
  matching `enqueue`. No change to batches, ids or files.
- **Risk**: low; the queue tests of #27 keep covering `add(report)`.

#100:

- **Reason**: TC-180 and TC-184 test the adapters' pure mappings, which today are private (`toActivity`,
  `TRANSITIONS`) or inline in `request()` (the fused request).
- **Scope**: move them to top-level `internal` declarations in the same files; no behaviour change except
  `setWaitForAccurateLocation(false)`.
- **Risk**: low; `internal` keeps them out of any public API, and the adapters still have no JVM test beyond these
  mappings.

## Late grant of activity recognition (#98)

### Tiers

| Tier | Change |
| --- | --- |
| Locator domain (`tracking`) | `Tracker` only: `recognising`, `recognitionCheck`, `tryRecognition()`, `start()` on a started tracker, `stop()`, readings (TS-TRACKING-028 – TS-TRACKING-031). |
| Locator domain (`foreground`, `queue`, `location`) | Not affected: the core already calls `tracker.start()` on every order and at each one-shot end with `canRunIdle`; points, queue and `last.json` unchanged. |
| Locator Android adapters (`service`), `LocationService` | Not affected: `PlayServicesActivityRecognition.start` already checks the permission itself and can be called again after returning `false` (it unregisters its receiver on failure). No new start action, extra, receiver or alarm. |
| Locator manifest, persistence, UI, network | Not affected: no new permission, file, screen or text; the notification keeps its id and «Rastreo activo». |
| Server, agent, panel | Not affected (`no-feature-path.md`). The agent still starts the service only when the locator is not running. |
| CI | Not affected. |

### Design notes

- No Android event tells the locator about a runtime grant, so the tracker polls the permission: at each order (free,
  already a `start()`), at each reading (TS-TRACKING-031) and every 5 min of the core scope's time
  (TS-TRACKING-029). The JVM cases drive the 5-min mark with virtual time, the only time boundary they fake.
- The check job lives on the core scope, so `stop()` and process death cancel it. It only exists with Play services
  and while not recognising; without the grant it wakes every 5 min, reads one permission and goes back to sleep.
- The grant never restarts tracking (TS-TRACKING-030): moving request, passive listener, last point and notification
  stay as they are; the next `STILL` follows TS-TRACKING-009 and the next other activity TS-TRACKING-011.
- Permission revoked while running stays out (UC-TRACKING-009 E2): Android kills the process and the restart begins
  not recognising, with a new check job.

### Compatibility and risk

- On the device the core scope is `Dispatchers.Main.immediate`, whose `delay` counts uptime: time in CPU deep sleep
  does not count. With the screen off and the device on a table the 5-min mark can come later than 5 min of wall
  time. The moving request (every 2 min) and passive readings wake the process and reach TS-TRACKING-031, and any
  order uses the grant at once. TC-196 checks the real behaviour after 10 min. If it fails on the reference device,
  the fix is a wall-clock wake-up on the Android side (for example an inexact `ELAPSED_REALTIME_WAKEUP` alarm that
  starts the service with an existing start action), which needs owner review because it adds a background wake-up;
  it is not part of this change.
- Battery: without the grant, one coroutine wake-up every 5 min while the service runs, only with Play services.
- Existing installs: no migration; after the update the next service start (or process restart) launches the check.

### Persistence and migrations

None. `recognising` and the check job are in memory; a new process starts not recognising and tries again at
`start()`.

### Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | `recognising`, `recognitionCheck`, `tryRecognition()`, `RECOGNITION_CHECK_MS`; `start()`, `stop()` and the reading handlers as in the state table. |
| `apps/locator/README.md` | "Continuous tracking": replace "Without it, tracking runs as always moving." by: without it tracking runs as always moving; when it is granted while the service already runs, it is used at the next order or at most 5 min later, without restarting anything. New checklist step 59 (TC-196). |

`LocationServiceCore`, `LocationService`, the adapters, the queue and the manifest do not change.

### Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`.

| File | Test cases | Level |
| --- | --- | --- |
| `tracking/LateGrantTest.kt` (new) | TC-188 – TC-195 | integration (JVM), `LocationServiceCore` through `TrackingHarness` |
| `tracking/TrackingHarness.kt` | — | Helpers only if needed: recognition `FakeActivityRecognition(available = true)` with `ACTIVITY_RECOGNITION` missing from `FakePermissionState`; granting = `permissions.granted += ACTIVITY_RECOGNITION`, with no start, command or callback |
| `tracking/StillTest.kt` | TC-146 | unchanged |
| `apps/locator/README.md` | TC-197 | review |
| — | TC-196 | manual device checklist (step 59) |
| — | TC-173 | the Gradle build command (now also TC-188 – TC-195) |

Notes for specific cases:

- "Late-grant start" uses `playServices = true`, the fake recognition available, and the permission state without
  `ACTIVITY_RECOGNITION`; the fake's `start` returns `true` once called, so the tracker must not call it before the
  grant (it does not: `tryRecognition()` checks the permission first).
- TC-188: the mark that uses the grant is T0+300000 (boot at T0); `STILL` at T0+360000 must find the tracker
  recognising. "Interval at most 300000 ms" is `intervalMs == 120_000`.
- TC-189 (c): the other start is a fix start; recognition is started by `tracker.start()` in `onFixStart`, before the
  one-shot ends.
- TC-190: "requests opened exactly 1" holds because `start()` on a started tracker opens nothing.
- TC-191: after the first order `recognising` is true, so later orders and marks call nothing; the fake's `report`
  reaches one listener.
- TC-194: `playServices = false`, recognition unavailable; no check job is launched and no `STILL` reaches the tracker.
- TC-195: twelve marks call `tryRecognition()`, each finds no permission; no request is opened or closed.
- The core scope is the harness's child of `backgroundScope`, so the never-ending check job of TC-195 does not keep
  `runTest` waiting.

### Refactoring

None.

### Manual follow-ups

1. Run checklist step 59 (TC-196) on the reference device before deployment; see "Compatibility and risk" for what
   a failure means.

## Manual follow-ups

1. Run the README checklist (TC-162 – TC-169 and the renamed #30 steps) on the reference device before deployment.
   This change adds always-on location collection: human review before merge (AGENTS.md, sensitive change).
2. The owner updates the «Atalaya activo» check of `agent/README.md` to «Rastreo activo» (issue comment, outside the
   factory).
3. #100: run TC-186 and TC-187 on the reference device before deployment (`no-feature-path.md`: the verify stage has
   no surface for it). Then the battery measurement of #89 can proceed.

# Technical specification: locator continuous tracking

Functional specification: `functional.md` (this folder). Origin: issue #83 (parent #79). Use cases:
`docs/use-cases/locator-tracking/` (UC-TRACKING-001 to UC-TRACKING-007). Test cases:
`docs/changes/2026-12-02-2220-issue-83-79-locator-rastreo-continuo-por-movimie/testcases.md` (TC-126 – TC-173, and the
#30 cases it redefines). Decisions: ADR 0005 (always on, never hidden), ADR 0006 (tracking has no switch). Amends
TS-FGSERVICE-003, TS-FGSERVICE-014 and TS-FGSERVICE-015 of `../locator-foreground-service/technical.md` and
TS-OFFQUEUE-004 of `../locator-offline-queue/technical.md`.

## Prerequisites

None missing. #82 (the agent grants `ACTIVITY_RECOGNITION`) is merged on `main` (PR #90). #30 (`LocationServiceCore`),
#27 (offline queue) and #31 (command fix) are on `main`.

No new dependency. `play-services-location` 21.3.0 is already an `implementation` dependency and contains both the
fused location client and the activity recognition client (`ActivityRecognition`, `ActivityTransitionRequest`,
`ActivityTransitionResult`). The platform part uses `android.location.LocationManager` and
`android.location.LocationRequest` (API 31). `androidx.core` (`ContextCompat.registerReceiver`) is already there.

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (new `tracking` package, plain Kotlin) | New `Tracker`: still / moving state, active request, stop point, passive listener, reading validation, 50 m rule, points handed to the queue. Seams `TrackingLocation` and `ActivityRecognition`. JVM-tested with fakes. |
| Locator domain (`foreground`) | `LocationServiceCore` owns a `Tracker`, starts it whenever the service runs with location and notifications, stops it when the service stops; idle text becomes «Rastreo activo». |
| Locator domain (`queue`) | `OfflineQueue.add(fix: Fix)` and `QueueSender.enqueue(fix: Fix)`: a fix without sample enters the queue and triggers an attempt. Sending, retries and discard rules are unchanged. |
| Locator Android adapters (`service`) | New `AndroidTrackingLocation` (fused client for balanced requests, `LocationManager` for network and passive) and `PlayServicesActivityRecognition` (activity transitions through a dynamically registered receiver). `LocationService` wires them. |
| Locator manifest | Adds `android.permission.ACTIVITY_RECOGNITION`. Nothing else. |
| Locator persistence | Not affected: points use the existing `queue/` files; `last.json` is not touched by tracking. No migration. The last stored point (for the 50 m rule) lives in memory only. |
| Locator UI | Not affected: no new screen or action; the status screen already counts queued elements. Only the notification text changes. |
| Locator network | Not affected: points are ordinary fixes of the batch contract of #13. |
| Server, agent | Not affected (issue `[#79]` locator part; server contract unchanged; the agent's grant is #82). `agent/README.md` («Atalaya activo» check) is updated by the owner outside this change. |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-TRACKING-001 | FR-TRACKING-001 | `Tracker` has `start()` and `stop()` only; neither `LocationServiceCore`, `LocationService`, `StatusScreen` nor any intent action, extra or command calls `stop()` except the core's own stop path (service stopping for missing permissions, ADR 0005). A fix start (any action or extras, `REQUEST_LOCATION`) never calls `stop()`, and `start()` on a started tracker does nothing, so no request is closed or reopened (TC-129). |
| TS-TRACKING-002 | FR-TRACKING-002, FR-TRACKING-003 | The core calls `tracker.start()` each time it leaves `STOPPED` or ends a one-shot with `canRunIdle(permissions)` true (location and notifications): boot, restart (`null` intent), fix start, command fix. Without `canRunIdle` the tracker is never started, so the tracking provider records no request and no passive listener (TC-128). Every `surface.stop()` path calls `tracker.stop()` first. |
| TS-TRACKING-003 | FR-TRACKING-002, FR-TRACKING-004 | `start()` enters `MOVING` (no activity data counts as moving), opens the moving request and the passive listener, and then starts recognition (TS-TRACKING-008). |
| TS-TRACKING-004 | FR-TRACKING-004, FR-TRACKING-005, FR-TRACKING-006 | Moving request: `ActiveRequest(kind, intervalMs = MOVING_INTERVAL_MS = 120_000, minDistanceM = MIN_DISTANCE_M = 50.0)`, `kind = BALANCED` when `playServices`, else `NETWORK`. There is no high-accuracy kind in `RequestKind`; tracking cannot ask for one. |
| TS-TRACKING-005 | FR-TRACKING-005, FR-TRACKING-011, FR-TRACKING-012 | A moving or passive reading is stored as a point when it is valid (TS-TRACKING-006) and there is no last point or `distanceM(last, reading) >= 50.0`. Otherwise it is dropped. `last` is the last point stored by any path (moving, passive, stop) in this process; a one-shot fix never sets it. |
| TS-TRACKING-006 | FR-TRACKING-012 | Valid reading: `prov` in `{gps, fused, network}`; `lat`, `lon`, `acc` finite; `lat` in [-90, 90]; `lon` in [-180, 180]; `acc >= 0`. The adapters keep Android's provider string as is (no mapping to `fused`), and a location without accuracy gets `acc = -1.0`, so both are rejected here. |
| TS-TRACKING-007 | FR-TRACKING-005 | `distanceM` is the haversine distance with Earth radius 6 371 008.8 m (plain Kotlin, no `android.location.Location`). The `Pk` grid of the test cases gives 55.6 m per step and `NEAR0`/`FAR1` 44.5 m. |
| TS-TRACKING-008 | FR-TRACKING-009, FR-TRACKING-010 | Recognition is started only when `playServices` and `permissions.isGranted(ACTIVITY_RECOGNITION)` at `start()`; `recognition.start(listener)` returning `false` also means unavailable. Without recognition no activity reaches the tracker, so it stays `MOVING` for the whole run. A later grant takes effect at the next `start()` from `STOPPED` (next service start or process). |
| TS-TRACKING-009 | FR-TRACKING-007, FR-TRACKING-008 | `STILL` while `MOVING`: close the moving request; open the stop request `ActiveRequest(kind, intervalMs = STOP_INTERVAL_MS = 1_000, minDistanceM = 0.0)`; launch a `delay(STOP_TIMEOUT_MS = 30_000)` job on the core scope; state `STOPPING`. The first valid reading of the stop request is stored as a point whatever its distance, then the request is closed and the timeout cancelled; state `STILL`. When the timeout fires first, the request is closed with no point; state `STILL`. In `STILL` no active request is open; the passive listener stays. |
| TS-TRACKING-010 | FR-TRACKING-007 | `STILL` while `STOPPING` or `STILL` does nothing (one stop point per stop, TC-142). Readings delivered to a closed subscription are ignored (each subscription's callback checks that it is still the current one), so a late stop reading is never stored (TC-140). |
| TS-TRACKING-011 | FR-TRACKING-009 | Any other activity while `STOPPING` (cancel timeout, close the stop request, no stop point) or `STILL`: open the moving request; state `MOVING`. Any other activity while `MOVING` does nothing. |
| TS-TRACKING-012 | FR-TRACKING-011, FR-TRACKING-008 | The passive listener is opened at `start()` and closed only at `stop()`; it is not an `ActiveRequest`. Passive readings follow TS-TRACKING-005 in every state. Our own active readings that Android also delivers passively are 0 m from the stored point and are dropped by the same rule. |
| TS-TRACKING-013 | FR-TRACKING-013, FR-TRACKING-014 | A stored point is `reading.toFix()` (`ts` = reading time) handed to `onPoint(fix)`; `LocationService` passes `QueueSender::enqueue(Fix)`. `OfflineQueue.add(fix)` stores one `QueuedFix` with a new UUID id and no sample, then applies the age and size drops of `add(report)` (the new fix is never dropped for size). `QueueSender.enqueue(fix)` adds it, ensures the device id exists and triggers an attempt, as `enqueue(report)`. |
| TS-TRACKING-014 | FR-TRACKING-015 | Nothing new: without network or address the attempt does nothing; the network return triggers; the queue's order, persistence and id reuse apply to points as to any fix. |
| TS-TRACKING-015 | FR-TRACKING-016, FR-TRACKING-017 | `OneShot` is unchanged and still writes `last.json` and calls `onReport`. `Tracker` has no access to `LastFixCache` or `OneShot`; its points go only to `onPoint`. The one-shot source and the tracking provider are separate seams. |
| TS-TRACKING-016 | FR-TRACKING-018 | No locator code logs (no `android.util.Log`, `println`, `printStackTrace`) a `Reading`, `Fix`, `QueuedFix` or batch, nor an exception message that could carry one. The tracking classes and adapters log nothing. |
| TS-TRACKING-017 | FR-TRACKING-019 | `AndroidManifest.xml` adds `<uses-permission android:name="android.permission.ACTIVITY_RECOGNITION" />`. The manifest checker's allowed list becomes ten. `play-services-location` merges no `uses-permission` (the merged manifest of #30 already passes with nine), and the Play services `com.google.android.gms.permission.ACTIVITY_RECOGNITION` is not declared (it is only needed below API 29). |
| TS-TRACKING-018 | FR-TRACKING-024 | `LocationServiceCore.IDLE_TEXT = "Rastreo activo"`; `BUSY_TEXT` unchanged. The core shows `IDLE_TEXT` at rest whatever the tracker's state; the tracker never touches the surface. `LocationService.satisfyForegroundContract` keeps using `IDLE_TEXT`. |
| TS-TRACKING-019 | FR-TRACKING-020, FR-TRACKING-021 | `Tracker`, `TrackingLocation`, `ActivityRecognition`, `ActiveRequest`, `Activity` and the core have no `android.*` in their signatures. Timeouts use `delay` on the injected scope; tests run under `runTest` with `VirtualClock`. Test coordinates are the fake grid of the test cases. |
| TS-TRACKING-020 | FR-TRACKING-022, FR-TRACKING-023 | `apps/locator/README.md`: new "Continuous tracking" section, renamed idle text, permission list and commands, checklist steps (section `apps/locator/README.md` below). |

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
    }
}

// Points.kt
internal fun Reading.isValidPoint(): Boolean
internal fun distanceM(aLat: Double, aLon: Double, bLat: Double, bLon: Double): Double
```

`Reading` and `Fix` are the existing types of `location/`; `PermissionState` is the one of `status/`.

#### State and transitions

State: `OFF` (initial), `MOVING`, `STOPPING`, `STILL`; `active: Subscription?`, `passive: Subscription?`,
`stopTimeout: Job?`, `last: Fix?`. `moving()` = `location.request(ActiveRequest(kind, 120_000, 50.0), ::onMovingReading)`.

| Event | State | Effect |
| --- | --- | --- |
| `start()` | `OFF` | `MOVING`; `active = moving()`; `passive = location.listenPassive(::onFarReading)`; if recognition allowed (TS-TRACKING-008) `recognition.start(::onActivity)`. |
| `start()` | other | nothing. |
| `stop()` | any | `recognition.stop()`; cancel `stopTimeout`; close `active` and `passive`; `OFF`. `last` is kept. |
| activity `STILL` | `MOVING` | close `active`; `active = location.request(ActiveRequest(kind, 1_000, 0.0), ::onStopReading)`; `stopTimeout = scope.launch { delay(30_000); settle() }`; `STOPPING`. |
| activity `STILL` | `STOPPING`, `STILL`, `OFF` | nothing. |
| other activity | `STOPPING` | cancel `stopTimeout`; close `active`; `active = moving()`; `MOVING`. |
| other activity | `STILL` | `active = moving()`; `MOVING`. |
| other activity | `MOVING`, `OFF` | nothing. |
| moving reading | `MOVING`, from the current `active` | store if valid and ≥ 50 m from `last` (or no `last`). |
| stop reading | `STOPPING`, from the current `active` | if valid: store (no distance rule); `settle()`. Invalid: keep waiting. |
| passive reading | not `OFF` | store if valid and ≥ 50 m from `last` (or no `last`). |

`settle()`: cancel `stopTimeout`, close `active`, `active = null`, `STILL`. "Store" = `last = reading.toFix()`;
`onPoint(last)`. Each subscription callback first checks that its subscription is still the current one (`active` /
`passive`), so readings after `close()` are ignored whatever the provider does.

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
  - `BALANCED` (only built when `playServices`): `fused.requestLocationUpdates(
    com.google.android.gms.location.LocationRequest.Builder(Priority.PRIORITY_BALANCED_POWER_ACCURACY, r.intervalMs)
    .setMinUpdateDistanceMeters(r.minDistanceM.toFloat()).build(), context.mainExecutor, listener)`; close →
    `fused.removeLocationUpdates(listener)`. No `setMaxUpdateDelayMillis`, so readings are not batched (≤ 1 min).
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
  EXIT `STILL` → `UNKNOWN`. Delivered on the main thread.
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

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Reading with provider `passive`, empty or unknown | Not stored. |
| Reading with `lat`/`lon` out of range, NaN, or `acc` negative or missing | Not stored. |
| Moving or passive reading under 50 m from the last point | Not stored. |
| No stop reading within 30 s | No stop point; request closed; `STILL`. |
| Recognition without permission, without Play services or failing to register | Always `MOVING`. |
| Location permission revoked while running | Adapters catch `SecurityException`; requests deliver nothing. The core stops the service at the next one-shot end or start that finds `canRunIdle` false (TS-FGSERVICE-012), which stops the tracker. |
| Queue write fails | The point is lost (same as a report, TS-OFFQUEUE-006); tracking goes on. |
| Server `503`/cut/`400` | Queue rules unchanged (retry with the same id; `400` drops the batch). |

## Persistence

- Points: `queue/<seq>-f.json` as any fix; no sample file. Age (24 h) and size (5000) limits apply.
- `last.json`: unchanged by tracking.
- Tracker state and `last` are in memory; after a process restart tracking begins in `MOVING` with no last point, so
  the first valid reading is stored. No migration, no data at risk.

## Concurrency

- On the device the core's scope is `Dispatchers.Main.immediate`; the adapters deliver readings and activities on
  the main executor / main thread, so the tracker has no lock. `onPoint` does the small blocking queue write on the
  main thread, as `onReport` already does.
- The stop timeout is a coroutine on the core scope; cancelling the scope (process death) cancels it.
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

## Refactoring

- **Reason**: tracking points are fixes without a sample; the queue only accepted a `Report` (always with a sample).
- **Scope**: `OfflineQueue.add` splits into `add(report)` and `add(fix)` sharing the drop logic; `QueueSender` gains the
  matching `enqueue`. No change to batches, ids or files.
- **Risk**: low; the queue tests of #27 keep covering `add(report)`.

## Manual follow-ups

1. Run the README checklist (TC-162 – TC-169 and the renamed #30 steps) on the reference device before deployment.
   This change adds always-on location collection: human review before merge (AGENTS.md, sensitive change).
2. The owner updates the «Atalaya activo» check of `agent/README.md` to «Rastreo activo» (issue comment, outside the
   factory).

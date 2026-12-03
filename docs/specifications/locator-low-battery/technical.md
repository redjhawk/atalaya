# Technical specification: locator reduced tracking on low battery

Functional specification: `functional.md` (this folder). Origin: issue #85 (parent #79). Use cases:
`docs/use-cases/locator-low-battery/` (UC-LOWBATT-001 to UC-LOWBATT-006). Test cases:
`docs/changes/2026-12-03-1111-issue-85-79-locator-rastreo-reducido-con-bateria/testcases.md` (TC-213 – TC-250).
Decision: ADR 0006 (tracking has no switch; reduced tracking is decided by the battery alone). Builds on
`../locator-tracking/technical.md` (#83, #100) and `../locator-hybrid-accuracy/technical.md` (#84) and amends
TS-TRACKING-018, TS-TRACKING-022, TS-TRACKING-025 and TS-HYBRID-002 (see "Amended technical requirements").
Issue #86 amends TS-LOWBATT-003: a mode change also reports the tracking state (`../tracking-status/technical.md`,
TS-TRKSTATUS-012).

## Prerequisites

None missing. #83 and #100 (`Tracker`, `TrackingLocation`, no-movement timer, `toFusedRequest()`) and #84 (hybrid
accuracy) are merged on `main` (PR #97, PR #101, PR #103).

No new dependency. `Intent.ACTION_BATTERY_CHANGED` and its `BatteryManager` extras are platform API 1;
`LocationRequest.Builder.setMinUpdateIntervalMillis` exists in `play-services-location` 21.3.0 and in the platform
`LocationRequest.Builder` (API 31). No new permission: the battery broadcast needs none (FR-TRACKING-019 unchanged).

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (`tracking`) | New `BatteryMonitor` seam and the pure mode rule `reducedAfter()`. `Tracker` gains a reduced flag set through `setReduced()`: it picks the moving request (normal or reduced), skips hybrid accuracy and uses the 30 min no-movement count while reduced. `ActiveRequest` gains `minIntervalMs`. |
| Locator foreground core (`foreground`) | `LocationServiceCore` takes a `BatteryMonitor`, owns the mode, starts the monitor when the service starts running and stops it with the service, passes the mode to the tracker and picks the idle text by mode. |
| Locator Android adapters (`service`, `LocationService`) | New `AndroidBatteryMonitor` (dynamic receiver for `ACTION_BATTERY_CHANGED`). `AndroidTrackingLocation` and `toFusedRequest()` apply `minIntervalMs`. `LocationService` builds the monitor, passes it to the core and stops it in `onDestroy()`. |
| Locator queue, persistence | Not affected: reduced points are ordinary fixes sent at once (FR-LOWBATT-012); the mode is in memory. No migration. |
| Locator UI | Not affected beyond the notification text: the status screen shows no mode (functional Exclusiones). |
| Locator manifest | Not affected: the receiver is registered at run time, no permission is added; the checker's list stays at ten. |
| Locator network and command channel | Not affected: the batch contract is unchanged; the channel still ignores unknown command types (`else -> false`). |
| Server, panel, agent | Not affected: the issue is the locator part of #79; the panel draws the fewer points as before. |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-LOWBATT-001 | FR-LOWBATT-001, FR-LOWBATT-002, FR-LOWBATT-003, FR-LOWBATT-006 | Pure rule `reducedAfter(reduced: Boolean, battery: Battery?): Boolean`: `battery == null` or `battery.charging` → `false`; `level < ENTER_BELOW_PCT = 15` → `true`; `level >= EXIT_AT_PCT = 20` → `false`; otherwise `reduced` (the gap keeps the mode). `Battery` is the existing `location.Battery(level, charging)`. |
| TS-LOWBATT-002 | FR-LOWBATT-004, FR-LOWBATT-006 | `LocationServiceCore` holds `reduced: Boolean = false` and `watchingBattery: Boolean = false`. `watchBattery()` (idempotent) runs when the service starts running, in `onBootOrRestart()` before `foreground()` and in `onFixStart()` after the `POST_NOTIFICATIONS` check and before `foreground()`: `reduced = reducedAfter(false, current)` where `current = battery.start(::onBattery)`, or `null` when `start` throws a `RuntimeException`; then `tracker.setReduced(reduced)`. So the first notification and the first tracking request already follow the mode, and a start in the 15–19 % gap starts normal. |
| TS-LOWBATT-003 | FR-LOWBATT-005, FR-LOWBATT-017 | `onBattery(battery: Battery?)`: ignored when `state == STOPPED`; `next = reducedAfter(reduced, battery)`; when `next != reduced`: `reduced = next`, `tracker.setReduced(next)` and, when `state == IDLE`, `surface.show(notification())`. A report that does not change the mode does nothing. The change is applied in the callback, with no location reading and no delay. |
| TS-LOWBATT-004 | FR-LOWBATT-016, FR-LOWBATT-017, FR-LOWBATT-018 | `notification()` text: `BUSY_TEXT` while `BUSY`; otherwise `REDUCED_TEXT = "Rastreo reducido: batería baja"` when `reduced`, else `IDLE_TEXT`. Same id, channel and builder, so it stays one silent notification; `onDismissed()` and `ended()` already show `notification()`, so a dismissal and the end of a one-shot show the current mode's text. A battery change during `BUSY` changes the request but not the text. |
| TS-LOWBATT-005 | FR-LOWBATT-004 | `stop()` of the core also calls `battery.stop()`, sets `watchingBattery = false` and `reduced = false`. The mode is never stored: a new process starts from `false` (TC-221). |
| TS-LOWBATT-006 | FR-LOWBATT-007 | No intent action, extra, command type, setting, notification action or status-screen control reads or writes the mode; `LocationServiceCore` has no public member that sets it; only `onBattery` and `watchBattery` call `tracker.setReduced()`. |
| TS-LOWBATT-007 | FR-LOWBATT-008 | `ActiveRequest` gains `minIntervalMs: Long? = null` (null = the provider's default, as today). Reduced moving request: `ActiveRequest(kind, REDUCED_INTERVAL_MS = 900_000, MIN_DISTANCE_M = 50.0, minIntervalMs = 900_000)` with the base `kind` (`BALANCED` / `NETWORK`). `toFusedRequest()` calls `setMinUpdateIntervalMillis(it)` when `minIntervalMs` is set and keeps `setWaitForAccurateLocation(false)`; the platform request calls `setMinUpdateIntervalMillis(it)` likewise. |
| TS-LOWBATT-008 | FR-LOWBATT-008, FR-LOWBATT-010 | `Tracker.setReduced(on: Boolean)`: no-op when `on == reduced`; otherwise `reduced = on` and, only in `MOVING`, `active?.close()`, `openMoving()`, `armNoMovement()`. `openMoving()` opens the reduced request when `reduced`, else the normal balanced request of TS-HYBRID-001; it always sets `high = false`, `goodInRow = 0`. So high → reduced and reduced → balanced close the previous request first (single `active` field, TS-HYBRID-007), and normal always comes back balanced. In `OFF` only the flag changes, so `start()` then opens the right request. |
| TS-LOWBATT-009 | FR-LOWBATT-009 | `onMovingReading` returns after `onFarReading` when `reduced`: the accuracy rule never runs, `highKind` is never opened, a valid reading with any `acc` is stored as today. |
| TS-LOWBATT-010 | FR-LOWBATT-011, FR-LOWBATT-012 | Unchanged path: readings of the reduced request go through `onFarReading` → `store()` → `onPoint` → `QueueSender.enqueue`, which sends at once with network and keeps the offline queue rules otherwise. |
| TS-LOWBATT-011 | FR-LOWBATT-013, FR-LOWBATT-014 | `setReduced()` in `STOPPING` or `STILL` opens nothing; `resume()` (activity or far passive reading) calls `openMoving()`, which opens the current mode's request. `startStopping()` keeps the base `kind`, `STOP_INTERVAL_MS` and the 30 s timeout in both modes. |
| TS-LOWBATT-012 | FR-LOWBATT-015 | `armNoMovement()` delays `REDUCED_NO_MOVEMENT_MS = 1_800_000` when `reduced`, else `NO_MOVEMENT_MS`; still only with recognition. `setReduced()` in `MOVING` re-arms it (the count restarts on a mode change). In reduced tracking every point stored in `MOVING` re-arms it, the first point of the process included; in normal tracking TS-TRACKING-022 is unchanged (the first point does not). Reason: the first-point exception exists for the 10 min 30 s bound after a start (FR-TRACKING-025); in reduced tracking the bound is "30 min after the last stored point or the switch" (TC-223, TC-226, TC-232, TC-233). |
| TS-LOWBATT-013 | FR-LOWBATT-018 | `onFixStart()`, `OneShot` and `ended()` are unchanged apart from TS-LOWBATT-002 and -004: the one-shot uses the high-accuracy `LocationSource`, its time limit, report and cache in both modes, and never calls `setReduced()`. |
| TS-LOWBATT-014 | FR-LOWBATT-019 | Nothing is logged on a mode change: `Tracker`, `LocationServiceCore` and `AndroidBatteryMonitor` log nothing (TS-TRACKING-016). |
| TS-LOWBATT-015 | FR-LOWBATT-005, FR-LOWBATT-006 | `AndroidBatteryMonitor.start(onChange)` registers a `BroadcastReceiver` for `Intent.ACTION_BATTERY_CHANGED` on the main thread and returns the battery of the sticky intent that `registerReceiver` returns; each broadcast calls `onChange`. Parsing is the pure `batteryOf(level, scale, plugged): Battery?`: `level < 0` or `scale <= 0` → `null`; level = `level * 100 / scale`; `charging = plugged != 0` (charger, USB or wireless, full or not). A missing intent or a thrown exception gives `null`. `stop()` unregisters (ignoring `IllegalArgumentException`) and is harmless twice. |
| TS-LOWBATT-016 | FR-LOWBATT-020, FR-LOWBATT-021 | JVM tests through `TrackingHarness` with a `FakeBatteryMonitor`, `FakeTrackingLocation`, `FakeActivityRecognition` and virtual time; readings on the fake `Pk`, `NEARk`, `Lk` grids. No `android.*` type in `BatteryMonitor`, `reducedAfter`, `Tracker` or `LocationServiceCore` signatures. |
| TS-LOWBATT-017 | FR-LOWBATT-022, FR-LOWBATT-023 | `apps/locator/README.md`: "Location service" and "Continuous tracking" describe reduced tracking and amend the "always «Rastreo activo»" wording; the manual checklist adds the steps of TC-247 – TC-250. |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `tracking/LowBattery.kt` (new)

```kotlin
/** Battery level and charging as Android reports them; `null` is "unreadable". Callbacks on the main thread. */
interface BatteryMonitor {
    /** Starts reporting every battery change to [onChange]; returns the current battery, or null when unreadable. */
    fun start(onChange: (Battery?) -> Unit): Battery?

    fun stop()
}

const val ENTER_BELOW_PCT = 15
const val EXIT_AT_PCT = 20

/** Reduced tracking after [battery]: below 15 % and not charging enters; charging or 20 % or more leaves. */
fun reducedAfter(reduced: Boolean, battery: Battery?): Boolean = when {
    battery == null || battery.charging -> false
    battery.level < ENTER_BELOW_PCT -> true
    battery.level >= EXIT_AT_PCT -> false
    else -> reduced
}
```

### `tracking/TrackingLocation.kt`

```kotlin
/** An active location request: never the passive one. [minIntervalMs] null leaves the provider's default. */
data class ActiveRequest(
    val kind: RequestKind,
    val intervalMs: Long,
    val minDistanceM: Double,
    val minIntervalMs: Long? = null,
)
```

### `tracking/Tracker.kt`

New state `reduced: Boolean = false`; new companion constants `REDUCED_INTERVAL_MS = 900_000L`,
`REDUCED_NO_MOVEMENT_MS = 1_800_000L`.

| Event | State | Effect |
| --- | --- | --- |
| `setReduced(on)`, same value | any | nothing |
| `setReduced(on)` | `OFF`, `STOPPING`, `STILL` | `reduced = on` only |
| `setReduced(on)` | `MOVING` | `reduced = on`; close `active`; `openMoving()`; `armNoMovement()` |
| `start()`, `resume()` | — | as today; `openMoving()` opens the current mode's request |
| moving reading | `MOVING`, reduced | `onFarReading` only (no accuracy rule) |
| far reading stored | `MOVING` | re-arm when `prev != null` or `reduced` |
| `STILL`, no-movement timer | `MOVING` | `startStopping()` as today (base `kind`, both modes) |
| `stop()` | any | as today; plus `reduced = false` |

Sketch:

```kotlin
fun setReduced(on: Boolean) {
    if (on == reduced) return
    reduced = on
    if (state != State.MOVING) return
    active?.close()
    openMoving()
    armNoMovement()
}

private fun openMoving() {
    if (reduced) {
        val request = ActiveRequest(kind, REDUCED_INTERVAL_MS, MIN_DISTANCE_M, REDUCED_INTERVAL_MS)
        active = subscribe({ location.request(request, it) }, { active }, ::onMovingReading)
    } else {
        openMovingRequest(kind)
    }
    high = false
    goodInRow = 0
}
```

`onMovingReading`: `if (reduced || state != State.MOVING || !reading.isValidPoint()) return` after `onFarReading`.
`armNoMovement`: `delay(if (reduced) REDUCED_NO_MOVEMENT_MS else NO_MOVEMENT_MS)`. `onFarReading`:
`State.MOVING -> if (prev != null || reduced) armNoMovement()`. The class doc comment names reduced tracking.

### `foreground/LocationServiceCore.kt`

- Constructor: new parameter `battery: BatteryMonitor` after `playServices`, before `onReport`.
- New state `reduced`, `watchingBattery`; new `watchBattery()`, `onBattery()` (TS-LOWBATT-002, -003); `stop()`
  per TS-LOWBATT-005; `notification()` per TS-LOWBATT-004.
- New constant `REDUCED_TEXT = "Rastreo reducido: batería baja"`.

```kotlin
private fun watchBattery() {
    if (watchingBattery) return
    watchingBattery = true
    val current = try { battery.start(::onBattery) } catch (e: RuntimeException) { null }
    reduced = reducedAfter(false, current)
    tracker.setReduced(reduced)
}

private fun onBattery(now: Battery?) {
    if (state == State.STOPPED) return
    val next = reducedAfter(reduced, now)
    if (next == reduced) return
    reduced = next
    tracker.setReduced(next)
    if (state == State.IDLE) surface.show(notification())
}
```

`onBootOrRestart()`: in the `canRunIdle` branch, `watchBattery()` before `state = IDLE; foreground()`.
`onFixStart()`: `watchBattery()` after the `POST_NOTIFICATIONS` check, before `foreground()`. A fix start without
location runs the one-shot and then `stop()`, which stops the monitor.

### `service/AndroidBatteryMonitor.kt` (new)

`class AndroidBatteryMonitor(private val context: Context) : BatteryMonitor` per TS-LOWBATT-015, with the top-level
`internal fun batteryOf(level: Int, scale: Int, plugged: Int): Battery?` and an `Intent.toBattery()` that reads
`BatteryManager.EXTRA_LEVEL`, `EXTRA_SCALE` (default -1) and `EXTRA_PLUGGED` (default 0). `registerReceiver(receiver,
filter)` without flags: `ACTION_BATTERY_CHANGED` is a protected system broadcast, exempt from the exported flag on
Android 14. `start()` calls `stop()` first so a second start never leaves two receivers.

### `service/AndroidTrackingLocation.kt`

`toFusedRequest()` and the platform builder add `minIntervalMs?.let { setMinUpdateIntervalMillis(it) }`. The rest is
unchanged; `BALANCED` stays `PRIORITY_BALANCED_POWER_ACCURACY`, `NETWORK` stays `NETWORK_PROVIDER` with
`QUALITY_BALANCED_POWER_ACCURACY`.

### `LocationService.kt`

Builds `AndroidBatteryMonitor(this)` in `onCreate()`, keeps it in a field, passes it to the core and calls its
`stop()` in `onDestroy()` before `scope.cancel()`, so the receiver never outlives the service.

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Battery unreadable at start (no sticky intent, `level`/`scale` invalid, `start` throws) | Normal tracking; the monitor keeps reporting if it registered. |
| Battery becomes unreadable mid-run (`onChange(null)`) | Back to normal tracking; the service keeps running (TC-222). |
| Same mode reported again (any level change inside a mode) | Nothing: no request change, no notification update. |
| Battery change while `BUSY` | Request changes at once; text stays `BUSY_TEXT`, then `ended()` shows the mode's text. |
| Battery change while `STOPPED` (late broadcast) | Ignored. |
| Reduced reading with `acc` > 100 m | Stored; no high request. |
| Platform without GPS or Play services | Reduced kind `NETWORK`; `GPS` never opened in reduced tracking. |

## Persistence

Not affected. `reduced` lives in the core and the tracker; a process restart re-evaluates from normal (TC-221). No
migration, no data at risk.

## Concurrency

Single-threaded as before: the battery receiver runs on the main thread, as do the core scope, location callbacks,
activity callbacks and timers, so `onBattery` cannot interleave with a reading, `startStopping()` or a timer. The
subscription check (`current() === sub`) drops readings of a request closed by `setReduced()`. In the tests the fake
calls `onChange` synchronously and the harness runs `runCurrent()` after it.

## Compatibility

- minSdk 31: every API used exists on API 31; reference device Android 14.
- `ACTION_BATTERY_CHANGED` is also sent on voltage and temperature changes; `onBattery` is O(1) and acts only on a mode
  change.
- Existing installs pick up reduced tracking at the next service start; nothing is stored.
- `dumpsys battery set level`/`unplug`/`reset` send `ACTION_BATTERY_CHANGED`, which drives the manual checklist.
- Existing JVM cases run at the fake's default `B(80, unplugged)`: normal tracking, texts, kinds and the 10 min
  timeout unchanged; `ActiveRequest(kind, interval, distance)` keeps compiling (default `minIntervalMs`).

## Amended technical requirements

- **TS-TRACKING-018** (`../locator-tracking/technical.md`): at rest the core shows `IDLE_TEXT` in normal tracking and
  `REDUCED_TEXT` in reduced tracking (TS-LOWBATT-004). `satisfyForegroundContract` keeps `IDLE_TEXT`.
- **TS-TRACKING-022**: in reduced tracking the first stored point also re-arms the count (TS-LOWBATT-012).
- **TS-TRACKING-025**: `toFusedRequest()` also applies `minIntervalMs` when set (TS-LOWBATT-007).
- **TS-HYBRID-002** (`../locator-hybrid-accuracy/technical.md`): the accuracy rule runs only in normal tracking
  (TS-LOWBATT-009). Manual follow-up 3 of that file is done by this change.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/LowBattery.kt` (new) | `BatteryMonitor`, thresholds, `reducedAfter()`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingLocation.kt` | `ActiveRequest.minIntervalMs`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | `reduced`, `setReduced()`, reduced request in `openMoving()`, accuracy rule skipped, 30 min count, re-arm rule, constants, doc comment. |
| `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt` | `battery` parameter, mode, `watchBattery()`, `onBattery()`, `REDUCED_TEXT`, `notification()`, `stop()`. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidBatteryMonitor.kt` (new) | Receiver adapter and `batteryOf()`. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidTrackingLocation.kt` | `minIntervalMs` in the fused and platform requests. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` | Build, pass and stop the battery monitor. |
| `apps/locator/README.md` | Reduced tracking in "Location service" and "Continuous tracking"; checklist steps TC-247 – TC-250. |
| `docs/specifications/locator-tracking/technical.md`, `docs/specifications/locator-hybrid-accuracy/technical.md` | Header notes pointing here (done by this stage). |

`AndroidManifest.xml`, `StatusActivity`, the status screen, `CommandChannel`, `OneShot`, the queue and the Gradle files
do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, virtual time, `TemporaryFolder`,
`MockWebServer`, through `TrackingHarness` unless said otherwise.

| File | Test cases | Level |
| --- | --- | --- |
| `tracking/LowBatteryModeTest.kt` (new) | TC-213, TC-214, TC-216, TC-217, TC-218, TC-219, TC-222 | integration (JVM) |
| `tracking/LowBatteryStartTest.kt` (new) | TC-220, TC-221 | same |
| `tracking/LowBatteryMovingTest.kt` (new) | TC-223 – TC-227 | same |
| `tracking/LowBatteryStillTest.kt` (new) | TC-228 – TC-234 | same |
| `tracking/LowBatteryNotificationTest.kt` (new) | TC-235 – TC-239 | same |
| `service/FusedRequestMappingTest.kt` | TC-215 (added); TC-184, TC-205 stay | unit (JVM), real Play services classes |
| `tracking/LogPrivacyTest.kt` | TC-241 (added); TC-158, TC-206 stay | integration (JVM), `System.out`/`System.err` captured |
| `ManifestTest.kt` | TC-242 (TC-159, TC-160 unchanged) | integration (JVM) |
| `Fakes.kt` | — | `FakeBatteryMonitor(var current: Battery? = Battery(80, false), val throws: Boolean = false)`: `start` keeps the callback and returns `current` (or throws); `report(b: Battery?)` sets `current` and calls the callback while started; `stop()` drops it. Manual-case note for #85: TC-247 – TC-250 manual, TC-240, TC-244 – TC-246 review, TC-243 the build. |
| `tracking/TrackingHarness.kt` | — | a `battery: FakeBatteryMonitor` (default `B(80, unplugged)`, kept across `restartInNewProcess()` and settable before it) passed to the core; `battery(level, charging)` and `unreadableBattery()` report and `runCurrent()`; `reducedMoving()` builds R; `ActiveRequest.isReduced(kind = BALANCED)` = kind, `intervalMs == 900_000`, `minIntervalMs == 900_000`, `minDistanceM == 50.0`; `isStop()` for the stop request. |
| `foreground/ServiceHarness.kt` | — | passes a `FakeBatteryMonitor()` at `B(80, unplugged)` to the core. |
| `apps/locator/README.md` | TC-245, TC-246 | review |
| — | TC-240, TC-244 | review of manifest, service, notification builder, status screen and test sources |
| — | TC-243 | the Gradle build command |
| — | TC-247 – TC-250 | manual device checklist |

Notes:

- TC-213: "not waiting for an accurate location" is checked by mapping the recorded request with the `internal`
  `toFusedRequest()` (`isWaitForAccurateLocation` false); "never two open" by `FakeTrackingLocation.maxActiveOpen <= 1`.
- TC-215: `ActiveRequest(BALANCED, 900_000, 50.0, 900_000).toFusedRequest()` → `priority` 102, `intervalMillis`
  900000, `minUpdateIntervalMillis` 900000, `minUpdateDistanceMeters` 50.0, `isWaitForAccurateLocation` false.
- TC-217: with recognition and no readings, FR-LOWBATT-015 and FR-TRACKING-025 would make the device still at the
  30 min (reduced) or 10 min (normal) timeout, and the case assumes it keeps moving. The test keeps it moving by
  delivering an active reading at a new far `Pk` every 5 min of the run (55.6 m apart, `acc` 25), never at the same
  instant as a timeout; its checks (request and text after each report) are unchanged.
- TC-239 run 1: schedule the events from T0+60000 so the last one-shot ends before T0+600000, the normal no-movement
  timeout. The unknown `SET_TRACKING_MODE` message: `CommandChannel` answers unknown types without calling its
  executor, the only path from the channel to the core; check it as in `commands/CommandChannelTest.kt` with an
  executor that counts calls (zero), plus the harness state unchanged.
- TC-220: one harness per start kind and battery value; `B(unreadable)` covered both by `current = null` and by a fake
  that throws in `start`.
- TC-221: set `B(17, unplugged)` on the fake before `restartInNewProcess()`.
- TC-223, TC-226, TC-232, TC-233: the reduced count re-arms on the first stored point (TS-LOWBATT-012), which is what
  keeps the reduced request open at the times these cases give.
- TC-225: points are sent at once, so "received by reading time + 900000" holds with `ScriptedServer` request times.

## Refactoring

None beyond the feature: `openMoving()` chooses the request by mode. Risk low: existing cases run in normal mode and
cover the unchanged path.

## Manual follow-ups

1. Run TC-247 – TC-250 on the reference device before deployment (`no-feature-path.md`: the verify stage has no
   surface for it).
2. Tuning the thresholds or the interval after the battery measurement (#89) is out of scope; the constants are in
   `LowBattery.kt` and the `Tracker` companion.

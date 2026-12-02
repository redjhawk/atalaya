# Technical specification: locator one-shot fix

Functional specification: `functional.md` (this folder). Origin: issue #26 (parent #1). Use cases:
`docs/use-cases/locator-one-shot/` (UC-ONESHOT-001 to UC-ONESHOT-005). Test cases:
`docs/changes/2026-12-01-0003-issue-26-1-locator-fix-one-shot-con-tiempo-limit/testcases.md` (TC-013 to TC-016
redefined, TC-025 to TC-060). FR-LOCSTATUS-012 changes with this issue: see `../locator-status-screen/technical.md`.

## Prerequisites

None missing. #25 (status screen, `location` package, JVM test setup) is merged on `main`. `play-services-location`
21.3.0, `kotlinx-coroutines-android`, `kotlinx-serialization-json` (with its Gradle plugin applied) and
`kotlinx-coroutines-test` are already in `libs.versions.toml` and `app/build.gradle.kts`. No new dependency:
`kotlinx-coroutines-play-services` is not available, so the Play services `Task` adapter is written by hand (below).

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (`location` package, plain Kotlin) | New one-shot: time limit, fallback, report with sample, last-fix cache. `Reading` gets a required reading time; `Fix` takes `ts` from it. `Locator` is removed (replaced by `OneShot`). |
| Locator Android adapters (`service` package, new) | `LocationService` (foreground service), Play services and platform location sources, battery and network state. |
| Locator manifest | Declares the service and the permissions it needs (`FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `ACCESS_NETWORK_STATE`). |
| Locator persistence | New file `last.json` in the app's files directory. No database, no migration. |
| Locator UI | Not affected: the status screen still shows "sin datos" for último fix (FR-LOCSTATUS-006). |
| Locator network | Not affected: nothing is sent to the server; no command connection. |
| Server, agent | Not affected: the issue is `[#1]`, locator only. The agent script that starts the service is another issue. |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-ONESHOT-001 | FR-ONESHOT-001 | `OneShot.request()` produces one `Report` per one-shot. `start = clock.nowMs()`, `deadline = start + TIME_LIMIT_MS` (30 000, a `const val`, not configurable). Every wait is bounded by `deadline - clock.nowMs()`; the report is produced at the latest when that reaches 0. |
| TS-ONESHOT-002 | FR-ONESHOT-002 | The high-accuracy request is `withTimeoutOrNull(remaining) { source.highAccuracy() }`. A non-null reading ends the one-shot at once with `fix = reading.toFix()`; the fallback is not consulted. |
| TS-ONESHOT-003 | FR-ONESHOT-003 | `source.lastKnown()` and `source.network()` are started with `async` at request time, in parallel with the high-accuracy request, so a network location delivered before the limit is kept (TC-029). When the high-accuracy step yields no reading (timeout, `null`, or an exception other than `CancellationException`) the fallback is applied at that moment: (1) the last known reading if it has completed with a reading and `clock.nowMs() - reading.timeMs <= MAX_LAST_KNOWN_AGE_MS` (120 000); (2) else the network reading, awaited until the deadline; (3) else no fix. Pending `async`s are cancelled before the report. |
| TS-ONESHOT-004 | FR-ONESHOT-004, FR-LOCSTATUS-012 | `Reading.toFix(prov: String = this.prov)` copies `lat`, `lon`, `acc` and `ts = timeMs` unchanged. The last known reading keeps its `prov`; the network reading is converted with `toFix(prov = "network")` whatever its own `prov`. |
| TS-ONESHOT-005 | FR-ONESHOT-005 | No fix is a normal `Report(fix = null, sample)`; no retry, no exception, no extra notification. |
| TS-ONESHOT-006 | FR-ONESHOT-006 | The sample is read from `DeviceState` once, when the report is produced, with `ts = clock.nowMs()` at that moment. Normalisation in `OneShot`: `level` coerced into 0..100; `signal` dropped (null) when `type` is `none` or the value is outside -150..0. |
| TS-ONESHOT-007 | FR-ONESHOT-007 | `Network` has only `type` and `signal`. `AndroidDeviceState` never reads `WifiInfo`, SSID, BSSID, cell identity or operator name. |
| TS-ONESHOT-008 | FR-ONESHOT-008 | `LastFixCache(dir).write(fix)` writes `Json.encodeToString(fix)` (`Fix` is `@Serializable`, five properties, no defaults) to `dir/last.json`. |
| TS-ONESHOT-009 | FR-ONESHOT-009 | `write(null)` writes exactly `{"error":"no_fix"}`. |
| TS-ONESHOT-010 | FR-ONESHOT-010 | Atomic replace: write the bytes to `dir/last.json.tmp`, then `Files.move(tmp, last.json, ATOMIC_MOVE, REPLACE_EXISTING)` (same directory, so `rename(2)`). Readers see the old or the new file, never a partial one. |
| TS-ONESHOT-011 | FR-ONESHOT-011 | The service passes `Context.filesDir` as `dir`. No `MODE_WORLD_READABLE`, no `setReadable(true, false)`, no external storage. |
| TS-ONESHOT-012 | FR-ONESHOT-012 | `write` catches `IOException` and `SecurityException`, deletes the temp file if it exists (ignoring failure) and returns `false`; it never throws. `OneShot` ignores the result. |
| TS-ONESHOT-013 | FR-ONESHOT-013, FR-ONESHOT-014, FR-ONESHOT-016, FR-ONESHOT-022 | `OneShot` and everything it uses (`LocationSource`, `DeviceState`, `LastFixCache`, `Clock`, the scope) are plain Kotlin/JVM types with no `android.*` in their signatures. Waits use coroutine `withTimeoutOrNull`/`delay`, so under `runTest` they run on virtual time; tests use a clock that reads the test scheduler (`T0 + currentTime`), so clock and virtual time agree. No `Thread.sleep` and no `System.currentTimeMillis` in `OneShot` or its tests. |
| TS-ONESHOT-014 | FR-ONESHOT-015 | The cache is a real file in a temporary directory in tests; no cache fake. |
| TS-ONESHOT-015 | FR-ONESHOT-018 | `LocationService` (`com.jorge.locator.LocationService`, so `-n com.jorge.locator/.LocationService` resolves) is declared with `android:exported="false"` and `android:foregroundServiceType="location|shortService"`. A root shell (uid 0) may start a non-exported service; other apps may not. `onStartCommand` does not depend on any activity having run. |
| TS-ONESHOT-016 | FR-ONESHOT-019 | Superseded by #30 (`../locator-foreground-service/technical.md`, TS-FGSERVICE-003, TS-FGSERVICE-004, TS-FGSERVICE-012): a fix start shows «Obteniendo la ubicación» on channel `location`; when the one-shot's `Deferred` completes (report produced, cache written or attempted) the same notification shows «Atalaya activo» and the service stays running; it stops only without location or notifications permission. |
| TS-ONESHOT-017 | FR-ONESHOT-020 | `LocationService.onCreate` picks `PlayServicesLocationSource` when `GoogleApiAvailability.isGooglePlayServicesAvailable(this) == ConnectionResult.SUCCESS`, else `PlatformLocationSource`. Both implement the same `LocationSource`; `OneShot` is the same. |
| TS-ONESHOT-018 | FR-ONESHOT-021 | `OneShot.request()` (`@Synchronized`) returns the in-flight `Deferred<Report>` while it is not completed, and starts a new one only when there is none or it has completed. The service owns one `OneShot` for its lifetime. |
| TS-ONESHOT-019 | FR-ONESHOT-017, FR-ONESHOT-023 | `apps/locator/README.md` gains a "One-shot fix" section and the manual checklist steps (below). |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `location/` (plain Kotlin, JVM-testable)

```kotlin
// LocationSource.kt
/** A position as a source reports it; [timeMs] is the reading time (Android Location.time), Unix ms. */
data class Reading(val lat: Double, val lon: Double, val acc: Double, val prov: String, val timeMs: Long)

interface LocationSource {
    /** Fresh high-accuracy reading. null = no position; may throw (error) or never return. Cancellable. */
    suspend fun highAccuracy(): Reading?
    /** The last known location Android already holds, or null. */
    suspend fun lastKnown(): Reading?
    /** A network (WiFi/cell) location, or null. May never return. Cancellable. */
    suspend fun network(): Reading?
}

// Fix.kt
@Serializable
data class Fix(val lat: Double, val lon: Double, val acc: Double, val ts: Long, val prov: String)
fun Reading.toFix(prov: String = this.prov): Fix

// Report.kt
data class Report(val fix: Fix?, val sample: Sample)
data class Sample(val ts: Long, val battery: Battery, val network: Network)
data class Battery(val level: Int, val charging: Boolean)
data class Network(val type: String, val signal: Int? = null) {
    companion object { const val WIFI = "wifi"; const val MOBILE = "mobile"; const val NONE = "none" }
}
interface DeviceState {
    fun battery(): Battery
    fun network(): Network
}

// LastFixCache.kt
class LastFixCache(private val dir: File) {
    val file: File          // File(dir, "last.json")
    fun write(fix: Fix?): Boolean
}

// OneShot.kt
class OneShot(
    private val source: LocationSource,
    private val device: DeviceState,
    private val cache: LastFixCache,
    private val clock: Clock,
    private val scope: CoroutineScope,
    private val onReport: (Report) -> Unit = {},   // added by #27: called once per one-shot, after the cache write
) {
    @Synchronized fun request(): Deferred<Report>
    companion object {
        const val TIME_LIMIT_MS = 30_000L
        const val MAX_LAST_KNOWN_AGE_MS = 120_000L
    }
}
```

`Clock`/`WallClock` are unchanged. `Locator.kt` is deleted (its only job, reading → fix, is now `toFix`).

#### `OneShot.request()` algorithm

```
scope.async {
  deadline = clock.nowMs() + TIME_LIMIT_MS
  fix = coroutineScope {
    last = async { safely { source.lastKnown() } }
    net  = async { safely { source.network() } }
    hi   = withTimeoutOrNull(remaining()) { safely { source.highAccuracy() } }
    result = when {
      hi != null                         -> hi.toFix()
      else -> {
        l = valueByDeadline(last)
        if (l != null && clock.nowMs() - l.timeMs <= MAX_LAST_KNOWN_AGE_MS) l.toFix()
        else valueByDeadline(net)?.toFix(prov = "network")
      }
    }
    last.cancel(); net.cancel()
    result
  }
  report = Report(fix, sampleNow())        // sample ts = clock.nowMs()
  cache.write(fix)
  onReport(report)                         // #27: LocationService enqueues it in the offline queue
  report
}
```

- `remaining() = (deadline - clock.nowMs()).coerceAtLeast(0)`.
- `safely { }` returns the block's value, `null` on any exception except `CancellationException`, which it rethrows
  (do not use `runCatching`: it swallows the timeout's cancellation).
- `valueByDeadline(d)`: if `d.isCompleted` return `d.await()`; else `withTimeoutOrNull(remaining()) { d.await() }`.
  The completed check matters because `withTimeoutOrNull(0)` returns `null` without running its block, and at the
  limit (TC-028, TC-029) the last known and network values must still be read.
- The high-accuracy timeout and the clock agree in tests because the test clock reads virtual time; on the device
  `WallClock` and real `delay` agree.
- A reading that arrives after the limit is never seen: its request was cancelled (TC-042).
- The report is produced before the cache write, and the `Deferred` completes after it, so "one-shot finished"
  (FR-ONESHOT-019) means report produced and cache written or attempted.

#### `LastFixCache.write`

```
bytes = (fix?.let { Json.encodeToString(it) } ?: """{"error":"no_fix"}""").toByteArray(UTF_8)
try { Files.write(tmp, bytes); Files.move(tmp, file, ATOMIC_MOVE, REPLACE_EXISTING); true }
catch (IOException | SecurityException) { tmp.deleteIfExists() swallowed; false }
```

`Json` is the default instance (`encodeDefaults` irrelevant: `Fix` has no defaults). `ts` encodes as an integer,
`acc` as a JSON number (`150.0`). It does not create `dir`: Android's `filesDir` exists, and a missing or non-directory
path is an unwritable cache (TC-050).

### `service/` (Android adapters, not JVM-tested)

```kotlin
// LocationService.kt — package com.jorge.locator (manifest name .LocationService)
class LocationService : Service()

// service/PlayServicesLocationSource.kt
class PlayServicesLocationSource(context: Context) : LocationSource
// service/PlatformLocationSource.kt
class PlatformLocationSource(context: Context) : LocationSource
// service/AndroidDeviceState.kt
class AndroidDeviceState(context: Context) : DeviceState
// service/Tasks.kt
internal suspend fun <T> Task<T>.awaitResult(cancel: CancellationTokenSource? = null): T?
```

`LocationService.kt` lives in the root package so the manifest name `.LocationService` and the command of
FR-ONESHOT-018 match.

**`LocationService`** (as built by #26; #30 rewrites it as an adapter over `foreground/LocationServiceCore`, see
`../locator-foreground-service/technical.md`)

- `onCreate`: `scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)`; `oneShot = OneShot(source,
  AndroidDeviceState(this), LastFixCache(filesDir), WallClock, scope)`; create the notification channel.
- `onStartCommand(intent, flags, startId)`: `startForegroundCompat()`; `val job = oneShot.request()`;
  `scope.launch { try { job.join() } finally { withContext(Dispatchers.Main) { stopForeground(STOP_FOREGROUND_REMOVE);
  stopSelfResult(startId) } } }`; return `START_NOT_STICKY`. `stopSelfResult(startId)` only stops on the latest start, so
  a start that joins the in-flight one-shot, or a new one-shot started just after a report, is not cut short.
- `startForegroundCompat()`: on API 34+, type `FOREGROUND_SERVICE_TYPE_LOCATION` when fine or coarse location is
  granted, else `FOREGROUND_SERVICE_TYPE_SHORT_SERVICE` (Android 14 throws `SecurityException` for a location-type
  service without location permission; the one-shot then runs, gets no position and writes `no_fix`, as the
  functional exclusions require). Below 34, `FOREGROUND_SERVICE_TYPE_LOCATION`.
- `onDestroy`: `scope.cancel()`. `onBind` returns `null`.

**`PlayServicesLocationSource`** (`LocationServices.getFusedLocationProviderClient`)

- `highAccuracy()`: `getCurrentLocation(CurrentLocationRequest.Builder().setPriority(PRIORITY_HIGH_ACCURACY)
  .setDurationMillis(30_000).build(), token)`.
- `network()`: same with `PRIORITY_BALANCED_POWER_ACCURACY`.
- `lastKnown()`: `lastLocation`.
- Each returns `null` without calling Play services when neither `ACCESS_FINE_LOCATION` nor `ACCESS_COARSE_LOCATION`
  is granted (checked with `checkSelfPermission`; the class is `@SuppressLint("MissingPermission")`).
- `Location` → `Reading(latitude, longitude, accuracy.toDouble(), prov(location.provider), time)`, with
  `prov`: `"gps"` → `gps`, `"network"` → `network`, anything else (including `fused` and null) → `fused`.
- `Task.awaitResult`: `suspendCancellableCoroutine` + `addOnCompleteListener`; success → result (may be null),
  failure → throw the task exception, cancelled → null; `invokeOnCancellation` cancels the `CancellationTokenSource`.

**`PlatformLocationSource`** (`LocationManager`)

- `highAccuracy()`: `getCurrentLocation(GPS_PROVIDER, cancellationSignal, mainExecutor, consumer)` (API 30+, fine with
  minSdk 31) in `suspendCancellableCoroutine`; cancellation cancels the `CancellationSignal`.
- `network()`: same with `NETWORK_PROVIDER`.
- `lastKnown()`: the newer (by `time`) of `getLastKnownLocation(GPS_PROVIDER)` and `getLastKnownLocation(NETWORK_PROVIDER)`.
- A missing provider throws `IllegalArgumentException` → the one-shot treats it as an error. Same permission guard
  and `prov` mapping as above.

**`AndroidDeviceState`**

- `battery()`: `BatteryManager.getIntProperty(BATTERY_PROPERTY_CAPACITY)` and `BatteryManager.isCharging`.
- `network()`: `ConnectivityManager.getNetworkCapabilities(activeNetwork)`; `TRANSPORT_WIFI` → `wifi` with
  `signal = capabilities.signalStrength` unless `SIGNAL_STRENGTH_UNSPECIFIED`; `TRANSPORT_CELLULAR` → `mobile` with
  `signal = TelephonyManager.signalStrength?.cellSignalStrengths?.firstOrNull()?.dbm` when available; anything else or
  no active network → `none`. Range checks are `OneShot`'s (TS-ONESHOT-006).

### `AndroidManifest.xml`

Adds `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION` and `ACCESS_NETWORK_STATE` (normal permissions, granted at
install) and:

```xml
<service
    android:name=".LocationService"
    android:exported="false"
    android:foregroundServiceType="location|shortService" />
```

`shortService` is an API 34 value; lint may flag it on minSdk 31. If it does, the implementation keeps it and adds
`tools:targetApi="34"` on the element: older Android ignores unknown flags.

### `apps/locator/README.md`

- "One-shot fix" section: start with `su -c am start-foreground-service -n com.jorge.locator/.LocationService`; 30 s
  time limit; order: high-accuracy, then last known position up to 2 minutes old, then network location, else a
  report without location; report = at most one fix + a sample (battery, network); cache path
  `/data/data/com.jorge.locator/files/last.json`, example `{ "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts":
  1700000000000, "prov": "gps" }` and `{ "error": "no_fix" }`; Play services or platform API.
- Tests paragraph: also fakes for the location source (high-accuracy, last known, network), battery/network state and a
  virtual-time clock; the cache is tested on a temporary directory.
- Manual checklist: TC-052 to TC-057 steps.

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| High-accuracy returns `null` or throws | Fallback at once (TC-034, TC-035). |
| High-accuracy never answers | Fallback at the limit (TC-028). |
| Last known or network throws | Treated as `null`. |
| Location permission missing | Sources return `null` → report without fix, `no_fix` written. |
| Cache unwritable | `write` returns `false`; report unchanged; the service returns to idle (TC-049, TC-050; TC-063 since #30). |
| Unexpected exception inside `OneShot` | The `Deferred` fails; the service still ends the one-shot and returns to idle (#30). |
| Out-of-range battery or signal from Android | Level clamped, signal dropped. |

## Persistence

`last.json` in `filesDir` (internal storage, mode 0600 under the app's umask). Replaced whole on each one-shot. No
schema, no migration; uninstalling the app deletes it. The previous content is lost on each write by design.

## Concurrency

- `OneShot.request()` is `@Synchronized`; the service calls it from the main thread.
- The one-shot runs on the service's scope: `Dispatchers.IO` in #26, `Dispatchers.Main.immediate` since #30 (see
  `../locator-foreground-service/technical.md`, Concurrency). `OneShot` does not
  switch dispatchers itself, so tests run it on the test scheduler.
- Only one one-shot at a time per service instance (TS-ONESHOT-018). Files are written only by the one-shot; the
  agent only reads.

## Compatibility

- minSdk 31, target 34. `LocationManager.getCurrentLocation` (API 30), `NetworkCapabilities.getSignalStrength`
  (API 29), `Files` (API 26): all available. Foreground service type selection per API level as above.
- Android 14 background start of a location foreground service from a root shell: the caller (uid 0) is exempt from
  the background start restriction. Getting a position while the app is in the background needs location granted
  "all the time" (`ACCESS_BACKGROUND_LOCATION`); otherwise Android returns no position and the one-shot writes
  `no_fix`. The README checklist says so.
- The status screen and `StatusActivity` are unchanged.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/location/LocationSource.kt` | `Reading.timeMs` required; interface becomes `highAccuracy`, `lastKnown`, `network`. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Fix.kt` | `@Serializable`; `Reading.toFix`. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Locator.kt` | Deleted (code stage, `delete.txt`). |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Report.kt` | New: `Report`, `Sample`, `Battery`, `Network`, `DeviceState`. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/LastFixCache.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/OneShot.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/PlayServicesLocationSource.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/PlatformLocationSource.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidDeviceState.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/Tasks.kt` | New: `Task.awaitResult`. |
| `apps/locator/app/src/main/AndroidManifest.xml` | Three permissions and the service. |
| `apps/locator/README.md` | One-shot section, tests paragraph, checklist. |

`strings.xml`, `build.gradle.kts`, `libs.versions.toml` and the status screen do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, `TemporaryFolder`.

| File | Test cases | Level |
| --- | --- | --- |
| `location/OneShotTest.kt` | TC-013 – TC-016, TC-025 – TC-044 | unit (JVM), `OneShot.request()` with fakes and a real `LastFixCache` on a temporary folder |
| `location/LastFixCacheTest.kt` | TC-045 – TC-051 | integration (JVM, real file system), driven through `OneShot.request()` |
| `Fakes.kt` | — | Rewritten `FakeLocationSource` (below), `FakeDeviceState`, `VirtualClock`; `FakeClock` and `FakePermissionState` kept |
| `location/LocatorTest.kt` | — | Deleted by the tests stage (`delete.txt`); its cases move to `OneShotTest.kt` |
| `apps/locator/README.md` | TC-058, TC-059 | documentation check at review |
| — | TC-052 – TC-057 | manual device checklist |
| — | TC-060 | the Gradle build command |

Fakes:

- `FakeLocationSource(highAccuracy: suspend () -> Reading?, lastKnown: suspend () -> Reading? = { null },
  network: suspend () -> Reading? = { awaitCancellation() })`, counting `highAccuracyRequests`. "Delivers at T0+X" is
  `{ delay(X); reading }`; "never" is `awaitCancellation()`; "error" is `{ delay(X); throw IOException() }`.
- `FakeDeviceState(var battery: Battery, var network: Network)`; default `Battery(72, false)`,
  `Network("mobile", -90)`.
- `VirtualClock(scheduler: TestCoroutineScheduler, startMs: Long) : Clock` = `startMs + scheduler.currentTime`.
- The one-shot's scope is the test's `TestScope` (or `backgroundScope`); "report at T0+X" is checked with
  `advanceTimeBy`/`runCurrent` and `Deferred.isCompleted`, then the clock value at completion.

Notes for specific cases:

- TC-013 – TC-016: high-accuracy fake answers at once; `FakeClock` fixed (set, never waited). The fix `ts` is the
  reading's `timeMs`.
- TC-036: the case's `LAST_OLD` (reading time 999999909999) is only 93 s old at T0+3000, when FR-ONESHOT-003 applies
  the fallback, so it would be used. To test what the case states (rejected last known, then wait for the network up
  to the limit), the test uses a last known reading more than 2 minutes old at T0+3000, e.g. reading time
  999999882999. The functional requirement decides; the expected result (no fix at T0+30000) is unchanged.
- TC-041: with a `suspend` source each request answers once; the "second reading" is what the fake would return on a
  second request. The test asserts one completed report, one high-accuracy request and the cache holding `lat`
  1.234567 at T0+40000.
- TC-040: `Network` cannot carry a WiFi name; the test asserts the report's `toString()` and `last.json` hold no
  `EXAMPLE-SSID`.
- TC-049: makes the folder read-only with `File.setWritable(false)`; this fails to protect when tests run as root.
  CI runs as a normal user.

## Refactoring

- **Reason**: FR-LOCSTATUS-012 now takes `ts` from the reading, and the one-shot needs three source operations.
- **Scope**: `Reading.timeMs` becomes required, `LocationSource.read()` is replaced, `Locator` is removed and
  `LocatorTest` is replaced. Nothing in the app used `Locator`.
- **Risk**: low; only the `location` package and its tests change.

## Manual follow-ups

1. Run the README checklist (TC-052 – TC-057) on the reference device before deployment; the factory has no device.
2. The agent script that starts `LocationService` and reads `last.json` is another issue (agent component).

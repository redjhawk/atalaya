# Technical specification: locator offline queue

Functional specification: `functional.md` (this folder). Origin: issue #27 (parent #1, on top of #26). Use cases:
`docs/use-cases/locator-offline-queue/` (UC-OFFQUEUE-001 to UC-OFFQUEUE-006). Test cases:
`docs/changes/2026-12-01-2012-issue-27-1-locator-cola-offline-con-envio-por-lo/testcases.md` (TC-006 redefined,
TC-061 to TC-108). Batch contract: `server/README.md`, "Telemetry intake" (#13), unchanged. The status screen part
also updates `../locator-status-screen/technical.md`; the one-shot gains a report callback, see
`../locator-one-shot/technical.md`.

> **Change (2026-12-02, #83):** TS-OFFQUEUE-004 gains a second entry: `OfflineQueue.add(fix: Fix)` and
> `QueueSender.enqueue(fix: Fix)` queue a continuous-tracking point as a fix without sample and trigger an attempt,
> with the same id, age and size rules (`../locator-tracking/technical.md`, TS-TRACKING-013).

Issue #81 (part of #79, decision Q11) raises the queue expiry from 24 hours to 7 days (168 h); see "Change #81" at the
end. Its test cases: `docs/changes/2026-12-02-1909-issue-81-79-locator-cola-offline-de-7-dias/testcases.md` (TC-090 –
TC-093, TC-106, TC-108 redefined; TC-124 – TC-126 new).

## Prerequisites

None missing. #26 (one-shot, `Report`, `LocationService`) is merged on `main`, and the server contract of #13 is on
`main`. `okhttp` 4.12.0 (implementation), `okhttp-mockwebserver` (test), `kotlinx-serialization-json` and
`kotlinx-coroutines-test` are already in `libs.versions.toml` and `app/build.gradle.kts`. No new dependency.

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (`queue` package, new, plain Kotlin) | Device id store, persistent offline queue, batch HTTP client, the sender that decides when to send and retries, the connectivity and device API address seams. |
| Locator domain (`location` package) | `OneShot` gains an optional report callback; nothing else changes. |
| Locator Android adapters (`service` package) | New: connectivity from `ConnectivityManager`, device name from Android settings, the unprovisioned device API address. |
| Locator app wiring | New `LocatorApplication` holds the single queue and sender of the process; `LocationService` hands every report to it; `StatusActivity` passes the queue to the screen. |
| Locator manifest | `android:name=".LocatorApplication"` and the `INTERNET` permission. |
| Locator persistence | New files in the app's files directory: `device-id`, `last-sent`, and the `queue/` directory (one file per element). No database, no migration. |
| Locator UI (`status` package) | "Último envío al server" shows the last confirmed batch; new row "Elementos en cola". |
| Locator network | New: `POST /telemetry/{device}` with OkHttp to the configured device API. No client certificate (#28); on the device no address is configured yet (#29), so nothing is sent there. |
| Server, agent | Not affected: the issue is `[#1]`; the server contract of #13 is used as is. |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-OFFQUEUE-001 | FR-OFFQUEUE-023 | `DeviceIdStore(dir, deviceName).id()` (`@Synchronized`) returns the content of `dir/device-id` when the file exists. Otherwise it builds `UUID.randomUUID().toString()` (lowercase, 36 characters) + the normalized name, writes it atomically (`device-id.tmp`, then `Files.move(..., ATOMIC_MOVE, REPLACE_EXISTING)`) and returns it; `deviceName` is read only then. Later calls and new instances over the same `dir` return the stored id, whatever the device name is now. A write failure throws `IOException` (the id is not returned unsaved, so it can never change). |
| TS-OFFQUEUE-002 | FR-OFFQUEUE-024 | `normalizeDeviceName(name)`: `name.lowercase(Locale.ROOT)`; every char not in `a-z0-9` → `-` (per UTF-16 char, so an emoji becomes dashes that then collapse); runs of `-` → one; trim leading and trailing `-`; `take(27)`; trim trailing `-` again. Id = uuid when the result is empty, else `uuid + "-" + result`. |
| TS-OFFQUEUE-003 | FR-OFFQUEUE-025 | By construction the id matches `^[a-z0-9][a-z0-9-]{0,63}$`: the UUID starts with a hex digit and is at most 36 + 1 + 27 = 64 characters. It is the single path segment after `telemetry`. |
| TS-OFFQUEUE-004 | FR-OFFQUEUE-001 | `OneShot` calls its `onReport(report)` once per one-shot, after the cache write and before the `Deferred` completes (joined starts share the same one-shot, so a report is enqueued once). `LocationService` passes `QueueSender::enqueue`. `enqueue(report)` adds the fix (if any) and the sample with the report's values, with or without network, then ensures the device id exists (so the operator can read it for enrolment, TC-105; a failure there is ignored) and triggers an attempt. |
| TS-OFFQUEUE-005 | FR-OFFQUEUE-002, FR-OFFQUEUE-003 | Each element gets `id = UUID.randomUUID().toString()` when it enters the queue (36 characters of `0-9a-f-`, within the batch rule; random, so unique across restarts and threads). The id and values are stored with the element and never rewritten. |
| TS-OFFQUEUE-006 | FR-OFFQUEUE-004, FR-OFFQUEUE-005 | Each element is one file `dir/queue/<seq>-f.json` (fix) or `dir/queue/<seq>-s.json` (sample), `seq` a 19-digit zero-padded `Long`, written atomically (`.tmp` + `ATOMIC_MOVE`) before `add` returns; removed with `File.delete`. `dir` is `Context.filesDir` (private, 0600 files under the app umask; no world-readable mode, no external storage). A new `OfflineQueue` over the same `dir` loads every element file, deletes leftover `*.tmp` and unparseable files, and continues `seq` from the highest loaded + 1. |
| TS-OFFQUEUE-007 | FR-OFFQUEUE-006 | An element file holds exactly its wire form (`QueuedFix`: `id, lat, lon, acc, ts, prov`; `QueuedSample`: `id, ts, battery{level, charging}, network{type, signal?}`). `Network` has no field for a WiFi name, so no SSID can be stored or sent. |
| TS-OFFQUEUE-008 | FR-OFFQUEUE-007, FR-OFFQUEUE-008, FR-OFFQUEUE-026 | `QueueSender` triggers an attempt: on `enqueue`; when `Connectivity` signals the network came back; when a retry is due; and once on `start()`. Triggers go through a `Channel<Unit>(CONFLATED)` read by one worker coroutine, so attempts never overlap and a trigger during an attempt causes one more attempt after it. An attempt with no configured address or no network does nothing (no request, no change to the retry state). |
| TS-OFFQUEUE-009 | FR-OFFQUEUE-009, FR-OFFQUEUE-010 | An attempt loops: `queue.nextBatch(exclude = ids already sent in this attempt)`; `null` (nothing left) ends it. A batch is the first 500 fixes and the first 500 samples in order (`ts`, then `seq`), so the oldest go first and a batch is never empty. Excluding what this attempt already sent stops a partially confirmed element from being resent in a loop. |
| TS-OFFQUEUE-010 | FR-OFFQUEUE-011, FR-OFFQUEUE-016, FR-OFFQUEUE-019 | `OfflineQueue` drops every element with `clock.nowMs() - ts > MAX_AGE_MS`, `MAX_AGE_MS = 604_800_000` (168 h, #81; exactly 168 h kept; future `ts` kept) in `add` (after inserting the new report) and at the start of `nextBatch`. Dropped elements are deleted from memory and disk, so a later batch can never carry them. |
| TS-OFFQUEUE-011 | FR-OFFQUEUE-017, FR-OFFQUEUE-018 | `add`: after the age drop, while `count > 5000`, drop the oldest element already queued before this report (lowest `ts` across fixes and samples, then lowest `seq`). The new report's elements are never dropped for size. `count()` is never above 5000 after `add` returns. The fix of a report gets `seq` n and its sample n + 1. |
| TS-OFFQUEUE-012 | FR-OFFQUEUE-012, FR-OFFQUEUE-014 | On `200` with a body that parses as `{"fixes":[…],"samples":[…]}` (unknown keys ignored, missing list = empty), remove from the queue exactly the fixes and samples of that batch whose ids the response lists in the matching list; everything else stays. Resends after a lost confirmation carry the stored ids and values unchanged, so the server's idempotency avoids duplicates. |
| TS-OFFQUEUE-013 | FR-OFFQUEUE-013 | Any `IOException` from the call (refused, cut, timeout), any status other than `200` and `400`, and a `200` whose body does not parse, are a failed batch: nothing is removed, the attempt stops and a retry is scheduled. The request body is one-shot (`RequestBody.isOneShot() = true`), so OkHttp may try another address of the host when connecting fails but never silently resends a request it started within the same call (`retryOnConnectionFailure(false)` was dropped: after a cut it left OkHttp on the postponed route's alternative with no fallback, so the retry failed to connect); connect 15 s, read 30 s, write 30 s, call 60 s timeouts. |
| TS-OFFQUEUE-014 | FR-OFFQUEUE-015 | On `400` every element of that batch is removed; the attempt continues with the next batch. A `400` changes neither the retry state nor the last confirmed batch. |
| TS-OFFQUEUE-015 | FR-OFFQUEUE-027 | `QueueSender` keeps `failures` (consecutive failed attempts, in memory). On a failed batch: `failures++`, cancel the pending retry and launch `delay(RETRY_WAITS_MS[min(failures, 6) - 1])` then trigger, with `RETRY_WAITS_MS = [30_000, 60_000, 120_000, 240_000, 480_000, 900_000]`. On each `200`: `failures = 0`. An attempt that ends without a failed batch cancels the pending retry. A retry that fires without network is an attempt that does nothing; the next network return triggers. `delay` runs on the sender's scope, so in tests it follows virtual time with the clock. |
| TS-OFFQUEUE-016 | FR-OFFQUEUE-028 | `DeviceApiAddress.current(): HttpUrl?` is read at the start of each attempt; `null` means no attempt. The URL is `current().newBuilder().addPathSegment("telemetry").addPathSegment(deviceId)`, method `POST`, body `application/json`. No authentication header (ADR 0003: the edge identifies the device by its client certificate, #28). On the device the address is `UnprovisionedDeviceApi` (always `null`) until #29. Since #29 it is `Enrolment.sendingApi` and the client is `mutualTlsHttp` (`apps/locator/README.md`, "Sending"). |
| TS-OFFQUEUE-017 | FR-OFFQUEUE-029 | On each `200` that parses, `queue.markConfirmed(clock.nowMs())` (time read after the response arrives) writes the value atomically to `dir/last-sent` (decimal Unix ms). `lastConfirmedMs()` returns it, or `null` when the file is missing or unreadable. A new instance reads it from disk. Nothing else writes it. |
| TS-OFFQUEUE-018 | FR-OFFQUEUE-030, FR-OFFQUEUE-031, FR-LOCSTATUS-006 | `presentStatus` takes a `QueueStatus` (`lastConfirmedMs()`, `count()`) and a `ZoneId`. "Último envío al server" = `DateTimeFormatter.ofPattern("dd/MM/yyyy HH:mm", Locale.ROOT)` in that zone, or `sin datos`; new row "Elementos en cola" = `count().toString()`. `StatusScreen` reads both only in `shown()` and `returnedToForeground()`. |
| TS-OFFQUEUE-019 | FR-OFFQUEUE-020, FR-OFFQUEUE-021 | Everything in `queue` (except the Android adapters in `service`) is plain Kotlin/JVM: file directory, `Clock`, `Connectivity`, `DeviceApiAddress`, device name provider, `OkHttpClient` and `CoroutineScope` are injected. No `System.currentTimeMillis`, `Thread.sleep` or dispatcher switch inside; tests use `VirtualClock` and the test scope. Test values are the fake ones of the test cases. |
| TS-OFFQUEUE-020 | FR-OFFQUEUE-022, FR-OFFQUEUE-032 | `apps/locator/README.md` gains an "Offline queue" section, an updated tests paragraph and the checklist changes (below). |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `queue/` (new, plain Kotlin, JVM-testable)

```kotlin
// DeviceIdStore.kt
class DeviceIdStore(private val dir: File, private val deviceName: () -> String) {
    @Synchronized fun id(): String                       // TS-OFFQUEUE-001; throws IOException if it cannot be saved
}
fun normalizeDeviceName(name: String): String            // TS-OFFQUEUE-002

// Wire.kt — the stored and sent forms (batch contract of #13)
@Serializable data class QueuedFix(val id: String, val lat: Double, val lon: Double, val acc: Double, val ts: Long, val prov: String)
@Serializable data class QueuedSample(val id: String, val ts: Long, val battery: WireBattery, val network: WireNetwork)
@Serializable data class WireBattery(val level: Int, val charging: Boolean)
@Serializable data class WireNetwork(val type: String, val signal: Int? = null)
@Serializable data class Batch(val fixes: List<QueuedFix>, val samples: List<QueuedSample>)
@Serializable data class Confirmation(val fixes: List<String> = emptyList(), val samples: List<String> = emptyList())
internal val WireJson = Json { explicitNulls = false; ignoreUnknownKeys = true }

// QueueStatus.kt
interface QueueStatus {
    fun lastConfirmedMs(): Long?
    fun count(): Int
}

// OfflineQueue.kt
class OfflineQueue(private val dir: File, private val clock: Clock) : QueueStatus {
    @Synchronized fun add(report: Report)                                    // never throws (below)
    @Synchronized fun nextBatch(exclude: Set<String>): Batch?               // age drop first; null when nothing left
    @Synchronized fun remove(fixIds: Collection<String>, sampleIds: Collection<String>)
    @Synchronized fun markConfirmed(atMs: Long)
    @Synchronized override fun count(): Int
    @Synchronized override fun lastConfirmedMs(): Long?
    companion object {
        const val MAX_ELEMENTS = 5000
        const val MAX_AGE_MS = 604_800_000L                                  // 7 days (#81)
        const val MAX_BATCH_ITEMS = 500
    }
}

// TelemetryClient.kt
sealed interface SendResult {
    data class Confirmed(val confirmation: Confirmation) : SendResult
    data object Rejected : SendResult                    // 400
    data object Failed : SendResult                      // no response, other status, unparseable 200
}
class TelemetryClient(private val http: OkHttpClient) {
    fun send(api: HttpUrl, deviceId: String, batch: Batch): SendResult    // blocking
    companion object { fun defaultHttp(): OkHttpClient }                   // timeouts; the body is one-shot
}

// Connectivity.kt
interface Connectivity {
    fun isAvailable(): Boolean
    /** [listener] runs, on any thread, each time the network comes back. */
    fun onAvailable(listener: () -> Unit)
}
fun interface DeviceApiAddress { fun current(): HttpUrl? }

// QueueSender.kt
class QueueSender(
    private val queue: OfflineQueue,
    private val client: TelemetryClient,
    private val deviceIds: DeviceIdStore,
    private val address: DeviceApiAddress,
    private val connectivity: Connectivity,
    private val clock: Clock,
    private val scope: CoroutineScope,
) {
    fun start()                       // listener + worker + one initial trigger
    fun enqueue(report: Report)       // blocking file write; any thread; never throws
    companion object { val RETRY_WAITS_MS: List<Long> }
}
```

`Fix`, `Sample`, `Battery`, `Network` and `Report` do not change; `OfflineQueue.add` maps them to `QueuedFix` and
`QueuedSample` (the network's `signal` stays `null` when absent, and `explicitNulls = false` leaves the key out, as the
contract requires for `none`).

#### `OfflineQueue` in memory

Two `TreeSet`s (fixes, samples) ordered by (`ts`, `seq`), plus a map id → entry for removal. `count()` is the sum of
sizes. Loading at construction reads every file of `dir/queue/` (at most 5000 small files); `dir/queue/` is created
when missing. `add` writes the element files first and updates memory after each succeeds; an `IOException` or
`SecurityException` stops `add` (elements already written stay; the rest of that report is lost; nothing is thrown):
the queue never claims an element it did not save.

#### `QueueSender` attempt

```
attempt():
  api = address.current() ?: return
  if (!connectivity.isAvailable()) return
  deviceId = deviceIds.id()                     // IOException -> failed()
  sent = mutableSetOf<String>()
  loop:
    batch = queue.nextBatch(sent) ?: break
    sent += ids of batch
    when (client.send(api, deviceId, batch)):
      Confirmed(c) -> queue.remove(c.fixes ∩ batch fix ids, c.samples ∩ batch sample ids)
                      queue.markConfirmed(clock.nowMs()); failures = 0
      Rejected     -> queue.remove(all batch fix ids, all batch sample ids)
      Failed       -> failed(); return
  retryJob?.cancel()

failed(): failures++; retryJob?.cancel(); retryJob = scope.launch { delay(wait(failures)); trigger() }
```

`trigger()` is `channel.trySend(Unit)`. The worker is `scope.launch { for (t in channel) attempt() }`; `failures` and
`retryJob` are touched only by the worker and its retry job's `trigger()` call, so they need no lock. The HTTP call is
blocking and runs on the scope's dispatcher: `Dispatchers.IO` on the device, the test dispatcher in tests (the loopback
answer is immediate, so virtual time does not move during a call).

Expected request times of TC-086 follow: failure at T0, then T0 + 30 000, + 60 000, + 120 000, + 240 000, + 480 000,
+ 900 000, + 900 000.

#### `TelemetryClient.send`

`POST`, `Content-Type: application/json`, body `WireJson.encodeToString(batch)`. `200` → decode the body with
`WireJson` as `Confirmation` (`SerializationException` or `IllegalArgumentException` → `Failed`); `400` → `Rejected`;
else `Failed`; `IOException` → `Failed`. The response is always closed.

### `location/OneShot.kt` (changed)

Constructor gains a last parameter `private val onReport: (Report) -> Unit = {}`; `runOnce` calls it after
`cache.write(fix)`. Existing callers and tests that omit it are unchanged.

### `service/` (Android adapters, not JVM-tested)

```kotlin
// service/AndroidConnectivity.kt
class AndroidConnectivity(context: Context) : Connectivity
// service/AndroidDeviceName.kt
fun Context.deviceName(): String
// service/UnprovisionedDeviceApi.kt
object UnprovisionedDeviceApi : DeviceApiAddress { override fun current(): HttpUrl? = null }
```

- `AndroidConnectivity`: `isAvailable()` = the active network's capabilities have `NET_CAPABILITY_INTERNET`.
  `onAvailable` registers `ConnectivityManager.registerDefaultNetworkCallback` once and calls the listener from
  `NetworkCallback.onAvailable`. Needs `ACCESS_NETWORK_STATE` (already declared).
- `deviceName()`: `Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME)`, else `Build.MODEL`, else
  `""`.
- `UnprovisionedDeviceApi`: how the device API address reaches the device is #29's deployment work (functional
  exclusion). Until then the device sends nothing (FR-OFFQUEUE-028).

### `LocatorApplication.kt` (new, root package)

```kotlin
class LocatorApplication : Application() {
    lateinit var queue: OfflineQueue; private set
    lateinit var sender: QueueSender; private set
}
```

`onCreate`: `scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)`; `queue = OfflineQueue(filesDir, WallClock)`;
`sender = QueueSender(queue, TelemetryClient(TelemetryClient.defaultHttp()), DeviceIdStore(filesDir) { deviceName() },
UnprovisionedDeviceApi, AndroidConnectivity(this), WallClock, scope)`; `sender.start()`. One queue and one sender per
process; the service and the activity use the same instances.

### `LocationService.kt` (changed)

`OneShot(..., scope, onReport = (application as LocatorApplication).sender::enqueue)`. Nothing else changes.

### `status/` and `StatusActivity.kt` (changed)

- `StatusPresenter.kt`: new constant `QUEUED = "Elementos en cola"`; `presentStatus(app, permissions, queue:
  QueueStatus, zone: ZoneId)`. Section "Alta y conexión" rows, in order: "Último fix" (`sin datos`), "Último envío
  al server" (formatted time or `sin datos`), "Conexión de comandos" (`sin datos`), "Elementos en cola" (count).
- `StatusScreen(app, permissions, queue: QueueStatus, zone: () -> ZoneId = { ZoneId.systemDefault() })`: `refresh()`
  passes `zone()`, so a time zone change shows on the next read.
- `StatusActivity.onCreate`: `StatusScreen(readAppInfo(), AndroidPermissionState(this), (application as
  LocatorApplication).queue)`.

### `AndroidManifest.xml`

Adds `<uses-permission android:name="android.permission.INTERNET" />` (normal, granted at install) and
`android:name=".LocatorApplication"` on `<application>`.

### `apps/locator/README.md`

- Intro: the status screen now shows the last confirmed batch and the elements in the queue.
- "Offline queue" section: each one-shot report enters the queue (fix and sample, or the sample only); persistent in
  `/data/data/com.jorge.locator/files/queue/` (app-private); sent as batches of `POST /telemetry/{device}` (contract
  in `server/README.md`) on a new report, on network return and on retries after 30 s, 1, 2, 4, 8 min and then every
  15 min; an element is deleted only after a `200` that lists its client ID; resends carry the same client IDs; a
  `400` batch is deleted and not resent; over 7 days (#81; was 24 h) and over 5000 elements are discarded, oldest first. Device id:
  `<uuid>-<normalized device name>`, stored once in `files/device-id`, never changes, readable with root for
  `atalaya-server device add`. On the device nothing is sent until the client certificate (#28) and the device API
  address (#29) exist; reports wait and expire.
- Tests paragraph: also the offline queue against a local `MockWebServer`, with fake connectivity, a fake device name
  and the virtual-time clock, on a temporary directory.
- Manual checklist: step 5 becomes "Último fix" and "Conexión de comandos" show "sin datos"; "Último envío al server"
  shows "sin datos" while the locator has sent nothing; "Elementos en cola" grows by 2 after a one-shot with fix (1
  without fix). Add TC-102 to TC-105 as steps.

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| No address configured | No attempt; reports stay and expire (TC-067). |
| No network | No attempt; the next network return triggers one. |
| Refused, cut connection or timeout | Failed batch: nothing removed, retry scheduled. |
| `401`, `404`, `500`, `503` | Same as above. |
| `200` with ids not in the batch | Ignored; only the batch's listed ids are removed. |
| `200` with an unparseable body | Failed batch; last confirmed batch unchanged. |
| `400` | Batch removed; attempt continues; retry state and last confirmed batch unchanged. |
| Element file corrupt or `.tmp` leftover at load | Deleted and skipped. |
| Disk write fails in `add` | Elements not saved are not queued; no exception reaches the one-shot. |
| `device-id` cannot be written | `id()` throws `IOException`: the attempt counts as failed; `enqueue` ignores it. |
| `last-sent` unreadable | `lastConfirmedMs()` is `null` ("sin datos"). |

## Persistence

New files under `Context.filesDir`, next to `last.json`:

| Path | Content | Written |
| --- | --- | --- |
| `device-id` | The device id, no newline. | Once, atomically. |
| `last-sent` | Last confirmed batch time, decimal Unix ms. | On each parsed `200`, atomically. |
| `queue/<seq>-f.json`, `queue/<seq>-s.json` | One element in wire form. | On enqueue; deleted on confirmation, `400` or drop. |

No schema and no migration: the files are new and uninstalling the app deletes them. Nothing existing is changed or
deleted. Data at risk: an element is lost only by design (confirmation, `400`, drops) or if the device loses power
between a confirmation and the file deletion, in which case it is resent and the server's idempotency keeps it single.
Files are not `fsync`ed (as `last.json`); a power cut right after an enqueue may lose that report.

## Concurrency

- `OfflineQueue` and `DeviceIdStore` methods are `@Synchronized`; the queue holds its lock only for local work, never
  during HTTP. Enqueue may come from the service's IO threads and from tests' threads (TC-070) while the worker sends
  and the activity reads `count()` on the main thread.
- One worker coroutine per `QueueSender` runs every attempt, so batches are sent one at a time.
- The status screen reads `count()` and `lastConfirmedMs()` from memory; only the first access of the process pays for
  loading the queue (`LocatorApplication.onCreate`, main thread, at most 5000 small files).

## Compatibility

- minSdk 31, target 34: `registerDefaultNetworkCallback` (API 24), `Settings.Global.DEVICE_NAME` (API 25), `java.time`
  (API 26), `Files` (API 26).
- Plain HTTP is used only against the local test server in JVM tests; the device API is HTTPS through the edge.
- The sender lives in the app process. When Android kills the process, pending retries and the network callback are
  gone until the process starts again (next one-shot or opening the screen), when `start()` triggers an attempt. The
  queue itself survives (FR-OFFQUEUE-004). Waking the process for retries is part of enabling sending on the device
  (#29), see manual follow-ups.
- `last.json`, the one-shot behaviour, the notification and the server are unchanged.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/DeviceIdStore.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/Wire.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/Files.kt` | New: `writeAtomically` (`.tmp` + `ATOMIC_MOVE`), shared by the id store and the queue. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/QueueStatus.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/TelemetryClient.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/Connectivity.kt` | New: `Connectivity`, `DeviceApiAddress`. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/QueueSender.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidConnectivity.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidDeviceName.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/UnprovisionedDeviceApi.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocatorApplication.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/OneShot.kt` | `onReport` parameter. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` | Passes `sender::enqueue`. |
| `apps/locator/app/src/main/java/com/jorge/locator/status/StatusPresenter.kt` | Queue status, time format, new row. |
| `apps/locator/app/src/main/java/com/jorge/locator/status/StatusScreen.kt` | Queue status and zone. |
| `apps/locator/app/src/main/java/com/jorge/locator/StatusActivity.kt` | Passes the queue. |
| `apps/locator/app/src/main/AndroidManifest.xml` | `INTERNET`, application class. |
| `apps/locator/README.md` | Offline queue section, tests paragraph, checklist. |

`strings.xml`, `build.gradle.kts` and `libs.versions.toml` do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, `TemporaryFolder`, OkHttp
`MockWebServer` on loopback with `server.url("/")` as the device API address.

| File | Test cases | Level |
| --- | --- | --- |
| `queue/DeviceIdTest.kt` | TC-061 – TC-063 | integration (JVM), `DeviceIdStore` on a temporary folder |
| `queue/QueueSendTest.kt` | TC-064 – TC-073 | integration (JVM), `QueueSender` + `OfflineQueue` + `MockWebServer` |
| `queue/BatchTest.kt` | TC-074 – TC-080 | integration (JVM), same |
| `queue/ConfirmationTest.kt` | TC-081 – TC-085 | integration (JVM), same |
| `queue/RetryTest.kt` | TC-086 – TC-089 | integration (JVM), same, virtual time |
| `queue/DiscardTest.kt` | TC-090 – TC-098 | integration (JVM), same |
| `queue/QueueHarness.kt` | — | Example reports `R1`–`R3`, `T0`, `DAY`; building a sender over a folder (one child `Job` per instance, cancelled to "close" it before reopening); the echo-200 `Dispatcher`; reading sent ids from recorded requests |
| `status/StatusPresenterTest.kt` | TC-006 (redefined), TC-099, TC-100; TC-001 – TC-005, TC-007, TC-008 adapted | unit (JVM), `presentStatus` with `FakeQueueStatus` |
| `status/StatusScreenTest.kt` | TC-101; TC-009 – TC-012 adapted | unit, and integration for TC-101 (real `OfflineQueue` and `QueueSender`) |
| `Fakes.kt` | — | `FakeConnectivity` (`available`, `lose()`, `comeBack()` which sets it and calls the listener), `FakeDeviceApiAddress` (`var url: HttpUrl?`), `FakeQueueStatus(lastConfirmedMs, count)`; the comment of non-automated cases lists TC-102 – TC-108 |
| `apps/locator/README.md` | TC-106, TC-107 | documentation check at review |
| — | TC-102 – TC-105 | manual device checklist |
| — | TC-108 | the Gradle build command |

Notes:

- Adapted #25 cases: `presentStatus` and `StatusScreen` now take a `QueueStatus` (and a zone). With
  `FakeQueueStatus(null, 0)`, the "Alta y conexión" rows are the three "sin datos" rows plus "Elementos en cola: 0",
  so the expectations of TC-007 and TC-008 (whole structure) gain that row; FR-OFFQUEUE-030 and FR-LOCSTATUS-006
  require it. Their other expectations are unchanged.
- Time: the sender's scope is a child of the test's `backgroundScope` and the clock is `VirtualClock`; "at T0+X" is
  `advanceTimeBy` to that instant then `runCurrent()`. Request times are taken from the clock in the MockWebServer
  dispatcher, or by counting recorded requests after each step.
- Server scripts: `MockResponse().setResponseCode(503)`; `SocketPolicy.DISCONNECT_AFTER_REQUEST` for the cut
  connection; `server.shutdown()` (or an unused port) for a refused connection; starting again on the same port with
  `server.start(port)`.
- TC-069 and TC-094 enqueue thousands of reports through `enqueue` (one file per element); this is local disk work
  and stays well within seconds.
- TC-072 and TC-073 inspect every file under the temporary folder (`walk()`).
- TC-101 passes the zone `UTC` explicitly.

## Refactoring

- **Reason**: the status screen needs the queue's values, and the service must hand each report to the queue once.
- **Scope**: `presentStatus`/`StatusScreen` signatures gain the queue status and zone; `OneShot` gains a defaulted
  callback. No other code moves.
- **Risk**: low; #25 and #26 tests are adapted only where the new row or the new parameter appears.

## Manual follow-ups

1. Run the README checklist (TC-102 – TC-105) on the reference device; the factory has no device.
2. #28 (client key, CSR, certificate and its public file) and #29 (device API address on the device) must replace
   `UnprovisionedDeviceApi` and configure the `OkHttpClient` with the client certificate. They should also decide how
   retries and network returns wake a killed process (for example `JobScheduler` with a network constraint, platform
   API, no new dependency).

## Change #81: 7-day expiry

Prerequisites: none (the issue depends on nothing; the queue of #27 is on `main`). No new dependency. Scope check: the
expiry only keeps the device's own reports longer while there is no network; it adds no capture and stays within
`SCOPE.md` (location telemetry).

### Tiers

| Tier | Change |
| --- | --- |
| Locator domain (`queue` package) | `OfflineQueue.MAX_AGE_MS` becomes 7 days. Nothing else: the age rule (`now - ts > MAX_AGE_MS`), where it runs (`add`, `nextBatch`), order, batches, retries, ids and the 5000 limit are unchanged (issue rule 2). |
| Locator persistence | Not affected: same files, no format change, no migration. Elements already queued under the old limit are simply kept longer; nothing is deleted by the update. |
| Locator UI, adapters, manifest, wiring | Not affected. |
| Locator docs | `apps/locator/README.md`: the two "24 h" mentions become 7 days. |
| `docs/OPERATIONS.md` | Already says «Lo que no se envía en 7 días caduca en la cola» on this branch (functional stage); no code-stage change. |
| Server, agent, CI | Not affected: the issue is `[#79]` locator only; the server contract and retention are unchanged. |

### Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-OFFQUEUE-010 | FR-OFFQUEUE-016, FR-OFFQUEUE-019, FR-OFFQUEUE-011 | Redefined above: `MAX_AGE_MS = 604_800_000L` (7 × 24 × 3 600 000). 167 h and exactly 168 h are kept and sent; 168 h + 1 ms is dropped on `add` and at the start of `nextBatch`. |
| TS-OFFQUEUE-021 | FR-OFFQUEUE-033, FR-OFFQUEUE-022 | `apps/locator/README.md`, "Offline queue": "Elements older than 7 days are discarded" and "reports wait in the queue and expire after 7 days". No "24 h" remains for the queue in the README (`24 h` elsewhere, if any, must not refer to the queue). |
| TS-OFFQUEUE-022 | FR-OFFQUEUE-020 | The JVM tests reach 7 days with `at(...)` on the `VirtualClock` and virtual coroutine time; nothing sleeps. While the clock advances with no network, pending retries fire as attempts that do nothing (TS-OFFQUEUE-015), so advancing a week stays cheap. |

### Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt` | `MAX_AGE_MS = 604_800_000L`. |
| `apps/locator/README.md` | Lines "Elements older than 24 h are discarded" and "expire after 24 h" say 7 days. |

### Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/queue/`.

| File | Test cases | Level |
| --- | --- | --- |
| `DiscardTest.kt` | TC-090 – TC-093 (redefined: `DAY` → `WEEK` in ages and clock steps, test names say 7 days / 168 h), TC-124, TC-125 (one test per row: 167 h, 168 h, 169 h) | integration (JVM), `QueueSender` + `OfflineQueue` + `MockWebServer` |
| `QueueHarness.kt` | — | Adds `const val H = 3_600_000L` and `const val WEEK = 604_800_000L` next to `DAY` (fake example values of the test cases) |
| `apps/locator/README.md`, `docs/OPERATIONS.md` | TC-106, TC-126 | documentation check at review |
| — | TC-108 | the Gradle build command |

TC-067 (`QueueSendTest.kt`, nothing sent until T0+DAY with no address) does not depend on the expiry and stays as is.

### Validation, errors, concurrency, compatibility

Unchanged. Upgrading the app over a queue written by #27 keeps every element; ones that the old build would have
dropped after 24 h and are still under 7 days old are now sent. The 5000-element cap still bounds disk use (at most
5000 small files), so the longer expiry adds no growth beyond what #27 allowed.

### Refactoring

None.

### Manual follow-ups

1. The issue's feature path (airplane mode, one-shot, network back, the point reaches the server) needs the reference
   device with enrolment (#28, #29); checked by hand, see `no-feature-path.md` of the change.

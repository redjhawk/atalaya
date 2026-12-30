@file:OptIn(ExperimentalCoroutinesApi::class)

package com.jorge.locator.tracking

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.ACTIVITY_RECOGNITION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.FakeActivityRecognition
import com.jorge.locator.FakeBatteryMonitor
import com.jorge.locator.FakeConnectivity
import com.jorge.locator.FakeDeviceApiAddress
import com.jorge.locator.FakeDeviceState
import com.jorge.locator.FakeLocationSource
import com.jorge.locator.FakeNotificationSurface
import com.jorge.locator.FakePermissionState
import com.jorge.locator.FakeTrackingLocation
import com.jorge.locator.TrackingEvent
import com.jorge.locator.antitheft.AntiTheftHttp
import com.jorge.locator.antitheft.AntiTheftStore
import com.jorge.locator.antitheft.AntiTheftTracking
import com.jorge.locator.antitheft.NoAntiTheft
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.DISMISSAL
import com.jorge.locator.foreground.LocationServiceCore
import com.jorge.locator.foreground.PREV_JSON
import com.jorge.locator.foreground.StartIntent
import com.jorge.locator.foreground.hiAfter5s
import com.jorge.locator.location.Battery
import com.jorge.locator.location.LastFixCache
import com.jorge.locator.location.Reading
import com.jorge.locator.location.T0
import com.jorge.locator.location.clockAtT0
import com.jorge.locator.queue.DeviceIdStore
import com.jorge.locator.queue.OfflineQueue
import com.jorge.locator.queue.QueueSender
import com.jorge.locator.queue.Recorded
import com.jorge.locator.queue.ScriptedServer
import com.jorge.locator.queue.TelemetryClient
import com.jorge.locator.queue.statusBody
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import java.io.File

// Example values of testcases.md (all fake): a grid of positions that is no real place, about 55.6 m per step.
data class Pos(val lat: Double, val lon: Double)

val P0 = Pos(10.0, 20.0)
val P1 = Pos(10.0005, 20.0)
val P2 = Pos(10.001, 20.0)
val P3 = Pos(10.0015, 20.0)
val P4 = Pos(10.002, 20.0)
val P5 = Pos(10.0025, 20.0)
val P6 = Pos(10.003, 20.0)

/** About 44.5 m from P0. */
val NEAR0 = Pos(10.0004, 20.0)

/** About 44.5 m from P1 and about 100 m from P0. */
val FAR1 = Pos(10.0009, 20.0)

/** The #85 grid of positions about 11 m apart: `NEARk` = (10.0 + 0.0001·k, 20.0); all within 50 m of P0 for k ≤ 4. */
fun near(k: Int) = Pos(10.0 + 0.0001 * k, 20.0)

/** The idle text in reduced tracking (#85). */
const val LOW = "Rastreo reducido: batería baja"

val WITH_PERMISSIONS = arrayOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION, POST_NOTIFICATIONS)
val WITH_RECOGNITION = WITH_PERMISSIONS + ACTIVITY_RECOGNITION

/** The moving request of normal tracking (#112): high accuracy with Play services, at most 5 min, 50 m. */
fun ActiveRequest.isMoving(kind: RequestKind = RequestKind.HIGH): Boolean =
    this.kind == kind && intervalMs <= 300_000L && minDistanceM == 50.0 && minIntervalMs == null

/** The high-accuracy moving request (#112): HIGH, at most 5 min, 50 m. */
fun ActiveRequest.isHigh(): Boolean = isMoving(RequestKind.HIGH)

/** The reduced moving request (#85): the base kind, every 15 min at the fastest, 50 m. */
fun ActiveRequest.isReduced(kind: RequestKind = RequestKind.BALANCED): Boolean =
    this.kind == kind && intervalMs == 900_000L && minIntervalMs == 900_000L && minDistanceM == 50.0

/** The stop-point request (FR-TRACKING-007): every second, no minimum distance; HIGH in normal tracking (#112). */
fun ActiveRequest.isStop(kind: RequestKind = RequestKind.HIGH): Boolean =
    this.kind == kind && intervalMs == 1_000L && minDistanceM == 0.0

/**
 * The request as the #85 cases name it: "reduced" (balanced every 15 min), "moving" (HIGH, normal tracking), "stop"
 * (HIGH in normal tracking, balanced in reduced tracking, #112), or the request itself.
 */
fun ActiveRequest.shape(): String = when {
    isReduced(RequestKind.BALANCED) || isReduced(RequestKind.NETWORK) -> "reduced"
    isStop(RequestKind.HIGH) || isStop(RequestKind.BALANCED) || isStop(RequestKind.NETWORK) -> "stop"
    isMoving(RequestKind.HIGH) || isMoving(RequestKind.NETWORK) -> "moving"
    else -> toString()
}

/**
 * One device running the location service with tracking: the real core, offline queue, sender and device id store
 * over [dir], sending to [server] through a real OkHttp client. Fakes: tracking provider, activity recognition,
 * one-shot source, notification surface, permissions and connectivity. Times in [at] and in the readings are
 * milliseconds after T0.
 */
class TrackingHarness(
    private val test: TestScope,
    val dir: File,
    server: MockWebServer,
    val permissions: FakePermissionState = FakePermissionState(*WITH_RECOGNITION),
    private val playServices: Boolean = true,
    var source: FakeLocationSource = hiAfter5s(),
    prev: String? = PREV_JSON,
    private val withAntiTheft: Boolean = false,
) {
    private val clock = test.clockAtT0()
    val responses = ScriptedServer(clock).also { server.dispatcher = it }
    val connectivity = FakeConnectivity()
    private val address = FakeDeviceApiAddress(server.url("/"))
    val surface = FakeNotificationSurface()

    /** The battery, at B(80, unplugged) unless a case sets it; kept across [restartInNewProcess]. */
    val battery = FakeBatteryMonitor()

    /** The battery and network a sample reports, B(72, unplugged) and mobile unless a case sets it (#86). */
    val deviceState = FakeDeviceState()

    lateinit var tracking: FakeTrackingLocation
        private set
    lateinit var recognition: FakeActivityRecognition
        private set
    lateinit var queue: OfflineQueue
        private set
    private lateinit var core: LocationServiceCore
    private var process = Job()
    private lateinit var scope: CoroutineScope

    /**
     * The real anti-theft state of this process (#146) when built with `withAntiTheft`: saved in [dir], asked to the
     * test server with a real OkHttp client; without network the query fails as an unreachable server does.
     */
    lateinit var antiTheft: AntiTheftTracking
        private set

    /** The result of every notice and connection open this harness ran, in order. */
    val refreshResults = mutableListOf<Boolean>()

    init {
        dir.mkdirs()
        if (prev != null) File(dir, "last.json").writeText(prev)
        open()
    }

    private fun open() {
        process = Job(test.backgroundScope.coroutineContext[Job])
        scope = CoroutineScope(test.backgroundScope.coroutineContext + process)
        queue = OfflineQueue(dir, clock)
        val statusHttp = AntiTheftHttp(OkHttpClient())
        antiTheft = AntiTheftTracking(
            AntiTheftStore(dir),
            { if (connectivity.isAvailable()) address.current()?.let { statusHttp.fetch(it, STATUS_DEVICE) } else null },
            scope,
        )
        val sender = QueueSender(
            queue,
            TelemetryClient(OkHttpClient()),
            DeviceIdStore(dir) { "Móvil de Prueba" },
            address,
            connectivity,
            clock,
            scope,
        )
        sender.start()
        tracking = FakeTrackingLocation(clock)
        recognition = FakeActivityRecognition(available = playServices)
        core = LocationServiceCore(
            source,
            deviceState,
            LastFixCache(dir),
            clock,
            permissions,
            surface,
            scope,
            tracking,
            recognition,
            playServices,
            battery,
            antiTheft = if (withAntiTheft) antiTheft else NoAntiTheft,
            onReport = { sender.enqueue(it) },
            onPoint = { sender.enqueue(it) },
        )
        test.runCurrent()
    }

    fun start(intent: StartIntent?) {
        core.onStart(intent)
        test.runCurrent()
    }

    /** A command asks for a fix (#31). */
    fun requestFix() {
        core.requestFix()
        test.runCurrent()
    }

    fun dismiss() {
        surface.dismissedByPerson()
        start(DISMISSAL)
    }

    /** Android kills the process and restarts the service in a new one over the same files directory. */
    fun restartInNewProcess() {
        close()
        surface.processDied()
        open()
        start(null)
    }

    /** Drops this device's process, so a separate run in the same test starts clean. */
    fun close() {
        process.cancel()
        test.runCurrent()
    }

    /** Moves virtual time to T0+[ms] and runs what is due. */
    fun at(ms: Long) {
        val delta = T0 + ms - clock.nowMs()
        if (delta > 0) test.advanceTimeBy(delta)
        test.runCurrent()
    }

    val nowMs: Long get() = clock.nowMs() - T0

    /** The battery reports [level] % and whether it is [charging]. */
    fun battery(level: Int, charging: Boolean) {
        battery.report(Battery(level, charging))
        test.runCurrent()
    }

    /** The battery stops being readable. */
    fun unreadableBattery() {
        battery.report(null)
        test.runCurrent()
    }

    /** "Reduced moving" (R, #85): boot start at B(80, unplugged); at T0+60000 the battery reports B(14, unplugged). */
    fun reducedMoving() {
        start(BOOT)
        at(60_000)
        battery(14, false)
    }

    /** The open active requests, named by [shape]. */
    fun openShapes(): List<String> = tracking.activeRequests.map { it.shape() }

    fun report(activity: Activity) {
        recognition.report(activity)
        test.runCurrent()
    }

    /** An active reading at [p], read at T0+[readAt] (now by default). */
    fun active(p: Pos, readAt: Long = nowMs, prov: String = "fused", acc: Double = 25.0) =
        active(reading(p, readAt, prov, acc))

    fun active(reading: Reading) {
        tracking.deliver(reading)
        test.runCurrent()
    }

    /** A reading the provider delivers late, to the last active request even when it was closed. */
    fun late(p: Pos, readAt: Long = nowMs) {
        tracking.deliverLate(reading(p, readAt, "fused"))
        test.runCurrent()
    }

    fun passive(p: Pos, readAt: Long = nowMs, prov: String = "gps", acc: Double = 25.0) =
        passive(reading(p, readAt, prov, acc))

    fun passive(reading: Reading) {
        tracking.deliverPassive(reading)
        test.runCurrent()
    }

    fun reading(p: Pos, readAt: Long = nowMs, prov: String = "fused", acc: Double = 25.0) =
        Reading(lat = p.lat, lon = p.lon, acc = acc, prov = prov, timeMs = T0 + readAt)

    /** Moves to T0+[ms] and delivers an active reading at [p] with [acc]. */
    fun activeAt(ms: Long, p: Pos, acc: Double, prov: String = "fused") {
        at(ms)
        active(p, prov = prov, acc = acc)
    }

    fun serverAccs(): List<Double> = serverFixes().map { it.getValue("acc").jsonPrimitive.double }

    /** The kinds of the active requests open now. */
    fun openKinds(): List<RequestKind> = tracking.activeRequests.map { it.kind }

    fun loseNetwork() {
        connectivity.lose()
        test.runCurrent()
    }

    fun networkComesBack() {
        connectivity.comeBack()
        test.runCurrent()
    }

    val requests: List<Recorded> get() = responses.requests.toList()

    /** The fixes of every request the server received, in order. */
    fun serverFixes(): List<JsonObject> = requests.flatMap { it.fixes }

    fun serverLats(): List<Double> = serverFixes().map { it.getValue("lat").jsonPrimitive.double }

    fun serverTs(): List<Long> = serverFixes().map { it.getValue("ts").jsonPrimitive.long }

    fun serverProvs(): List<String> = serverFixes().map { it.getValue("prov").jsonPrimitive.content }

    fun count(): Int = queue.count()

    /** The requests that carry at least one fix. */
    val fixRequests: List<Recorded> get() = requests.filter { it.fixes.isNotEmpty() }

    /** Every sample of every request the server received, in order (#86). */
    fun serverSamples(): List<JsonObject> = requests.flatMap { it.samples }

    /** The `tracking` of every sample the server received, in order. */
    fun serverTrackings(): List<JsonElement?> = serverSamples().map { trackingOf(it) }

    /** The `tracking` of [sample], or null when it has none. */
    fun trackingOf(sample: JsonObject): JsonElement? = sample["tracking"]

    /** Battery B([level], unplugged) both for the tracking mode and for the samples. */
    fun batteryAtStart(level: Int) {
        battery.current = Battery(level, false)
        deviceState.batteryState = Battery(level, false)
    }

    /** The person revokes the location permission (fine and coarse). */
    fun revokeLocation() {
        permissions.granted -= setOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)
        test.runCurrent()
    }

    /** The person grants the location permission again. */
    fun grantLocation() {
        permissions.granted += setOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)
        test.runCurrent()
    }

    /** The virtual times (ms after T0) at which a stop-point request was opened. */
    fun stopOpenedAt(): List<Long> =
        tracking.opened.zip(tracking.openedAtMs).filter { (r, _) -> r.isStop(r.kind) }.map { (_, t) -> t - T0 }

    /** `last.json` as text, or null when it does not exist. */
    fun cache(): String? = File(dir, "last.json").takeIf { it.exists() }?.readText()

    // Anti-theft (#146). Times are milliseconds after T0, as in [at].

    /** The `GET /anti-theft-status/` queries the server received. */
    val statusQueries: Int get() = responses.statusRequests.size

    /** The saved known state, as bytes, or null when there is none. */
    fun savedState(): List<Byte>? = File(dir, "anti-theft.json").takeIf { it.exists() }?.readBytes()?.toList()

    /** Queues the server's next status answer: `200` with `active` true and `ends_at` T0+[endsAt]. */
    fun answerActive(endsAt: Long) =
        responses.answerStatus(statusBody("""{"active": true, "ends_at": ${T0 + endsAt}}"""))

    /** Queues the server's next status answer: `200` with `active` false. */
    fun answerInactive() = responses.answerStatus(statusBody("""{"active": false, "ends_at": null}"""))

    /** Queues the server's next status answer as it is. */
    fun answerStatus(code: Int, body: String) =
        responses.answerStatus(MockResponse().setResponseCode(code).setBody(body))

    /** Every later status query without a queued answer gets `active` true until T0+[endsAt]. */
    fun alwaysActive(endsAt: Long) {
        responses.statusOtherwise = { statusBody("""{"active": true, "ends_at": ${T0 + endsAt}}""") }
    }

    /** An `ANTI_THEFT_CHANGED` reaches the device: its handler runs, as the command channel runs it. */
    fun notice() {
        scope.launch { refreshResults += antiTheft.statusChanged() }
        test.runCurrent()
    }

    /** The command connection opens: the query it makes. */
    fun connectionOpens() {
        scope.launch { refreshResults += antiTheft.refresh() }
        test.runCurrent()
    }

    /** The panel activates until T0+[endsAt]: the server answers so and the notice arrives. */
    fun activate(endsAt: Long) {
        answerActive(endsAt)
        notice()
    }

    /** The panel deactivates: the server answers inactive and the notice arrives. */
    fun deactivate() {
        answerInactive()
        notice()
    }

    /** Whether the only open active request is the high-frequency one of [kind]. */
    fun inHighFrequency(kind: RequestKind = RequestKind.HIGH): Boolean =
        tracking.activeRequests.map { it.isHighFrequency(kind) } == listOf(true)

    /** Whether any high-frequency request was ever opened. */
    fun everHighFrequency(): Boolean = tracking.opened.any { it.isHighFrequency(it.kind) }

    /** The closed requests so far. */
    fun closedCount(): Int = tracking.events.count { it is TrackingEvent.Closed }

    /** The `state` of every sample's `tracking` the server received, in order. */
    fun serverStates(): List<String?> =
        serverTrackings().map { (it as? JsonObject)?.get("state")?.jsonPrimitive?.content }
}

/** The device name of the anti-theft status route in the harness (fake). */
const val STATUS_DEVICE = "device-example-1"

/** The high-frequency request (#146): 30 s, no minimum distance, no minimum interval; HIGH with Play services. */
fun ActiveRequest.isHighFrequency(kind: RequestKind = RequestKind.HIGH): Boolean =
    this.kind == kind && (kind == RequestKind.HIGH || kind == RequestKind.GPS) && intervalMs == 30_000L &&
        minDistanceM == 0.0 && minIntervalMs == null

/** Rules shared by the tracking tests: a temporary folder for the files directory and the local test server. */
abstract class TrackingTestBase {
    @get:Rule
    val tmp = TemporaryFolder()

    @get:Rule
    val server = MockWebServer()

    /** One device, started from T0. */
    fun TestScope.device(
        permissions: Array<String> = WITH_RECOGNITION,
        playServices: Boolean = true,
        source: FakeLocationSource = hiAfter5s(),
        antiTheft: Boolean = false,
    ) = TrackingHarness(
        this,
        tmp.newFolder(),
        server,
        FakePermissionState(*permissions),
        playServices,
        source,
        withAntiTheft = antiTheft,
    )

    /** One run in its own virtual time starting at T0, returning what [block] observed; a case may have several. */
    fun <T> run(block: TestScope.() -> T): T {
        var outcome: Result<T>? = null
        runTest { outcome = Result.success(block()) }
        return outcome!!.getOrThrow()
    }
}

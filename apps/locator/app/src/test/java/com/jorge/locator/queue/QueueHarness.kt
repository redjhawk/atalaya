@file:OptIn(ExperimentalCoroutinesApi::class)

package com.jorge.locator.queue

import com.jorge.locator.FakeConnectivity
import com.jorge.locator.FakeDeviceApiAddress
import com.jorge.locator.location.Battery
import com.jorge.locator.location.Clock
import com.jorge.locator.location.Fix
import com.jorge.locator.location.Network
import com.jorge.locator.location.Report
import com.jorge.locator.location.Sample
import com.jorge.locator.location.T0
import com.jorge.locator.location.clockAtT0
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import okhttp3.mockwebserver.SocketPolicy
import java.io.File
import java.net.ServerSocket
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.CopyOnWriteArrayList

// Example values of testcases.md (all fake). T0 comes from the one-shot harness.
const val H = 3_600_000L
const val DAY = 86_400_000L
const val WEEK = 604_800_000L
const val DEVICE_NAME = "Móvil de Prueba"
const val UUID = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"
val CLIENT_ID_RULE = Regex("^[A-Za-z0-9_-]{1,64}$")
val DEVICE_ID_RULE = Regex("^[a-z0-9][a-z0-9-]{0,63}$")

val R1 = Report(
    Fix(lat = 1.234567, lon = 2.345678, acc = 4.5, ts = 999_999_990_000L, prov = "gps"),
    Sample(ts = 1_000_000_000_000L, battery = Battery(72, false), network = Network("mobile", -90)),
)
val R2 = Report(null, Sample(ts = 1_000_000_001_000L, battery = Battery(33, true), network = Network("wifi", -60)))
val R3 = Report(
    Fix(lat = -1.5, lon = -2.5, acc = 20.0, ts = 1_000_000_002_000L, prov = "network"),
    Sample(ts = 1_000_000_002_000L, battery = Battery(50, false), network = Network("none")),
)

// Wire forms of the example reports, without client ids.
const val R1_FIX_JSON = """{"lat":1.234567,"lon":2.345678,"acc":4.5,"ts":999999990000,"prov":"gps"}"""
const val R1_SAMPLE_JSON =
    """{"ts":1000000000000,"battery":{"level":72,"charging":false},"network":{"type":"mobile","signal":-90}}"""
const val R2_SAMPLE_JSON =
    """{"ts":1000000001000,"battery":{"level":33,"charging":true},"network":{"type":"wifi","signal":-60}}"""

/** A filler report; the fix's [lon] and the sample's battery [level] tell reports with equal times apart. */
fun report(
    ts: Long,
    withFix: Boolean = true,
    sampleTs: Long = ts,
    lon: Double = 2.0,
    level: Int = 50,
): Report = Report(
    if (withFix) Fix(lat = 1.0, lon = lon, acc = 5.0, ts = ts, prov = "gps") else null,
    Sample(ts = sampleTs, battery = Battery(level, false), network = Network("mobile", -80)),
)

/** The wire form of a fix or sample without its client id, for comparing values. */
fun JsonObject.withoutId(): JsonObject = JsonObject(filterKeys { it != "id" })

fun json(text: String): JsonElement = Json.parseToJsonElement(text)

/** One request the test server received. */
class Recorded(val path: String, val body: JsonObject, val atMs: Long) {
    val fixes: List<JsonObject> get() = items("fixes")
    val samples: List<JsonObject> get() = items("samples")
    val fixIds: List<String> get() = fixes.map { it.getValue("id").jsonPrimitive.content }
    val sampleIds: List<String> get() = samples.map { it.getValue("id").jsonPrimitive.content }
    val ids: List<String> get() = fixIds + sampleIds
    val fixTs: List<Long> get() = fixes.map { it.getValue("ts").jsonPrimitive.long }
    val sampleTs: List<Long> get() = samples.map { it.getValue("ts").jsonPrimitive.long }

    private fun items(key: String): List<JsonObject> = body[key]?.jsonArray?.map { it.jsonObject }.orEmpty()
}

typealias Answer = (Recorded) -> MockResponse

/** Echo 200: lists every id of the request, as the server contract says. */
val echo: Answer = { confirm(it.fixIds, it.sampleIds) }

fun confirm(fixIds: List<String>, sampleIds: List<String>): MockResponse {
    val body = buildJsonObject {
        put("fixes", JsonArray(fixIds.map { JsonPrimitive(it) }))
        put("samples", JsonArray(sampleIds.map { JsonPrimitive(it) }))
    }
    return MockResponse().setResponseCode(200).setBody(body.toString())
}

fun status(code: Int, body: String = ""): Answer = { MockResponse().setResponseCode(code).setBody(body) }

/** A `200` status answer with [json] as body, as the contract's section 1 sends it. */
fun statusBody(json: String): MockResponse =
    MockResponse().setResponseCode(200).setHeader("Content-Type", "application/json").setBody(json)

/** Reads the whole request, then closes without answering. */
val cut: Answer = { MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AFTER_REQUEST) }

/** Records every request with the injected clock and answers from a script, then [otherwise]. */
class ScriptedServer(private val clock: Clock) : Dispatcher() {
    val requests = CopyOnWriteArrayList<Recorded>()
    private val script = ConcurrentLinkedQueue<Answer>()

    @Volatile
    var otherwise: Answer = echo

    fun answer(vararg answers: Answer) {
        script += answers
    }

    /** Every `GET /anti-theft-status/{device}` received (#146): kept apart from [requests]. */
    val statusRequests = CopyOnWriteArrayList<RecordedRequest>()
    private val statusScript = ConcurrentLinkedQueue<MockResponse>()

    /** The answer to a status query when [answerStatus] has none queued: inactive by default. */
    @Volatile
    var statusOtherwise: () -> MockResponse = { statusBody("""{"active": false, "ends_at": null}""") }

    fun answerStatus(vararg answers: MockResponse) {
        statusScript += answers
    }

    override fun dispatch(request: RecordedRequest): MockResponse {
        if (request.path.orEmpty().startsWith("/anti-theft-status/")) {
            statusRequests += request
            return statusScript.poll() ?: statusOtherwise()
        }
        val text = request.body.readUtf8()
        val body = runCatching { json(text).jsonObject }.getOrElse { JsonObject(emptyMap()) }
        val recorded = Recorded(request.path.orEmpty(), body, clock.nowMs())
        requests += recorded
        return (script.poll() ?: otherwise)(recorded)
    }
}

/** A loopback address where nothing listens: connections are refused. */
fun refusedAddress(): HttpUrl {
    val port = ServerSocket(0).use { it.localPort }
    return "http://127.0.0.1:$port/".toHttpUrl()
}

/**
 * The real queue, sender and device id store over [dir], sending to [server] through a real OkHttp client, with fake
 * connectivity, address and device name and the virtual-time clock. Starts at T0 with network and the address
 * configured. Each open sender runs in its own child job, cancelled to "close" it before reopening.
 */
class QueueHarness(private val test: TestScope, val dir: File, val server: MockWebServer) {
    val clock: Clock = test.clockAtT0()
    val responses = ScriptedServer(clock).also { server.dispatcher = it }
    val connectivity = FakeConnectivity(wifiName = "EXAMPLE-SSID")
    val address = FakeDeviceApiAddress(server.url("/"))
    var deviceName: String = DEVICE_NAME

    lateinit var queue: OfflineQueue
        private set
    lateinit var sender: QueueSender
        private set
    private var job: Job? = null

    val requests: List<Recorded> get() = responses.requests.toList()

    init {
        open()
    }

    /** "Reopened": a new queue, store and sender over the same directory. */
    fun reopen() {
        job?.cancel()
        open()
    }

    private fun open() {
        val child = Job(test.backgroundScope.coroutineContext[Job])
        job = child
        queue = OfflineQueue(dir, clock)
        sender = QueueSender(
            queue,
            TelemetryClient(okhttp3.OkHttpClient()),
            DeviceIdStore(dir) { deviceName },
            address,
            connectivity,
            clock,
            CoroutineScope(test.backgroundScope.coroutineContext + child),
        )
        sender.start()
        test.runCurrent()
    }

    fun enqueue(vararg reports: Report) {
        reports.forEach { sender.enqueue(it) }
        test.runCurrent()
    }

    /** Moves the clock and the virtual time to [ms] and runs what is due. */
    fun at(ms: Long) {
        val wait = ms - clock.nowMs()
        if (wait > 0) test.advanceTimeBy(wait)
        test.runCurrent()
    }

    fun loseNetwork() {
        connectivity.lose()
        test.runCurrent()
    }

    fun networkComesBack() {
        connectivity.comeBack()
        test.runCurrent()
    }

    fun count(): Int = queue.count()
}

/** Rules shared by the queue tests: a temporary folder for the app's files directory and the local test server. */
abstract class QueueTestBase {
    @get:Rule
    val tmp = TemporaryFolder()

    @get:Rule
    val server = MockWebServer()

    /** Runs [block] on a harness over the folder `files` (the app's files directory), starting at T0. */
    fun queueTest(block: QueueHarness.() -> Unit) = runTest {
        QueueHarness(this, tmp.newFolder("files"), server).block()
    }
}

fun List<JsonObject>.withoutIds(): JsonArray = buildJsonArray { this@withoutIds.forEach { add(it.withoutId()) } }

/** The reports of a full queue (TC-094): report i has fix `ts` T0−5000000+2000·i and sample `ts` that plus 1000. */
fun fullQueueReports(): List<Report> = (0 until 2500).map { i ->
    val ts = T0 - 5_000_000L + 2_000L * i
    report(ts = ts, sampleTs = ts + 1_000L)
}

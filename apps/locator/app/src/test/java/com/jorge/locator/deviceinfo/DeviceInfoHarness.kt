// Fake example values only: device dev-a, request 9, command 12, IMEI 000000000000000, ICCID 8900000000000000000,
// number +15555550101, clock 1700000000000.
// Not automated here (see testcases.md): the parent's TC-001 to TC-067 are server or browser cases; this
// component's cases start at TC-101.
package com.jorge.locator.deviceinfo

import com.jorge.locator.FakeConnectivity
import com.jorge.locator.commands.ChannelState
import com.jorge.locator.commands.CommandChannel
import com.jorge.locator.commands.CommandExecutor
import com.jorge.locator.commands.CommandHttp
import com.jorge.locator.commands.DoneCommands
import com.jorge.locator.commands.FakeScheduler
import com.jorge.locator.commands.ServerSide
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.WebSocket
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import java.io.Closeable
import java.io.File
import java.nio.file.Files
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

const val DEVICE = "dev-a"
const val REPLIES_PATH = "/device-info/dev-a/replies"
const val IMEI = "000000000000000"
const val ICCID = "8900000000000000000"
const val NUMBER = "+15555550101"
const val OPERATOR = "Operador de ejemplo"

/** Header the fake identity hook of the shared client adds; proves the request went through that client. */
const val IDENTITY_HEADER = "X-Example-Identity"
const val IDENTITY_VALUE = "example-identity"

const val STORED_REPLY =
    """{"id":4,"request_id":9,"activation_id":7,"received_at":1700000060000,"battery":{"level":57,"charging":true},""" +
        """"network":{"type":"mobile","generation":"4G"},"operator":"Operador de ejemplo",""" +
        """"sim":{"inserted":true,"iccid":"8900000000000000000","number":"+15555550101"},"imei":"000000000000000"}"""

fun deviceInfoCommand(id: Long = 12, requestId: String = "9", status: String = "sent") =
    """{"id":$id,"type":"REQUEST_DEVICE_INFO","request_id":$requestId,"status":"$status","created_at":1700000000000}"""

fun otherCommand(id: Long, type: String) = """{"id":$id,"type":"$type","status":"sent","created_at":1700000000000}"""

fun stored(code: Int = 201): MockResponse =
    MockResponse().setResponseCode(code).setHeader("Content-Type", "application/json").setBody(STORED_REPLY)

fun plain(code: Int, body: String): MockResponse =
    MockResponse().setResponseCode(code).setHeader("Content-Type", "text/plain").setBody(body)

/** A source whose data the test sets; a datum named in [throwing] throws when read. */
class FakeSource(
    var batteryLevel: Int? = 57,
    var charging: Boolean? = true,
    var networkType: String? = "mobile",
    var generation: String? = "4G",
    var operator: String? = OPERATOR,
    var simInserted: Boolean? = true,
    var iccid: String? = ICCID,
    var number: String? = NUMBER,
    var imei: String? = IMEI,
) : DeviceInfoSource {
    val throwing = mutableSetOf<String>()
    var throwEverything = false
    val reads = AtomicInteger()

    private fun <T> read(name: String, value: T): T {
        reads.incrementAndGet()
        if (throwEverything || name in throwing) throw IllegalStateException("example failure")
        return value
    }

    override fun batteryLevel() = read("batteryLevel", batteryLevel)

    override fun charging() = read("charging", charging)

    override fun networkType() = read("networkType", networkType)

    override fun generation() = read("generation", generation)

    override fun operator() = read("operator", operator)

    override fun simInserted() = read("simInserted", simInserted)

    override fun iccid() = read("iccid", iccid)

    override fun number() = read("number", number)

    override fun imei() = read("imei", imei)

    companion object {
        fun nothing() = FakeSource(null, null, null, null, null, null, null, null, null)
    }
}

/** The device API: command routes as `CommandChannelTest`'s, plus the reply route and telemetry. */
class InfoApi : Dispatcher() {
    val connections = LinkedBlockingQueue<MockResponse>()
    val pendingAnswers = LinkedBlockingQueue<MockResponse>()
    val replyAnswers = LinkedBlockingQueue<MockResponse>()
    val pendingRequests = LinkedBlockingQueue<RecordedRequest>()
    val ackBodies = LinkedBlockingQueue<String>()
    val replies = CopyOnWriteArrayList<RecordedRequest>()
    val replyBodies = CopyOnWriteArrayList<String>()
    val all = CopyOnWriteArrayList<String>()

    override fun dispatch(request: RecordedRequest): MockResponse {
        val path = request.path.orEmpty()
        all += "${request.method} $path"
        return when {
            path.startsWith("/ws/") -> connections.poll() ?: MockResponse().setResponseCode(503)
            request.method == "POST" && path.endsWith("/ack") -> {
                ackBodies += request.body.readUtf8()
                MockResponse().setBody("{}")
            }
            request.method == "GET" && path.startsWith("/commands/") -> {
                pendingRequests += request
                pendingAnswers.poll() ?: MockResponse().setBody("""{"commands":[]}""")
            }
            request.method == "POST" && path.startsWith("/device-info/") -> {
                replyBodies += request.body.readUtf8()
                replies += request
                replyAnswers.poll() ?: stored(201)
            }
            else -> MockResponse().setResponseCode(404)
        }
    }

    fun nextAck(): String? = ackBodies.poll(5, TimeUnit.SECONDS)
}

/** The real [CommandChannel] with the real [DeviceInfo] over the real [DeviceInfoHttp], against a local server. */
class InfoRig(timeoutMs: Long = 5_000) : Closeable {
    val dir: File = Files.createTempDirectory("device-info").toFile()
    val server = MockWebServer()
    val api = InfoApi()
    val source = FakeSource()
    val fixes = AtomicInteger()
    val http: OkHttpClient = OkHttpClient.Builder()
        .addInterceptor { it.proceed(it.request().newBuilder().header(IDENTITY_HEADER, IDENTITY_VALUE).build()) }
        .build()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val scheduler = FakeScheduler()
    val connectivity = FakeConnectivity()
    val acks = CommandHttp(http)
    var url: HttpUrl
    var replyUrl: HttpUrl?
    var replyDevice: String? = DEVICE
    val client = DeviceInfoHttp(http, timeoutMs)
    val handler: DeviceInfo
    val channel: CommandChannel
    private val sides = mutableListOf<ServerSide>()

    @Volatile
    var executor: CommandExecutor = CommandExecutor {
        fixes.incrementAndGet()
        true
    }

    init {
        server.dispatcher = api
        server.start()
        url = server.url("/")
        replyUrl = url
        handler = DeviceInfo(source, client, { replyUrl }, { replyDevice })
        channel = CommandChannel(http, { url }, { DEVICE }, connectivity, scheduler, scope, acks, DoneCommands(dir))
        channel.executor = CommandExecutor { executor.requestLocation() }
        channel.deviceInfo = handler
    }

    /** Opens the command connection and waits for its pending query. */
    fun connect(): Pair<ServerSide, WebSocket> {
        val side = ServerSide().also { sides += it }
        api.connections += MockResponse().withWebSocketUpgrade(side)
        channel.start()
        val socket = side.socket()
        waitFor { channel.state == ChannelState.CONNECTED }
        api.pendingRequests.poll(5, TimeUnit.SECONDS) ?: error("no pending query")
        return side to socket
    }

    /** No server listens on the reply address. */
    fun refuseReplies() {
        val dead = MockWebServer()
        dead.start()
        replyUrl = dead.url("/")
        dead.shutdown()
    }

    override fun close() {
        channel.stop()
        sides.flatMap { it.all }.forEach { runCatching { it.close(1001, null) } }
        scope.cancel()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        server.shutdown()
        dir.deleteRecursively()
    }
}

fun <T> infoTest(timeoutMs: Long = 5_000, body: InfoRig.() -> T): T = InfoRig(timeoutMs).use { it.body() }

fun waitFor(condition: () -> Boolean) {
    val until = System.currentTimeMillis() + 5_000
    while (!condition()) {
        check(System.currentTimeMillis() < until) { "timed out" }
        Thread.sleep(10)
    }
}

/** A JSON body with `null` values and then empty objects removed: the contract reads absent as `null`. */
fun normalized(body: String): JsonElement = prune(Json.parseToJsonElement(body)) ?: JsonObject(emptyMap())

private fun prune(element: JsonElement): JsonElement? = when (element) {
    is JsonNull -> null
    is JsonObject -> JsonObject(element.mapNotNull { (k, v) -> prune(v)?.let { k to it } }.toMap())
        .takeIf { it.isNotEmpty() }
    else -> element
}

/** Unit tests run from the app module directory. */
fun locatorFile(path: String): File =
    listOf(File(path), File("apps/locator/app/$path"), File("apps/locator/${path.removePrefix("../")}"))
        .first { it.exists() }

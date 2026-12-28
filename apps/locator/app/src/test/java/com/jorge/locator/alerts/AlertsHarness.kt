package com.jorge.locator.alerts

import com.jorge.locator.FakeClock
import com.jorge.locator.FakeConnectivity
import com.jorge.locator.commands.ChannelState
import com.jorge.locator.commands.CommandChannel
import com.jorge.locator.commands.CommandHttp
import com.jorge.locator.commands.DeviceApi
import com.jorge.locator.commands.DoneCommands
import com.jorge.locator.commands.FakeScheduler
import com.jorge.locator.commands.ServerSide
import com.jorge.locator.kiosk.DeviceZone
import com.jorge.locator.location.Clock
import com.jorge.locator.location.Fix
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import okhttp3.OkHttpClient
import okhttp3.WebSocket
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import okhttp3.mockwebserver.SocketPolicy
import java.io.File
import java.time.ZoneId
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

// Fake example values only (testcases.md): device `device-example-1` named "Móvil de ejemplo", numbers
// `+34600000000`, `+33600000000`, `+34611111111`, location 40.0, -3.0, activation 7, times from 1700000000000.

const val ALERTS_DEVICE = "device-example-1"
const val DEVICE_NAME = "Móvil de ejemplo"

val NUM_A = AlertNumber("Ejemplo A", "+34600000000")
val NUM_B = AlertNumber("Ejemplo B", "+33600000000")
val NUM_C = AlertNumber("Ejemplo C", "+34611111111")

/** The contract's times: ACTIVATED at [ACT_AT], RENEWED at [REN_AT], which ends the activation at [ENDS_AT]. */
const val ACT_AT = 1_700_000_000_000L
const val REN_AT = 1_700_000_300_000L
const val ENDS_AT = 1_700_003_900_000L
const val HOUR_MS = 3_600_000L

val MADRID: ZoneId = ZoneId.of("Europe/Madrid")

/** A pending event as the server lists it. */
fun ev(type: String, at: Long, activation: Long = 7): String = """{"activation_id":$activation,"type":"$type","at":$at}"""

/** A route 1 body. */
fun queryJson(
    pending: List<String> = emptyList(),
    numbers: List<AlertNumber> = listOf(NUM_A, NUM_B),
    activation: Long? = 7,
    active: Boolean = true,
    endsAt: Long? = ENDS_AT,
    name: String = DEVICE_NAME,
): String {
    val nums = numbers.joinToString(",") { """{"name":"${it.name}","number":"${it.number}"}""" }
    return """{"device_name":"$name","activation_id":$activation,"active":$active,"ends_at":$endsAt,""" +
        """"numbers":[$nums],"pending":[${pending.joinToString(",")}]}"""
}

fun json(body: String): MockResponse = MockResponse().setHeader("Content-Type", "application/json").setBody(body)

fun status(code: Int, body: String = ""): MockResponse = MockResponse().setResponseCode(code).setBody(body)

/** The contract's `200` answer of route 2. */
const val RESULT_RESPONSE =
    """{"type":"ACTIVATED","at":1700000000000,"recipients":[{"name":"Ejemplo A","number":"+34600000000",""" +
        """"sms":{"status":"sent","at":1700000004000,"reason":null},"call":{"status":"pending","at":null,"reason":null}}]}"""

/** One POST of a result as the server received it, with the code it was answered. */
class Post(val body: String, val code: Int) {
    val tree: JsonObject = Json.parseToJsonElement(body).jsonObject
    val activationId: Long = tree.getValue("activation_id").jsonPrimitive.long
    val type: String = tree.getValue("type").jsonPrimitive.content
    val at: Long = tree.getValue("at").jsonPrimitive.long
    val results: List<JsonObject> = tree.getValue("results").jsonArray.map { it.jsonObject }

    /** `"<key> <number>"` for every status of the body, e.g. `sms +34600000000`. */
    val labels: List<String> = results.flatMap { r ->
        listOf("sms", "call").filter { it in r }.map { "$it ${r.getValue("number").jsonPrimitive.content}" }
    }
}

/**
 * The device API: route 1 answered from [queryAnswers] (else [queryDefault]), route 2 from [postAnswers] (else
 * [postDefault]), the command routes by [commands]. [timeline] is shared with the fakes.
 */
class AlertsServer(val timeline: MutableList<String>) : Dispatcher() {
    val commands = DeviceApi()
    val queryAnswers = LinkedBlockingQueue<MockResponse>()
    val queries = CopyOnWriteArrayList<RecordedRequest>()
    val postAnswers = LinkedBlockingQueue<MockResponse>()
    val posts = CopyOnWriteArrayList<Post>()
    val postRequests = CopyOnWriteArrayList<RecordedRequest>()

    @Volatile
    var queryDefault: () -> MockResponse = { status(503, "database unavailable\n") }

    @Volatile
    var postDefault: () -> MockResponse = { json(RESULT_RESPONSE) }

    override fun dispatch(request: RecordedRequest): MockResponse {
        val path = request.path.orEmpty()
        return when {
            request.method == "GET" && path.startsWith("/anti-theft-alerts/") -> {
                queries += request
                timeline += "query"
                queryAnswers.poll() ?: queryDefault()
            }
            request.method == "POST" && path == "/anti-theft-alerts/$ALERTS_DEVICE/results" -> {
                postRequests += request
                val answer = postAnswers.poll() ?: postDefault()
                val code = if (answer.socketPolicy != SocketPolicy.KEEP_OPEN) {
                    0
                } else {
                    answer.status.split(' ').getOrNull(1)?.toIntOrNull() ?: 0
                }
                val post = Post(request.body.readUtf8(), code)
                posts += post
                post.labels.forEach { timeline += "post $it" }
                answer
            }
            else -> commands.dispatch(request)
        }
    }

    /** The posts answered `200`. */
    val stored: List<Post>
        get() = posts.filter { it.code == 200 }

    /** Every status posted for the event, by number then key, the later one winning. */
    fun merged(type: String, at: Long, activation: Long = 7): Map<String, Map<String, JsonElement>> {
        val out = linkedMapOf<String, MutableMap<String, JsonElement>>()
        posts.filter { it.type == type && it.at == at && it.activationId == activation }.forEach { p ->
            p.results.forEach { r ->
                val into = out.getOrPut(r.getValue("number").jsonPrimitive.content) { linkedMapOf() }
                r.forEach { (k, v) -> into[k] = v }
            }
        }
        return out
    }
}

/** Records every SMS; [script] decides the outcome per number, default `Sent` at the clock time. */
class FakeSms(private val clock: FakeClock, private val timeline: MutableList<String>) : SmsSender {
    val sent = CopyOnWriteArrayList<Pair<String, String>>()
    val script = mutableMapOf<String, () -> SendOutcome>()

    @Volatile
    var throwSecurity = false

    override fun send(number: String, text: String): SendOutcome {
        sent += number to text
        timeline += "sms $number"
        if (throwSecurity) throw SecurityException("SEND_SMS not granted")
        return script[number]?.invoke() ?: SendOutcome.Sent(clock.nowMs)
    }

    val numbers: List<String>
        get() = sent.map { it.first }

    /** The alert word of each SMS, in order. */
    val words: List<String>
        get() = sent.map { (_, text) -> alertWord(text) }
}

fun alertWord(text: String): String =
    listOf("DESACTIVADO", "ACTIVADO", "RENOVADO", "TERMINADO").firstOrNull { it in text } ?: "?"

/** Records every dial with its clock time and every hang-up; [script] decides the outcome per number. */
class FakeDialer(private val clock: FakeClock, private val timeline: MutableList<String>) : Dialer {
    val dials = CopyOnWriteArrayList<Pair<String, Long>>()
    val hangUps = CopyOnWriteArrayList<Long>()
    val script = mutableMapOf<String, () -> DialOutcome>()

    /** Runs inside [dial] before it answers; lets a test hold a round or look at the call policy. */
    @Volatile
    var beforeDial: (String) -> Unit = {}

    @Volatile
    var throwSecurity = false

    @Volatile
    var hangUpThrows = false

    override fun dial(number: String): DialOutcome {
        dials += number to clock.nowMs
        timeline += "dial $number"
        beforeDial(number)
        if (throwSecurity) throw SecurityException("CALL_PHONE not granted")
        return script[number]?.invoke() ?: DialOutcome.Dialing(clock.nowMs)
    }

    override fun hangUp() {
        hangUps += clock.nowMs
        timeline += "hangup"
        if (hangUpThrows) throw SecurityException("ANSWER_PHONE_CALLS not granted")
    }

    val numbers: List<String>
        get() = dials.map { it.first }
}

/** Moves the fake clock to the target at once: no real time passes. */
class FakePause(private val clock: FakeClock) : Pause {
    val targets = CopyOnWriteArrayList<Long>()

    override suspend fun until(clock: Clock, atMs: Long) {
        targets += atMs
        this.clock.nowMs = maxOf(this.clock.nowMs, atMs)
    }
}

class FakeEndAlarm : EndAlarm {
    val arms = CopyOnWriteArrayList<Long>()
    var cancels = 0
        private set

    override fun arm(atMs: Long) {
        arms += atMs
    }

    override fun cancel() {
        cancels++
    }
}

class RecordingGuard : AlertCallGuard {
    val calls = CopyOnWriteArrayList<String>()

    override fun allow(number: String) {
        calls += "allow $number"
    }

    override fun clear() {
        calls += "clear"
    }
}

/**
 * One device: the real engine, store, HTTP client and command channel against a local [server]. [restart] is a new
 * process: a new engine over the same store, same fakes.
 */
class AlertsRig(val dir: File, start: Long = ACT_AT + 1_000) {
    val timeline: MutableList<String> = CopyOnWriteArrayList()
    val clock = FakeClock(start)

    @Volatile
    var zone: ZoneId = MADRID

    @Volatile
    var fix: Fix? = Fix(40.0, -3.0, 12.4, start - 60_000, "fused")
    val sms = FakeSms(clock, timeline)
    val dialer = FakeDialer(clock, timeline)
    val pause = FakePause(clock)
    val alarm = FakeEndAlarm()
    var guard: AlertCallGuard = RecordingGuard()
    val api = AlertsServer(timeline)
    val server = MockWebServer()
    private val http = OkHttpClient.Builder().readTimeout(2, TimeUnit.SECONDS).build()
    private val scopes = mutableListOf<CoroutineScope>()
    private var built: AlertEngine? = null

    val url: okhttp3.HttpUrl = run {
        server.dispatcher = api
        server.start()
        server.url("/")
    }

    val store: AlertStore
        get() = AlertStore(dir)

    val engine: AlertEngine
        get() = built ?: build().also { built = it }

    private fun build(): AlertEngine {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default).also { scopes += it }
        return AlertEngine(
            clock = clock,
            zone = DeviceZone { zone },
            lastFix = LastFix { fix },
            sms = sms,
            dialer = dialer,
            pause = pause,
            api = HttpAlertsApi(AlertsHttp(http), { url }, { ALERTS_DEVICE }),
            store = AlertStore(dir),
            scope = scope,
            endAlarm = alarm,
            guard = guard,
        )
    }

    fun restart() {
        built = null
    }

    /** Answers the next query with [body]. */
    fun answer(body: String) {
        api.queryAnswers += json(body)
    }

    /** One query, then waits until its alerts and flushes are done; returns whether it was a `200`. */
    fun reload(): Boolean = runBlocking {
        val ok = engine.reload()
        engine.awaitIdle()
        ok
    }

    fun started() = runBlocking {
        engine.onServiceStarted()
        engine.awaitIdle()
    }

    fun network() = runBlocking {
        engine.networkAvailable()
        engine.awaitIdle()
    }

    fun endDue() = runBlocking {
        engine.onEndDue()
        engine.awaitIdle()
    }

    fun close() {
        scopes.forEach { it.cancel() }
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        runCatching { server.shutdown() }
    }
}

/** The real command channel with the engine of [rig] as its anti-theft handler. */
class AlertsChannelRig(dir: File, val rig: AlertsRig) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val http = OkHttpClient()
    val scheduler = FakeScheduler()
    private val sides = mutableListOf<ServerSide>()
    val channel = CommandChannel(
        http,
        { rig.url },
        { ALERTS_DEVICE },
        FakeConnectivity(),
        scheduler,
        scope,
        CommandHttp(http),
        DoneCommands(dir),
    )

    init {
        channel.antiTheft = rig.engine
    }

    fun accept(): ServerSide = ServerSide().also {
        sides += it
        rig.api.commands.connections += MockResponse().withWebSocketUpgrade(it)
    }

    fun connected(): Pair<ServerSide, WebSocket> {
        val side = accept()
        channel.start()
        val socket = side.socket()
        waitFor { channel.state == ChannelState.CONNECTED }
        return side to socket
    }

    fun close() {
        channel.stop()
        sides.flatMap { it.all }.forEach { runCatching { it.close(1001, null) } }
        scope.cancel()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
    }
}

fun reloadCommand(id: Long, type: String = "RELOAD_ANTI_THEFT"): String =
    """{"id":$id,"type":"$type","status":"sent","created_at":1700000001000}"""

fun waitFor(condition: () -> Boolean) {
    val until = System.currentTimeMillis() + 5_000
    while (!condition()) {
        check(System.currentTimeMillis() < until) { "timed out" }
        Thread.sleep(10)
    }
}

/** A status object literal. */
fun st(status: String, at: Long?, reason: String?): JsonElement =
    Json.parseToJsonElement("""{"status":"$status","at":$at,"reason":${reason?.let { "\"$it\"" }}}""")

val OFFLINE: JsonElement = st("not_sent_offline", null, null)

fun tree(text: String): JsonElement = Json.parseToJsonElement(text)

fun JsonElement.asArray(): JsonArray = jsonArray

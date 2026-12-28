package com.jorge.locator.calls

import com.jorge.locator.FakeClock
import com.jorge.locator.FakeConnectivity
import com.jorge.locator.commands.ChannelState
import com.jorge.locator.commands.CommandChannel
import com.jorge.locator.commands.CommandExecutor
import com.jorge.locator.commands.CommandHttp
import com.jorge.locator.commands.DeviceApi
import com.jorge.locator.commands.DoneCommands
import com.jorge.locator.commands.FakeScheduler
import com.jorge.locator.commands.ServerSide
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.WebSocket
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

// Fake example values only: device `device-example-1`, numbers `+34600000001`, `+15555550101`, command ids 1..N.

const val CALLS_DEVICE = "device-example-1"

/** A fixed instant, 1 January 2026 00:00 UTC. */
const val T0 = 1_767_225_600_000L

const val POLICY_FILE = "call-policy.json"

const val WINDOW_FILE = "emergency-window.txt"

val A = CallVerdict.ALLOW
val B = CallVerdict.BLOCK

fun policy(mode: CallMode, vararg numbers: String, region: String = "ES") = CallPolicy(mode, numbers.toList(), region)

/** The device contacts: [entries] are the agenda numbers; [reads] counts every read; [failing] makes a read throw. */
class FakeContactBook(vararg numbers: String) : ContactBook {
    val entries = CopyOnWriteArrayList(numbers.toList())
    val reads = AtomicInteger()

    @Volatile
    override var readable: Boolean = true

    @Volatile
    var failing: Boolean = false

    override fun numbers(): List<String> {
        reads.incrementAndGet()
        if (failing) throw IllegalStateException("agenda unreadable")
        return entries.toList()
    }
}

/** Recognises `112` and `911` (spaces and a `tel:` prefix ignored) plus whatever is in [extra]. */
class FakeEmergencyNumbers : EmergencyNumbers {
    val extra = CopyOnWriteArrayList<String>()

    override fun isEmergency(number: String): Boolean {
        val bare = number.removePrefix("tel:").replace(" ", "")
        return bare in setOf("112", "911") || number in extra
    }
}

class FakeRole(@Volatile var isHeld: Boolean = true) : CallRole {
    override fun held(): Boolean = isHeld
}

/**
 * One device's screener over the private storage [dir]. [policy] is saved before the screener is built (null saves
 * nothing). [recreate] is a new process: a new screener over the same storage, same fakes.
 */
class CallsRig(val dir: File, policy: CallPolicy? = CallPolicy.DEFAULT) {
    val contacts = FakeContactBook()
    val emergency = FakeEmergencyNumbers()
    val role = FakeRole()
    val clock = FakeClock(T0)

    init {
        policy?.let { CallPolicyStore(dir).save(it) }
    }

    var screener: CallScreener = build()
        private set

    private fun build() = CallScreener(CallPolicyStore(dir), contacts, emergency, role, clock, ReturnWindowStore(dir))

    fun recreate() {
        screener = build()
    }

    val policyFile: File
        get() = File(dir, POLICY_FILE)

    val windowFile: File
        get() = File(dir, WINDOW_FILE)

    /** The names of the files in the private storage, sorted. */
    fun storage(): List<String> = filesUnder(dir).map { it.name }.sorted()

    fun out(number: String?): CallVerdict = screener.decide(CallDirection.OUTGOING, number)

    fun inc(number: String?): CallVerdict = screener.decide(CallDirection.INCOMING, number)

    /** Moves the clock to [offsetMs] after [T0]. */
    fun at(offsetMs: Long) {
        clock.nowMs = T0 + offsetMs
    }
}

const val SECOND = 1_000L
const val MINUTE = 60_000L
const val HOUR = 3_600_000L

/** The device API of the command tests plus `GET /policies/{device}/call`, answered from [policyAnswers] (else 404). */
class CallsApi(val commands: DeviceApi = DeviceApi()) : Dispatcher() {
    val policyAnswers = LinkedBlockingQueue<MockResponse>()
    val policyRequests = LinkedBlockingQueue<RecordedRequest>()
    val all = CopyOnWriteArrayList<RecordedRequest>()
    val bodies = CopyOnWriteArrayList<String>()

    /** Runs before a policy request is answered; lets a test hold the answer. */
    @Volatile
    var beforePolicyAnswer: () -> Unit = {}

    override fun dispatch(request: RecordedRequest): MockResponse {
        all += request
        if (request.path.orEmpty().startsWith("/policies/")) {
            bodies += request.body.clone().readUtf8()
            policyRequests += request
            beforePolicyAnswer()
            return policyAnswers.poll() ?: MockResponse().setResponseCode(404)
        }
        if (request.method == "POST") bodies += request.body.clone().readUtf8()
        return commands.dispatch(request)
    }
}

fun policyBody(json: String): MockResponse =
    MockResponse().setHeader("Content-Type", "application/json").setBody(json)

fun policyJson(mode: String, vararg numbers: String, region: String = "ES"): String =
    """{"mode":"$mode","allowed_numbers":[${numbers.joinToString(",") { "\"$it\"" }}],"default_region":"$region"}"""

/**
 * The real policy fetch, [CallPolicies] and command channel of [rig] against a local server. [enrolled] false is a
 * device without id: no request is made (as `LocatorApplication` builds the fetch). [beforeFetch] runs before each
 * fetch.
 */
class CallsChannelRig(dir: File, val rig: CallsRig, var enrolled: Boolean = true) {
    val server = MockWebServer()
    val api = CallsApi()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val http = OkHttpClient()
    private val policyHttp = CallPolicyHttp(http.newBuilder().readTimeout(1, TimeUnit.SECONDS).build())
    val scheduler = FakeScheduler()
    private val connectivity = FakeConnectivity()
    val acks = CommandHttp(http)
    private val sides = mutableListOf<ServerSide>()
    val policies: CallPolicies
    val channel: CommandChannel

    @Volatile
    var beforeFetch: () -> Unit = {}

    init {
        server.dispatcher = api
        server.start()
        val url = server.url("/")
        policies = CallPolicies(rig.screener) {
            withContext(Dispatchers.IO) {
                beforeFetch()
                if (enrolled) policyHttp.fetch(url, CALLS_DEVICE) else null
            }
        }
        channel = CommandChannel(http, { url }, { CALLS_DEVICE }, connectivity, scheduler, scope, acks, DoneCommands(dir))
        channel.calls = policies
        channel.executor = CommandExecutor { true }
    }

    /** The server stops: every later request is refused. */
    fun stopServer() = server.shutdown()

    fun accept(): ServerSide =
        ServerSide().also {
            sides += it
            api.commands.connections += MockResponse().withWebSocketUpgrade(it)
        }

    /** Opens the command connection and waits for its pending query. */
    fun connected(): Pair<ServerSide, WebSocket> {
        val side = accept()
        channel.start()
        val socket = side.socket()
        waitFor { channel.state == ChannelState.CONNECTED }
        api.commands.pendingRequests.poll(5, TimeUnit.SECONDS) ?: error("no pending query")
        return side to socket
    }

    fun close() {
        channel.stop()
        sides.flatMap { it.all }.forEach { runCatching { it.close(1001, null) } }
        scope.cancel()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        runCatching { server.shutdown() }
    }
}

/** A command as the server sends it. */
fun callCommand(id: Long, type: String = "UPDATE_CALL_POLICY"): String =
    """{"id":$id,"type":"$type","status":"sent","created_at":1767600000000}"""

fun pendingCommands(vararg commands: String): MockResponse =
    MockResponse().setBody("""{"commands":[${commands.joinToString(",")}]}""")

fun ack(id: Long, status: String) = """{"id":$id,"status":"$status"}"""

fun waitFor(condition: () -> Boolean) {
    val until = System.currentTimeMillis() + 5_000
    while (!condition()) {
        check(System.currentTimeMillis() < until) { "timed out" }
        Thread.sleep(10)
    }
}

/** Every file under [dir], recursively. */
fun filesUnder(dir: File): List<File> = dir.walk().filter { it.isFile }.toList()

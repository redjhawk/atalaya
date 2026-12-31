package com.jorge.locator.antitheft

import com.jorge.locator.FakeConnectivity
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
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import okhttp3.OkHttpClient
import okhttp3.WebSocket
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

// Fake example values only: device `device-example-1` (DEVICE), command ids 7..12, contract times 1800000000000 on.

const val STATE_FILE = "anti-theft.json"

/** The contract's section 1 examples. */
const val ACTIVE_EXAMPLE = """{"active": true, "ends_at": 1800003600000}"""
const val INACTIVE_EXAMPLE = """{"active": false, "ends_at": null}"""

fun statusOk(json: String): MockResponse =
    MockResponse().setResponseCode(200).setHeader("Content-Type", "application/json").setBody(json)

/** `ANTI_THEFT_CHANGED` exactly as the contract's section 2 writes it, with [id]. */
fun notice(id: Long, createdAt: Long = 1_800_000_000_000L, type: String = "ANTI_THEFT_CHANGED"): String =
    """{"id": $id, "type": "$type", "status": "sent", "created_at": $createdAt}"""

fun pendingList(vararg commands: String): MockResponse =
    MockResponse().setBody("""{"commands": [${commands.joinToString(", ")}]}""")

fun jsonOf(text: String?): JsonElement? = text?.let { Json.parseToJsonElement(it) }

/** Waits up to 5 s for [condition], which another thread (a socket) makes true; no timer of the code is involved. */
fun awaitTrue(condition: () -> Boolean) {
    val until = System.nanoTime() + 5_000_000_000L
    while (!condition()) {
        check(System.nanoTime() < until) { "timed out" }
        Thread.yield()
    }
}

/** The ack of the contract's section 3, as JSON. */
fun ackOf(id: Long, status: String): JsonElement = Json.parseToJsonElement("""{"id": $id, "status": "$status"}""")

/** The device API of the command tests plus `GET /anti-theft-status/{device}` from [statusAnswers], else [fallback]. */
class AntiTheftTrackingApi(val commands: DeviceApi = DeviceApi()) : Dispatcher() {
    val statusAnswers = LinkedBlockingQueue<MockResponse>()
    val statusRequests = LinkedBlockingQueue<RecordedRequest>()

    @Volatile
    var fallback: () -> MockResponse = { MockResponse().setResponseCode(404) }

    /** Runs before a status query is answered; lets a test hold the answer. */
    @Volatile
    var beforeStatusAnswer: () -> Unit = {}

    override fun dispatch(request: RecordedRequest): MockResponse {
        if (request.path.orEmpty().startsWith("/anti-theft-status/")) {
            statusRequests += request
            beforeStatusAnswer()
            return statusAnswers.poll() ?: fallback()
        }
        return commands.dispatch(request)
    }

    /** The next status query, waiting for it; null when none comes within [ms]. */
    fun nextQuery(ms: Long = 5_000): RecordedRequest? = statusRequests.poll(ms, TimeUnit.MILLISECONDS)
}

/**
 * The real [AntiTheftTracking] over [dir] (its store, the real [AntiTheftHttp]) and the real command channel with it as
 * the `ANTI_THEFT_CHANGED` handler, against a local server. Real sockets: waits are for I/O, never for a timer.
 */
class AntiTheftChannelRig(val dir: File) {
    val server = MockWebServer()
    val api = AntiTheftTrackingApi()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val http = OkHttpClient()
    private val statusHttp = AntiTheftHttp(http.newBuilder().readTimeout(1, TimeUnit.SECONDS).build())
    val scheduler = FakeScheduler()
    private val connectivity = FakeConnectivity()
    val acks = CommandHttp(http)
    private val sides = mutableListOf<ServerSide>()
    val antiTheft: AntiTheftTracking
    val channel: CommandChannel

    /** Every state the listener was told. */
    val told = LinkedBlockingQueue<AntiTheftState>()

    init {
        server.dispatcher = api
        server.start()
        val url = server.url("/")
        antiTheft = AntiTheftTracking(
            AntiTheftStore(dir),
            { withContext(Dispatchers.IO) { statusHttp.fetch(url, DEVICE) } },
            scope,
        )
        channel = CommandChannel(http, { url }, { DEVICE }, connectivity, scheduler, scope, acks, DoneCommands(dir))
        channel.antiTheftStatus = antiTheft
        channel.executor = CommandExecutor { true }
    }

    val stateFile: File get() = File(dir, STATE_FILE)

    fun savedBytes(): List<Byte>? = stateFile.takeIf { it.exists() }?.readBytes()?.toList()

    /** The service starts following the state: the start query. */
    fun startFollowing(): AntiTheftState = antiTheft.start { told += it }

    /** Runs one query now, as a connection open does, and waits for it. */
    fun refreshNow(): Boolean = runBlocking { antiTheft.refresh() }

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
        api.commands.pendingRequests.poll(5, TimeUnit.SECONDS) ?: error("no pending query")
        return side to socket
    }

    /**
     * Holds every status answer until [release] is called: lets a test drop the connection before the ack is sent.
     * The first [skip] queries are answered at once. Returns the latch that tells a held query started.
     */
    fun holdStatusAnswers(skip: Int = 0): Pair<CountDownLatch, CountDownLatch> {
        val started = CountDownLatch(1)
        val gate = CountDownLatch(1)
        val passed = AtomicInteger(0)
        api.beforeStatusAnswer = beforeStatusAnswer@{
            if (passed.getAndIncrement() < skip) return@beforeStatusAnswer
            started.countDown()
            gate.await(5, TimeUnit.SECONDS)
        }
        return started to gate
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

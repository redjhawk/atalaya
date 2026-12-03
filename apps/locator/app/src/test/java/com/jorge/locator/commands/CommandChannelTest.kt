package com.jorge.locator.commands

import com.jorge.locator.FakeConnectivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/** Records the scheduled reconnections; the test runs them, so no real time passes. */
class FakeScheduler : Scheduler {
    val waits = mutableListOf<Long>()
    private val actions = mutableListOf<() -> Unit>()

    @Synchronized
    override fun schedule(delayMs: Long, action: () -> Unit): Cancellable {
        waits += delayMs
        actions += action
        return Cancellable { synchronized(this) { actions.remove(action) } }
    }

    fun runNext() {
        val action = synchronized(this) { actions.removeFirstOrNull() } ?: error("nothing scheduled")
        action()
    }

    @Synchronized
    fun pending(): Int = actions.size
}

/** The server side of one command connection, as `server/src/command_connection.rs` behaves. */
class ServerSide : WebSocketListener() {
    val all = java.util.concurrent.CopyOnWriteArrayList<WebSocket>()
    val opened = LinkedBlockingQueue<WebSocket>()
    val received = LinkedBlockingQueue<String>()

    override fun onOpen(webSocket: WebSocket, response: Response) {
        all += webSocket
        opened += webSocket
    }

    override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
        webSocket.close(1000, null)
    }

    override fun onMessage(webSocket: WebSocket, text: String) {
        received += text
    }

    fun socket(): WebSocket = opened.poll(5, TimeUnit.SECONDS) ?: error("the device did not connect")

    fun nextMessage(): String? = received.poll(5, TimeUnit.SECONDS)
}

/**
 * The device API's command routes, as `server/src/commands.rs` and `command_connection.rs` answer them. Each route
 * takes its next queued response, or a default one: no connection, no pending command, ack taken.
 */
class DeviceApi : Dispatcher() {
    val connections = LinkedBlockingQueue<MockResponse>()
    val pendingAnswers = LinkedBlockingQueue<MockResponse>()
    val ackAnswers = LinkedBlockingQueue<MockResponse>()
    val wsRequests = LinkedBlockingQueue<RecordedRequest>()
    val pendingRequests = LinkedBlockingQueue<RecordedRequest>()
    val ackBodies = LinkedBlockingQueue<String>()

    override fun dispatch(request: RecordedRequest): MockResponse {
        val path = request.path.orEmpty()
        return when {
            path.startsWith("/ws/") -> {
                wsRequests += request
                connections.poll() ?: MockResponse().setResponseCode(503)
            }
            request.method == "POST" && path.endsWith("/ack") -> {
                ackBodies += request.body.readUtf8()
                ackAnswers.poll() ?: MockResponse().setBody("{}")
            }
            request.method == "GET" && path.startsWith("/commands/") -> {
                pendingRequests += request
                pendingAnswers.poll() ?: MockResponse().setBody("""{"commands":[]}""")
            }
            else -> MockResponse().setResponseCode(404)
        }
    }

    fun nextAck(): String? = ackBodies.poll(5, TimeUnit.SECONDS)
}

class CommandChannelTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val server = MockWebServer()
    private val deviceApi = DeviceApi()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val http = OkHttpClient()
    private val scheduler = FakeScheduler()
    private val connectivity = FakeConnectivity()
    private val deviceId = "3f2a5c1e-9b7d-4e2f-8a6c-1d0e9f8b7a65-xcover5"
    private var api: HttpUrl? = null
    private val acks = CommandHttp(http)
    private val fixes = AtomicInteger()
    private var fixResult = true
    private val sides = mutableListOf<ServerSide>()
    private val channels = mutableListOf<CommandChannel>()
    private lateinit var channel: CommandChannel
    private var lastPendingQuery: RecordedRequest? = null

    private fun side() = ServerSide().also { sides += it }

    private fun newChannel(dir: File = tmp.root) =
        CommandChannel(http, { api }, { deviceId }, connectivity, scheduler, scope, acks, DoneCommands(dir)).apply {
            executor = CommandExecutor {
                fixes.incrementAndGet()
                fixResult
            }
            channels += this
        }

    @Before
    fun start() {
        server.dispatcher = deviceApi
        server.start()
        api = server.url("/")
        channel = newChannel()
    }

    @After
    fun stop() {
        channels.forEach { it.stop() }
        sides.flatMap { it.all }.forEach { runCatching { it.close(1001, null) } }
        scope.cancel()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        server.shutdown()
    }

    private fun command(id: Long, type: String = "REQUEST_LOCATION") =
        """{"id":$id,"type":"$type","status":"sent","created_at":1764000000000}"""

    private fun pending(vararg commands: String) =
        MockResponse().setBody("""{"commands":[${commands.joinToString(",")}]}""")

    private fun accept(): ServerSide = side().also { deviceApi.connections += MockResponse().withWebSocketUpgrade(it) }

    private fun connected(target: CommandChannel = channel): Pair<ServerSide, WebSocket> {
        val side = accept()
        target.start()
        val socket = side.socket()
        waitFor { target.state == ChannelState.CONNECTED }
        // Every opened connection asks for its pending commands; wait for it so it cannot take a later answer.
        lastPendingQuery = deviceApi.pendingRequests.poll(5, TimeUnit.SECONDS) ?: error("no pending query")
        return side to socket
    }

    private fun waitFor(condition: () -> Boolean) {
        val until = System.currentTimeMillis() + 5_000
        while (!condition()) {
            check(System.currentTimeMillis() < until) { "timed out" }
            Thread.sleep(10)
        }
    }

    @Test
    fun `connects to the command route of this device`() {
        connected()
        assertEquals("/ws/$deviceId", deviceApi.wsRequests.poll(5, TimeUnit.SECONDS)!!.path)
    }

    @Test
    fun `REQUEST_LOCATION sends a fix and an ok ack for each command`() {
        val (side, socket) = connected()

        socket.send(command(7))
        assertEquals("""{"id":7,"status":"ok"}""", side.nextMessage())
        socket.send(command(8))
        assertEquals("""{"id":8,"status":"ok"}""", side.nextMessage())
        assertEquals(2, fixes.get())
    }

    @Test
    fun `a command that could not get a fix is acked as error`() {
        fixResult = false
        val (side, socket) = connected()

        socket.send(command(9))

        assertEquals("""{"id":9,"status":"error"}""", side.nextMessage())
    }

    @Test
    fun `an unknown command is acked as error without running anything`() {
        val (side, socket) = connected()

        socket.send(command(10, type = "WIPE"))

        assertEquals("""{"id":10,"status":"error"}""", side.nextMessage())
        assertEquals(0, fixes.get())
    }

    @Test
    fun `TC-239 a SET_TRACKING_MODE message runs nothing on the device`() {
        val (side, socket) = connected()

        socket.send("""{"id":12,"type":"SET_TRACKING_MODE","payload":{"mode":"reduced"},"status":"sent","created_at":1764000000000}""")
        val first = side.nextMessage()
        socket.send("""{"id":13,"type":"SET_TRACKING_MODE","payload":{"mode":"normal"},"status":"sent","created_at":1764000000000}""")
        val second = side.nextMessage()

        assertEquals(
            listOf("""{"id":12,"status":"error"}""", """{"id":13,"status":"error"}""", 0),
            listOf(first, second, fixes.get()),
        )
    }

    @Test
    fun `a message that is not a command is ignored and the connection stays`() {
        val (side, socket) = connected()

        socket.send("not json")
        socket.send(command(11))

        assertEquals("""{"id":11,"status":"ok"}""", side.nextMessage())
        assertEquals(ChannelState.CONNECTED, channel.state)
    }

    @Test
    fun `after a drop it reconnects with growing waits, and an open connection resets them`() {
        val (_, socket) = connected()

        socket.close(1001, null)
        waitFor { scheduler.pending() == 1 }
        assertEquals(ChannelState.DISCONNECTED, channel.state)

        // Two refused attempts: the waits double.
        deviceApi.connections += MockResponse().setResponseCode(401)
        scheduler.runNext()
        waitFor { scheduler.pending() == 1 }
        deviceApi.connections += MockResponse().setResponseCode(503)
        scheduler.runNext()
        waitFor { scheduler.pending() == 1 }
        assertEquals(listOf(2_000L, 4_000L, 8_000L), scheduler.waits)

        val side = accept()
        scheduler.runNext()
        side.socket().close(1000, null)
        waitFor { scheduler.waits.size == 4 }
        assertEquals(2_000L, scheduler.waits.last())
    }

    @Test
    fun `the waits stop growing at five minutes`() {
        val waits = CommandChannel.RECONNECT_WAITS_MS
        assertEquals(2_000L, waits.first())
        assertEquals(300_000L, waits.last())
        assertTrue(waits.zipWithNext().all { (a, b) -> b > a })
    }

    @Test
    fun `the network coming back reconnects at once`() {
        connectivity.lose()
        channel.start()
        assertEquals(ChannelState.DISCONNECTED, channel.state)
        assertEquals(0, server.requestCount)

        val side = accept()
        connectivity.comeBack()

        side.socket()
        waitFor { channel.state == ChannelState.CONNECTED }
        assertTrue(scheduler.waits.isEmpty())
    }

    @Test
    fun `without enrolment it does not connect, and connects once enrolment completes`() {
        api = null
        channel.start()
        assertEquals(ChannelState.NOT_ENROLLED, channel.state)
        assertEquals(0, server.requestCount)

        api = server.url("/")
        val side = accept()
        channel.connectNow()

        side.socket()
        waitFor { channel.state == ChannelState.CONNECTED }
    }

    @Test
    fun `an ack whose connection dropped goes over HTTP`() {
        val started = java.util.concurrent.CountDownLatch(1)
        val gate = java.util.concurrent.CountDownLatch(1)
        channel.executor = CommandExecutor {
            started.countDown()
            gate.await(5, TimeUnit.SECONDS)
            true
        }
        val (_, socket) = connected()

        socket.send(command(12))
        assertTrue(started.await(5, TimeUnit.SECONDS))
        socket.close(1001, null)
        waitFor { channel.state == ChannelState.DISCONNECTED }
        gate.countDown()

        assertEquals("""{"id":12,"status":"ok"}""", deviceApi.nextAck())
        waitFor { acks.unsentCount() == 0 }
    }

    @Test
    fun `an ack the server did not take is sent again when the connection opens`() {
        deviceApi.ackAnswers += MockResponse().setResponseCode(503)
        acks.send(server.url("/"), deviceId, WireAck(13, "ok"))
        assertEquals("""{"id":13,"status":"ok"}""", deviceApi.nextAck())
        assertEquals(1, acks.unsentCount())

        connected()

        assertEquals("""{"id":13,"status":"ok"}""", deviceApi.nextAck())
        waitFor { acks.unsentCount() == 0 }
    }

    @Test
    fun `stop closes the connection and schedules nothing`() {
        val (side, _) = connected()
        channel.stop()

        assertEquals(ChannelState.DISCONNECTED, channel.state)
        assertNull(side.nextMessage())
        assertEquals(0, scheduler.pending())
    }

    // #32: pending commands on reconnecting.

    @Test
    fun `on connecting, the pending commands are taken over HTTP, run and acked`() {
        deviceApi.pendingAnswers += pending(command(20), command(21))

        val (side, _) = connected()

        assertEquals("/commands/$deviceId", lastPendingQuery!!.path)
        assertEquals(
            setOf("""{"id":20,"status":"ok"}""", """{"id":21,"status":"ok"}"""),
            setOf(side.nextMessage(), side.nextMessage()),
        )
        assertEquals(2, fixes.get())
    }

    @Test
    fun `a command given without network runs when the network comes back`() {
        val (_, socket) = connected()
        connectivity.lose()
        socket.close(1001, null)
        waitFor { channel.state == ChannelState.DISCONNECTED }

        // Meanwhile the panel asks for a location: the command waits as pending on the server.
        deviceApi.pendingAnswers += pending(command(22))
        val side = accept()
        connectivity.comeBack()

        assertEquals("""{"id":22,"status":"ok"}""", side.nextMessage())
        assertEquals(1, fixes.get())
    }

    @Test
    fun `a command delivered twice runs once and is acked each time with the same status`() {
        deviceApi.pendingAnswers += pending(command(23))
        val (side, socket) = connected()
        assertEquals("""{"id":23,"status":"ok"}""", side.nextMessage())

        socket.send(command(23))

        assertEquals("""{"id":23,"status":"ok"}""", side.nextMessage())
        assertEquals(1, fixes.get())
    }

    @Test
    fun `a command carried out before a restart is not run again`() {
        fixResult = false
        val (side, socket) = connected()
        socket.send(command(24))
        assertEquals("""{"id":24,"status":"error"}""", side.nextMessage())
        channel.stop()

        // A new process: a new channel over the same files.
        fixResult = true
        deviceApi.pendingAnswers += pending(command(24))
        val (again, _) = connected(newChannel())

        assertEquals("""{"id":24,"status":"error"}""", again.nextMessage())
        assertEquals(1, fixes.get())
    }

    @Test
    fun `a failed pending query leaves the connection open and runs nothing`() {
        deviceApi.pendingAnswers += MockResponse().setResponseCode(500)

        val (side, socket) = connected()

        assertEquals(0, fixes.get())
        socket.send(command(25))
        assertEquals("""{"id":25,"status":"ok"}""", side.nextMessage())
        assertEquals(ChannelState.CONNECTED, channel.state)
    }
}

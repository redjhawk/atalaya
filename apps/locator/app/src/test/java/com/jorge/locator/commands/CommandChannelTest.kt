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
import okhttp3.mockwebserver.MockWebServer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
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

class CommandChannelTest {
    private val server = MockWebServer()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val http = OkHttpClient()
    private val scheduler = FakeScheduler()
    private val connectivity = FakeConnectivity()
    private val deviceId = "3f2a5c1e-9b7d-4e2f-8a6c-1d0e9f8b7a65-xcover5"
    private var api: HttpUrl? = null
    private val acks = AckSender(http)
    private val fixes = AtomicInteger()
    private var fixResult = true
    private val sides = mutableListOf<ServerSide>()

    private fun side() = ServerSide().also { sides += it }

    private val channel = CommandChannel(http, { api }, { deviceId }, connectivity, scheduler, scope, acks).apply {
        executor = CommandExecutor {
            fixes.incrementAndGet()
            fixResult
        }
    }

    @Before
    fun start() {
        server.start()
        api = server.url("/")
    }

    @After
    fun stop() {
        channel.stop()
        sides.flatMap { it.all }.forEach { runCatching { it.close(1001, null) } }
        scope.cancel()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        server.shutdown()
    }

    private fun command(id: Long, type: String = "REQUEST_LOCATION") =
        """{"id":$id,"type":"$type","status":"sent","created_at":1764000000000}"""

    private fun connected(): Pair<ServerSide, WebSocket> {
        val side = side()
        server.enqueue(MockResponse().withWebSocketUpgrade(side))
        channel.start()
        val socket = side.socket()
        waitFor { channel.state == ChannelState.CONNECTED }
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
        assertEquals("/ws/$deviceId", server.takeRequest().path)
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
        server.takeRequest()

        socket.close(1001, null)
        waitFor { scheduler.pending() == 1 }
        assertEquals(ChannelState.DISCONNECTED, channel.state)

        // Two refused attempts: the waits double.
        server.enqueue(MockResponse().setResponseCode(401))
        scheduler.runNext()
        waitFor { scheduler.pending() == 1 }
        server.enqueue(MockResponse().setResponseCode(503))
        scheduler.runNext()
        waitFor { scheduler.pending() == 1 }
        assertEquals(listOf(2_000L, 4_000L, 8_000L), scheduler.waits)

        val side = side()
        server.enqueue(MockResponse().withWebSocketUpgrade(side))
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

        val side = side()
        server.enqueue(MockResponse().withWebSocketUpgrade(side))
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
        val side = side()
        server.enqueue(MockResponse().withWebSocketUpgrade(side))
        channel.connectNow()

        side.socket()
        waitFor { channel.state == ChannelState.CONNECTED }
    }

    @Test
    fun `an ack whose connection dropped goes over HTTP`() {
        val gate = java.util.concurrent.CountDownLatch(1)
        channel.executor = CommandExecutor {
            gate.await(5, TimeUnit.SECONDS)
            true
        }
        val (_, socket) = connected()
        server.takeRequest()

        socket.send(command(12))
        Thread.sleep(200)
        socket.close(1001, null)
        waitFor { channel.state == ChannelState.DISCONNECTED }
        server.enqueue(MockResponse().setBody("""{"id":12,"type":"REQUEST_LOCATION","status":"ok","created_at":1}"""))
        gate.countDown()

        val ack = server.takeRequest(5, TimeUnit.SECONDS)!!
        assertEquals("POST", ack.method)
        assertEquals("/commands/$deviceId/ack", ack.path)
        assertEquals("""{"id":12,"status":"ok"}""", ack.body.readUtf8())
        waitFor { acks.unsentCount() == 0 }
    }

    @Test
    fun `an ack the server did not take is sent again when the connection opens`() {
        val base = server.url("/")
        server.enqueue(MockResponse().setResponseCode(503))
        acks.send(base, deviceId, WireAck(13, "ok"))
        server.takeRequest()
        assertEquals(1, acks.unsentCount())

        val side = side()
        server.enqueue(MockResponse().withWebSocketUpgrade(side))
        server.enqueue(MockResponse().setBody("{}"))
        channel.start()
        side.socket()

        assertEquals("/ws/$deviceId", server.takeRequest(5, TimeUnit.SECONDS)!!.path)
        val again = server.takeRequest(5, TimeUnit.SECONDS)!!
        assertEquals("/commands/$deviceId/ack", again.path)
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
}

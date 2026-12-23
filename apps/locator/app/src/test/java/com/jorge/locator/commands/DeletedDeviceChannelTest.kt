package com.jorge.locator.commands

import com.jorge.locator.FakeConnectivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/** #117 (component `locator`): the command channel of a deleted device, answered as an unenrolled one. */
class DeletedDeviceChannelTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val server = MockWebServer()
    private val all = CopyOnWriteArrayList<RecordedRequest>()
    private val deviceApi = DeviceApi()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val http = OkHttpClient()
    private val scheduler = FakeScheduler()
    private val deviceId = "dev-a"
    private var api: HttpUrl? = null
    private val acks = CommandHttp(http)
    private val fixes = AtomicInteger()
    private lateinit var channel: CommandChannel

    @Before
    fun start() {
        server.dispatcher = object : okhttp3.mockwebserver.Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                all += request
                return deviceApi.dispatch(request)
            }
        }
        server.start()
        api = server.url("/")
        channel = CommandChannel(http, { api }, { deviceId }, FakeConnectivity(), scheduler, scope, acks, DoneCommands(tmp.root))
            .apply {
                executor = CommandExecutor {
                    fixes.incrementAndGet()
                    true
                }
            }
    }

    @After
    fun stop() {
        channel.stop()
        scope.cancel()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        server.shutdown()
    }

    private fun unauthorized() = MockResponse().setResponseCode(401)

    private fun waitFor(condition: () -> Boolean) {
        val until = System.currentTimeMillis() + 5_000
        while (!condition()) {
            check(System.currentTimeMillis() < until) { "timed out" }
            Thread.sleep(10)
        }
    }

    private fun refusedTwice() {
        deviceApi.connections += unauthorized()
        deviceApi.connections += unauthorized()
        channel.start()
        waitFor { scheduler.pending() == 1 }
        scheduler.runNext()
        waitFor { scheduler.pending() == 1 && scheduler.waits.size == 2 }
    }

    @Test
    fun `TC-203 a 401 connection runs nothing and retries with growing waits`() {
        refusedTwice()

        assertEquals(
            listOf(0, ChannelState.DISCONNECTED, listOf(2_000L, 4_000L)),
            listOf(fixes.get(), channel.state, scheduler.waits.toList()),
        )
    }

    @Test
    fun `TC-203 a 401 ack over HTTP is kept unsent and does not crash`() {
        deviceApi.ackAnswers += unauthorized()

        acks.send(server.url("/"), deviceId, WireAck(30, "ok"))

        assertEquals(Pair("""{"id":30,"status":"ok"}""", 1), Pair(deviceApi.nextAck(), acks.unsentCount()))
    }

    @Test
    fun `TC-203 after enrolling again the channel connects and runs commands`() {
        refusedTwice()
        val side = ServerSide()
        deviceApi.connections += MockResponse().withWebSocketUpgrade(side)
        deviceApi.pendingAnswers += MockResponse()
            .setBody("""{"commands":[{"id":31,"type":"REQUEST_LOCATION","status":"sent","created_at":1764000000000}]}""")

        scheduler.runNext()

        assertEquals(Pair("""{"id":31,"status":"ok"}""", 1), Pair(side.nextMessage(), fixes.get()))
        side.all.forEach { runCatching { it.close(1001, null) } }
    }

    @Test
    fun `TC-205 the command side uses only the routes of this device`() {
        deviceApi.ackAnswers += unauthorized()
        acks.send(server.url("/"), deviceId, WireAck(32, "ok"))
        deviceApi.nextAck()
        refusedTwice()
        val side = ServerSide()
        deviceApi.connections += MockResponse().withWebSocketUpgrade(side)
        scheduler.runNext()
        side.socket()
        waitFor { deviceApi.pendingRequests.poll(5, TimeUnit.SECONDS) != null }

        val used = all.map { "${it.method} ${it.path}" }.toSet()
        side.all.forEach { runCatching { it.close(1001, null) } }
        assertTrue(
            used.toString(),
            used.all { it in setOf("GET /ws/dev-a", "GET /commands/dev-a", "POST /commands/dev-a/ack") },
        )
    }
}

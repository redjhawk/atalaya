// Not automated here (see testcases.md): TC-001 to TC-054 are server cases and belong to the server sub-issue.
package com.jorge.locator.alarm

import com.jorge.locator.FakeConnectivity
import com.jorge.locator.commands.AntiTheftCommandHandler
import com.jorge.locator.commands.CallPolicyCommandHandler
import com.jorge.locator.commands.ChannelState
import com.jorge.locator.commands.CommandChannel
import com.jorge.locator.commands.CommandExecutor
import com.jorge.locator.commands.CommandHttp
import com.jorge.locator.commands.DeviceApi
import com.jorge.locator.commands.DoneCommands
import com.jorge.locator.commands.FakeScheduler
import com.jorge.locator.commands.KioskCommandHandler
import com.jorge.locator.commands.ServerSide
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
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

// Fake example values only: device dev-a, command ids 12/13, alarm id 3, times of the 1700000000000 family.

const val DEVICE = "dev-a"
const val REPORTS_PATH = "/anti-theft-alarm/dev-a/reports"
const val ACK_PATH = "/commands/dev-a/ack"

/** A command frame or list element as the server sends it. */
fun alarmCommand(id: Long, type: String, alarmId: String? = "3", createdAt: Long = 1_700_000_001_000L): String {
    val alarm = alarmId?.let { ""","alarm_id":$it""" }.orEmpty()
    return """{"id":$id,"type":"$type"$alarm,"status":"sent","created_at":$createdAt}"""
}

fun commandList(vararg commands: String): MockResponse =
    MockResponse().setBody("""{"commands":[${commands.joinToString(",")}]}""")

fun json(code: Int, body: String): MockResponse =
    MockResponse().setResponseCode(code).setHeader("Content-Type", "application/json").setBody(body)

fun plain(code: Int, body: String): MockResponse =
    MockResponse().setResponseCode(code).setHeader("Content-Type", "text/plain").setBody(body)

/** One request the device sent, with its body read. */
data class Seen(val method: String, val path: String, val body: String, val request: RecordedRequest)

/**
 * The device API: the command routes as [DeviceApi] answers them, plus the report route, which takes its next answer
 * from [reportAnswers] or, by default, `200 {"alarm_id":3,"status":"stopped"}`.
 */
class AlarmApi : Dispatcher() {
    val commands = DeviceApi()
    val reportAnswers = LinkedBlockingQueue<MockResponse>()
    val seen = CopyOnWriteArrayList<Seen>()

    override fun dispatch(request: RecordedRequest): MockResponse {
        val path = request.path.orEmpty()
        seen += Seen(request.method.orEmpty(), path, request.body.clone().readUtf8(), request)
        if (path.startsWith("/anti-theft-alarm/")) {
            return reportAnswers.poll() ?: json(200, """{"alarm_id":3,"status":"stopped"}""")
        }
        return commands.dispatch(request)
    }

    val reports: List<Seen>
        get() = seen.filter { it.path.startsWith("/anti-theft-alarm/") }

    val httpAcks: List<Seen>
        get() = seen.filter { it.method == "POST" && it.path.endsWith("/ack") }
}

/** The siren: records each order as `sound:<id>` or `stop:<id>` and answers what the test sets. */
class FakeAlarm : AlarmCommandHandler {
    val calls = CopyOnWriteArrayList<String>()

    @Volatile
    var soundAnswer: suspend (Long) -> Boolean = { true }

    @Volatile
    var stopAnswer: suspend (Long) -> StopOutcome = { StopOutcome.STOPPED }

    override suspend fun sound(alarmId: Long): Boolean {
        calls += "sound:$alarmId"
        return soundAnswer(alarmId)
    }

    override suspend fun stop(alarmId: Long): StopOutcome {
        calls += "stop:$alarmId"
        return stopAnswer(alarmId)
    }
}

/** The other command handlers; each records its runs in [runs]. */
class OtherHandlers : CommandExecutor, KioskCommandHandler, CallPolicyCommandHandler, AntiTheftCommandHandler {
    val runs = CopyOnWriteArrayList<String>()

    @Volatile
    var lockGate: CompletableDeferred<Unit>? = null

    override suspend fun requestLocation(): Boolean = true.also { runs += "REQUEST_LOCATION" }

    override suspend fun lock(): Boolean {
        runs += "LOCK"
        lockGate?.await()
        return true
    }

    override suspend fun unlock(): Boolean = true.also { runs += "UNLOCK" }

    override suspend fun reloadSchedules(): Boolean = true.also { runs += "RELOAD_LOCK_SCHEDULES" }

    override suspend fun updatePolicy(): Boolean = true.also { runs += "UPDATE_CALL_POLICY" }

    override suspend fun reload(): Boolean = true.also { runs += "RELOAD_ANTI_THEFT" }
}

/** The real [CommandChannel], [CommandHttp] and [AlarmReports] against a local device API. */
class AlarmRig(withAlarm: Boolean = true) : Closeable {
    val server = MockWebServer()
    val api = AlarmApi()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    val http = OkHttpClient()
    val scheduler = FakeScheduler()
    val connectivity = FakeConnectivity()
    val dir: File = Files.createTempDirectory("alarm-rig").toFile()

    @Volatile
    var url: HttpUrl? = null

    @Volatile
    var deviceId: String? = DEVICE

    val acks = CommandHttp(http)
    val alarm = FakeAlarm()
    val others = OtherHandlers()
    private val sides = CopyOnWriteArrayList<ServerSide>()
    private val channels = CopyOnWriteArrayList<CommandChannel>()
    val channel: CommandChannel
    val reports: AlarmReports

    init {
        server.dispatcher = api
        server.start()
        url = server.url("/")
        channel = newChannel(withAlarm)
        reports = newReports()
    }

    fun newChannel(withAlarm: Boolean = true): CommandChannel =
        CommandChannel(http, { url }, { deviceId }, connectivity, scheduler, scope, acks, DoneCommands(dir)).apply {
            executor = others
            kiosk = others
            calls = others
            antiTheft = others
            if (withAlarm) alarm = this@AlarmRig.alarm
            channels += this
        }

    /** New reports over the same storage, as after a process restart. */
    fun newReports(): AlarmReports = AlarmReports(http, { url }, { deviceId }, connectivity, dir)

    fun accept(): ServerSide =
        ServerSide().also {
            sides += it
            api.commands.connections += MockResponse().withWebSocketUpgrade(it)
        }

    /** Opens the command connection; returns once its pending query has been answered. */
    fun connected(target: CommandChannel = channel): Pair<ServerSide, WebSocket> {
        val side = accept()
        target.start()
        val socket = side.socket()
        waitFor { target.state == ChannelState.CONNECTED }
        api.commands.pendingRequests.poll(5, TimeUnit.SECONDS) ?: error("no pending query")
        return side to socket
    }

    /** The next ack, by whichever way it went: over [side] or by `POST /commands/dev-a/ack`. */
    fun nextAck(side: ServerSide): String? {
        val until = System.currentTimeMillis() + 5_000
        while (System.currentTimeMillis() < until) {
            side.received.poll()?.let { return it }
            api.commands.ackBodies.poll()?.let { return it }
            Thread.sleep(5)
        }
        return null
    }

    /** A device API address where nothing listens. */
    fun deadUrl(): HttpUrl {
        val dead = MockWebServer()
        dead.start()
        val address = dead.url("/")
        dead.shutdown()
        return address
    }

    override fun close() {
        channels.forEach { it.stop() }
        sides.flatMap { it.all }.forEach { runCatching { it.close(1001, null) } }
        scope.cancel()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        server.shutdown()
        dir.deleteRecursively()
    }
}

fun <T> alarmTest(withAlarm: Boolean = true, body: AlarmRig.() -> T): T = AlarmRig(withAlarm).use { it.body() }

fun waitFor(condition: () -> Boolean) {
    val until = System.currentTimeMillis() + 5_000
    while (!condition()) {
        check(System.currentTimeMillis() < until) { "timed out" }
        Thread.sleep(5)
    }
}

/** Lets the coroutines already started finish their work, for checks that something did not happen. */
fun quietly() = Thread.sleep(300)

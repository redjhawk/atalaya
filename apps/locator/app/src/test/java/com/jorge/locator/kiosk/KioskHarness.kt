package com.jorge.locator.kiosk

import com.jorge.locator.FakeClock
import com.jorge.locator.FakeConnectivity
import com.jorge.locator.commands.ChannelState
import com.jorge.locator.commands.CommandChannel
import com.jorge.locator.commands.CommandHttp
import com.jorge.locator.commands.DeviceApi
import com.jorge.locator.commands.DoneCommands
import com.jorge.locator.commands.FakeScheduler
import com.jorge.locator.commands.ServerSide
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import okhttp3.OkHttpClient
import okhttp3.WebSocket
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import java.io.File
import java.time.DayOfWeek
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

// Fake example values only: device `device-test-1`, command ids 1..N. 5 January 2026 is a Monday.

val MADRID: ZoneId = ZoneId.of("Europe/Madrid")
val ATHENS: ZoneId = ZoneId.of("Europe/Athens")
val AZORES: ZoneId = ZoneId.of("Atlantic/Azores")
const val DEVICE = "device-test-1"

/** Epoch milliseconds of the local date-time [local] (`2026-01-05T10:00`) in [zone]. */
fun ms(local: String, zone: ZoneId = MADRID): Long = LocalDateTime.parse(local).atZone(zone).toInstant().toEpochMilli()

private val DAY_NAMES = mapOf(
    "mon" to DayOfWeek.MONDAY,
    "tue" to DayOfWeek.TUESDAY,
    "wed" to DayOfWeek.WEDNESDAY,
    "thu" to DayOfWeek.THURSDAY,
    "fri" to DayOfWeek.FRIDAY,
    "sat" to DayOfWeek.SATURDAY,
    "sun" to DayOfWeek.SUNDAY,
)

private fun minutes(hhmm: String): Int = hhmm.substring(0, 2).toInt() * 60 + hhmm.substring(3, 5).toInt()

/** The schedule shorthand of testcases.md: days `mon`, `mon,tue`, `mon-fri` or `daily`. */
fun S(days: String, start: String, end: String, enabled: Boolean = true): LockSchedule {
    val set = when (days) {
        "daily" -> DayOfWeek.values().toSet()
        "mon-fri" -> setOf(DayOfWeek.MONDAY, DayOfWeek.TUESDAY, DayOfWeek.WEDNESDAY, DayOfWeek.THURSDAY, DayOfWeek.FRIDAY)
        else -> days.split(',').map { DAY_NAMES.getValue(it) }.toSet()
    }
    return LockSchedule(set, minutes(start), minutes(end), enabled)
}

/**
 * The kiosk screen. [show] records the call and puts the kiosk in front unless [allowShow] is false (no overlay
 * permission); [leave] is the person pressing Home or another screen (alarm, call) coming over it.
 */
class FakeKioskSurface : KioskSurface {
    @Volatile
    override var isInFront: Boolean = false
        private set

    /** The activity exists; stays true while it is paused behind another screen after [leave]. */
    @Volatile
    override var exists: Boolean = false
        private set

    @Volatile
    var allowShow: Boolean = true

    /** Runs inside [show] before it answers; lets a test hold a command while applying. */
    @Volatile
    var beforeShow: () -> Unit = {}

    @Volatile
    var shows = 0
        private set

    @Volatile
    var hides = 0
        private set

    override fun show(): Boolean {
        beforeShow()
        if (!allowShow) return false
        shows++
        isInFront = true
        exists = true
        return true
    }

    /** Runs inside [hide] before the kiosk goes away. */
    @Volatile
    var beforeHide: () -> Unit = {}

    override fun hide() {
        beforeHide()
        hides++
        isInFront = false
        exists = false
    }

    /** Another screen comes over the kiosk: it is paused, no longer in front, but still exists. */
    fun leave() {
        isInFront = false
    }
}

/** The change alarm: records every [arm] and [cancel]; [exactAllowed] is the exact-alarm permission. */
class FakeChangeAlarm(var exactAllowed: Boolean = true) : ChangeAlarm {
    val arms = mutableListOf<Pair<Long, Boolean>>()
    var cancels = 0
        private set

    override fun canScheduleExact(): Boolean = exactAllowed

    override fun arm(atMs: Long, exact: Boolean) {
        arms += atMs to exact
    }

    override fun cancel() {
        cancels++
    }

    val last: Pair<Long, Boolean>?
        get() = arms.lastOrNull()
}

class SettableZone(var current: ZoneId) : DeviceZone {
    override fun zone(): ZoneId = current
}

/**
 * One device with the real controller and stores on [dir]. The controller is built on first use, so schedules
 * stored before are what it finds. [recreate] is a new process: a new controller over the same files, no kiosk shown.
 */
class KioskRig(val dir: File, start: String, zone: ZoneId = MADRID) {
    val zone = SettableZone(zone)
    val clock = FakeClock(ms(start, zone))
    var surface = FakeKioskSurface()
        private set
    val alarm = FakeChangeAlarm()
    private var built: KioskController? = null

    /** Where the kiosk state is published; a test may point it at a place that cannot be written. */
    var stateDir: File = dir

    /** The state file the agent reads (contract agent-kiosk-hardening 1). */
    val stateFile: File
        get() = File(dir, "kiosk-state")

    /** The state file's content, or null when absent. */
    val published: String?
        get() = stateFile.takeIf { it.isFile }?.readBytes()?.toString(Charsets.UTF_8)

    val controller: KioskController
        get() = built ?: KioskController(
            clock,
            zone,
            ScheduleStore(dir),
            OrderStore(dir),
            surface,
            alarm,
            KioskStateStore(stateDir),
        ).also { built = it }

    val visible: Boolean
        get() = surface.isInFront

    fun store(vararg schedules: LockSchedule) = ScheduleStore(dir).save(schedules.toList())

    /** Sets the device clock to [local] in the current zone. */
    fun at(local: String) {
        clock.nowMs = ms(local, zone.current)
    }

    /** The clock reaches [local] and the alarm (or a time broadcast) re-evaluates; returns whether visible. */
    fun reach(local: String): Boolean {
        at(local)
        controller.reevaluate()
        return visible
    }

    fun recreate() {
        surface = FakeKioskSurface()
        built = null
    }
}

/** The device API of the command tests plus `GET /lock-schedules/{device}`, answered from [scheduleAnswers]. */
class KioskApi(val commands: DeviceApi = DeviceApi()) : Dispatcher() {
    val scheduleAnswers = LinkedBlockingQueue<MockResponse>()
    val scheduleRequests = LinkedBlockingQueue<RecordedRequest>()

    override fun dispatch(request: RecordedRequest): MockResponse {
        if (request.path.orEmpty().startsWith("/lock-schedules/")) {
            scheduleRequests += request
            return scheduleAnswers.poll() ?: MockResponse().setResponseCode(404)
        }
        return commands.dispatch(request)
    }
}

fun schedulesBody(json: String): MockResponse =
    MockResponse().setHeader("Content-Type", "application/json").setBody(json)

/** The real command channel of the device, with the kiosk as handler, against a local server. */
class KioskChannelRig(dir: File, val rig: KioskRig) {
    val server = MockWebServer()
    val api = KioskApi()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val http = OkHttpClient()
    val scheduler = FakeScheduler()
    private val connectivity = FakeConnectivity()
    val acks = CommandHttp(http)
    private val sides = mutableListOf<ServerSide>()
    val channel: CommandChannel
    val kiosk: Kiosk

    init {
        server.dispatcher = api
        server.start()
        val url = server.url("/")
        val schedules = LockSchedulesHttp(http)
        kiosk = Kiosk(rig.controller) { schedules.fetch(url, DEVICE) }
        channel = CommandChannel(http, { url }, { DEVICE }, connectivity, scheduler, scope, acks, DoneCommands(dir))
        channel.kiosk = kiosk
    }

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
        server.shutdown()
    }
}

/** A command as the server sends it; [reason] only when given. */
fun command(id: Long, type: String, reason: String? = null): String {
    val r = reason?.let { ""","reason":"$it"""" } ?: ""
    return """{"id":$id,"type":"$type"$r,"status":"sent","created_at":1767600000000}"""
}

fun pending(vararg commands: String): MockResponse =
    MockResponse().setBody("""{"commands":[${commands.joinToString(",")}]}""")

fun waitFor(condition: () -> Boolean) {
    val until = System.currentTimeMillis() + 5_000
    while (!condition()) {
        check(System.currentTimeMillis() < until) { "timed out" }
        Thread.sleep(10)
    }
}

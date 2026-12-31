package com.jorge.locator.commands

import com.jorge.locator.queue.Connectivity
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener

/** What the status screen shows of the command connection. */
enum class ChannelState { NOT_ENROLLED, CONNECTING, CONNECTED, DISCONNECTED }

/** Runs a command; `true` when it was carried out. */
fun interface CommandExecutor {
    suspend fun requestLocation(): Boolean
}

/** Runs [action] after [delayMs]; the tests run it themselves, without waiting. */
fun interface Scheduler {
    fun schedule(delayMs: Long, action: () -> Unit): Cancellable
}

/** Runs the kiosk commands; each returns `true` when carried out. */
interface KioskCommandHandler {
    suspend fun lock(): Boolean

    suspend fun unlock(): Boolean

    suspend fun reloadSchedules(): Boolean
}

/** Runs `UPDATE_CALL_POLICY`; `true` when carried out. */
interface CallPolicyCommandHandler {
    suspend fun updatePolicy(): Boolean
}

/** Runs `RELOAD_ANTI_THEFT`; `true` when the query was answered `200`. */
interface AntiTheftCommandHandler {
    suspend fun reload(): Boolean
}

/** Runs `REQUEST_DEVICE_INFO` for the request [requestId]; `true` when the server took the reply. */
interface DeviceInfoCommandHandler {
    suspend fun reply(requestId: Long): Boolean
}

fun interface Cancellable {
    fun cancel()
}

/** A command as the server sends it (`server/src/commands.rs`). */
@Serializable
data class WireCommand(
    val id: Long,
    val type: String,
    val status: String? = null,
    val reason: String? = null,
    @SerialName("created_at") val createdAt: Long? = null,
    /** Only `REQUEST_DEVICE_INFO` carries it; kept raw so a malformed value is acked `error`, not dropped. */
    @SerialName("request_id") val requestId: JsonElement? = null,
)

/** The ack the device sends: `ok` when carried out, `error` when not. */
@Serializable
data class WireAck(val id: Long, val status: String)

internal val CommandJson = Json { ignoreUnknownKeys = true }

/**
 * The command connection: a WebSocket to `{device API}/ws/{device id}` over the mutual TLS client (ADR 0003). Each
 * `REQUEST_LOCATION` runs the executor, which obtains and sends a fix, and is answered with an ack. A dropped connection
 * is opened again after a growing wait; the network coming back opens it at once.
 */
class CommandChannel(
    private val http: OkHttpClient,
    private val api: () -> HttpUrl?,
    private val deviceId: () -> String?,
    private val connectivity: Connectivity,
    private val scheduler: Scheduler,
    private val scope: CoroutineScope,
    private val acks: CommandHttp,
    private val done: DoneCommands,
) {
    /** Commands being carried out now. */
    private val inProgress = mutableSetOf<Long>()

    @Volatile
    var state: ChannelState = ChannelState.DISCONNECTED
        private set

    @Volatile
    var executor: CommandExecutor? = null

    @Volatile
    var kiosk: KioskCommandHandler? = null

    @Volatile
    var calls: CallPolicyCommandHandler? = null

    @Volatile
    var antiTheft: AntiTheftCommandHandler? = null

    @Volatile
    var deviceInfo: DeviceInfoCommandHandler? = null

    private var running = false
    private var socket: WebSocket? = null
    private var generation = 0
    private var failures = 0
    private var retry: Cancellable? = null
    private var listening = false

    @Synchronized
    fun start() {
        if (running) return
        running = true
        if (!listening) {
            listening = true
            connectivity.onAvailable { connectNow() }
        }
        connect()
    }

    @Synchronized
    fun stop() {
        running = false
        retry?.cancel()
        retry = null
        generation++
        socket?.close(NORMAL_CLOSURE, null)
        socket = null
        state = ChannelState.DISCONNECTED
    }

    /** Opens the connection now if it is not open: the network came back or enrolment changed. */
    @Synchronized
    fun connectNow() {
        if (!running || state == ChannelState.CONNECTED || state == ChannelState.CONNECTING) return
        failures = 0
        connect()
    }

    private fun connect() {
        retry?.cancel()
        retry = null
        val base = api()
        val id = deviceId()
        if (base == null || id == null) {
            // Enrolment calls connectNow() once it is complete.
            state = ChannelState.NOT_ENROLLED
            return
        }
        if (!connectivity.isAvailable()) {
            // The network coming back calls connectNow().
            state = ChannelState.DISCONNECTED
            return
        }
        val url = base.newBuilder().addPathSegment("ws").addPathSegment(id).build()
        val mine = ++generation
        state = ChannelState.CONNECTING
        socket = http.newWebSocket(Request.Builder().url(url).build(), Listener(mine, base, id))
    }

    private fun dropped(mine: Int) {
        synchronized(this) {
            if (mine != generation || !running) return
            socket = null
            state = ChannelState.DISCONNECTED
            val wait = RECONNECT_WAITS_MS[minOf(failures, RECONNECT_WAITS_MS.size - 1)]
            failures++
            retry = scheduler.schedule(wait) { reconnect() }
        }
    }

    @Synchronized
    private fun reconnect() {
        if (!running || state == ChannelState.CONNECTED || state == ChannelState.CONNECTING) return
        connect()
    }

    private fun execute(command: WireCommand, mine: Int, base: HttpUrl, id: String) {
        scope.launch {
            val status = carryOut(command) ?: return@launch
            val ack = WireAck(command.id, status)
            val current = synchronized(this@CommandChannel) { socket.takeIf { mine == generation } }
            if (current?.send(CommandJson.encodeToString(ack)) != true) acks.send(base, id, ack)
        }
    }

    /**
     * Runs [command] once (#32): a command already carried out is not run again and keeps its status, so it is only
     * acked again; one already running is left to that run (`null`).
     */
    private suspend fun carryOut(command: WireCommand): String? {
        done.status(command.id)?.let { return it }
        synchronized(inProgress) {
            if (!inProgress.add(command.id)) return null
        }
        try {
            val carried = when (command.type) {
                REQUEST_LOCATION -> executor?.requestLocation() ?: false
                LOCK -> kiosk?.lock() ?: false
                UNLOCK -> kiosk?.unlock() ?: false
                RELOAD_LOCK_SCHEDULES -> kiosk?.reloadSchedules() ?: false
                UPDATE_CALL_POLICY -> calls?.updatePolicy() ?: false
                RELOAD_ANTI_THEFT -> antiTheft?.reload() ?: false
                REQUEST_DEVICE_INFO -> validRequestId(command)?.let { deviceInfo?.reply(it) } ?: false
                else -> false
            }
            val status = if (carried) OK else ERROR
            done.record(command.id, status)
            return status
        } finally {
            synchronized(inProgress) { inProgress.remove(command.id) }
        }
    }

    /** The command's `request_id` when it is an integer >= 1 (contract); `null` otherwise. */
    private fun validRequestId(command: WireCommand): Long? {
        val raw = command.requestId as? JsonPrimitive ?: return null
        if (raw.isString) return null
        return raw.longOrNull?.takeIf { it >= 1 }
    }

    private inner class Listener(private val mine: Int, private val base: HttpUrl, private val id: String) :
        WebSocketListener() {
        private var ended = false

        /** A connection ends once: closing, closed and failure may all arrive for the same one. */
        private fun end() {
            synchronized(this) {
                if (ended) return
                ended = true
            }
            dropped(mine)
        }

        override fun onOpen(webSocket: WebSocket, response: Response) {
            synchronized(this@CommandChannel) {
                if (mine != generation) return
                state = ChannelState.CONNECTED
                failures = 0
            }
            scope.launch {
                acks.flush(base, id)
                // Commands left pending while the connection was down (#32). The server also sends its pending
                // commands over the new connection; each one is delivered once, by one of the two.
                acks.pending(base, id)?.forEach { execute(it, mine, base, id) }
            }
        }

        override fun onMessage(webSocket: WebSocket, text: String) {
            val command = try {
                CommandJson.decodeFromString<WireCommand>(text)
            } catch (e: IllegalArgumentException) {
                return
            }
            execute(command, mine, base, id)
        }

        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
            webSocket.close(NORMAL_CLOSURE, null)
            end()
        }

        override fun onClosed(webSocket: WebSocket, code: Int, reason: String) = end()

        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) = end()
    }

    companion object {
        const val REQUEST_LOCATION = "REQUEST_LOCATION"
        const val LOCK = "LOCK"
        const val UNLOCK = "UNLOCK"
        const val RELOAD_LOCK_SCHEDULES = "RELOAD_LOCK_SCHEDULES"
        const val UPDATE_CALL_POLICY = "UPDATE_CALL_POLICY"
        const val RELOAD_ANTI_THEFT = "RELOAD_ANTI_THEFT"
        const val REQUEST_DEVICE_INFO = "REQUEST_DEVICE_INFO"
        const val OK = "ok"
        const val ERROR = "error"
        private const val NORMAL_CLOSURE = 1000

        /** Waits before each reconnection after a drop: from 2 s, doubling, up to 5 min. */
        val RECONNECT_WAITS_MS: List<Long> = listOf(2_000L, 4_000L, 8_000L, 16_000L, 32_000L, 64_000L, 128_000L, 300_000L)
    }
}

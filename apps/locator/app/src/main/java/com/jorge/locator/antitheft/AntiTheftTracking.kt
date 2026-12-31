package com.jorge.locator.antitheft

import com.jorge.locator.commands.AntiTheftStatusHandler
import com.jorge.locator.location.Battery
import com.jorge.locator.queue.writeAtomically
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.longOrNull
import java.io.File
import java.io.IOException

/** The anti-theft state the server answers: [endsAt] is server time (Unix ms), `null` when not active. */
data class AntiTheftState(val active: Boolean, val endsAt: Long?) {
    fun isActiveAt(nowMs: Long): Boolean = active && endsAt != null && endsAt > nowMs

    companion object {
        val NONE = AntiTheftState(false, null)
    }
}

/** Parses the `200` body of `GET /anti-theft-status/{device}`; `null` when it is not the contract's shape. */
fun parseAntiTheftState(text: String): AntiTheftState? {
    val obj = try {
        Json.parseToJsonElement(text) as? JsonObject
    } catch (e: IllegalArgumentException) {
        null
    } ?: return null
    val active = (obj["active"] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull ?: return null
    val endsAt = when (val raw = obj["ends_at"]) {
        null -> return null
        JsonNull -> null
        is JsonPrimitive -> raw.takeIf { !it.isString }?.longOrNull ?: return null
        else -> return null
    }
    return AntiTheftState(active, endsAt)
}

/** What the core needs: the known state and its changes. */
interface AntiTheftSource {
    /** Follows the state: returns the known one now and asks the server once, in the background. */
    fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState

    fun stop()
}

object NoAntiTheft : AntiTheftSource {
    override fun start(onChange: (AntiTheftState) -> Unit) = AntiTheftState.NONE

    override fun stop() = Unit
}

/** The known anti-theft state saved in `anti-theft.json` under [dir]. */
class AntiTheftStore(dir: File) {
    private val file = File(dir, FILE)

    /** The saved state; [AntiTheftState.NONE] when it is missing, unreadable or not the shape. */
    fun load(): AntiTheftState = try {
        if (file.isFile) parseAntiTheftState(file.readText()) ?: AntiTheftState.NONE else AntiTheftState.NONE
    } catch (e: IOException) {
        AntiTheftState.NONE
    }

    /** Saves [state]; a failed write is ignored (kept in memory by [AntiTheftTracking]). */
    fun save(state: AntiTheftState) {
        try {
            writeAtomically(file, """{"active":${state.active},"ends_at":${state.endsAt}}""")
        } catch (e: IOException) {
            // Kept in memory only.
        }
    }

    private companion object {
        const val FILE = "anti-theft.json"
    }
}

/** The known anti-theft state for tracking: saved in [store], refreshed by [fetch]. */
class AntiTheftTracking(
    private val store: AntiTheftStore,
    private val fetch: suspend () -> AntiTheftState?,
    private val scope: CoroutineScope,
) : AntiTheftSource, AntiTheftStatusHandler {
    private val mutex = Mutex()

    @Volatile
    private var listener: ((AntiTheftState) -> Unit)? = null

    @Volatile
    var known: AntiTheftState = store.load()
        private set

    override fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState {
        listener = onChange
        scope.launch { refresh() }
        return known
    }

    override fun stop() {
        listener = null
    }

    override suspend fun statusChanged(): Boolean = refresh()

    /** `true` when a valid answer was obtained, saved and told; `false` leaves everything as it was. */
    suspend fun refresh(): Boolean = mutex.withLock {
        val state = try {
            fetch()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            null
        } ?: return@withLock false
        known = state
        store.save(state)
        listener?.invoke(state)
        true
    }
}

const val HIGH_FREQUENCY_MIN_PCT = 5

/** Under 5 % and unplugged; an unreadable battery is not low. */
fun batteryTooLow(battery: Battery?): Boolean =
    battery != null && !battery.charging && battery.level < HIGH_FREQUENCY_MIN_PCT

fun highFrequencyAt(state: AntiTheftState, battery: Battery?, nowMs: Long): Boolean =
    state.isActiveAt(nowMs) && !batteryTooLow(battery)

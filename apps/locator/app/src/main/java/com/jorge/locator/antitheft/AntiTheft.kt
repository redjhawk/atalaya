package com.jorge.locator.antitheft

import com.jorge.locator.commands.AntiTheftStatusHandler
import com.jorge.locator.status.AntiTheftView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.longOrNull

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

/** The known anti-theft state for tracking: saved in [store], refreshed by [fetch], told to the listener. */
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

/**
 * State holder of the «Modo antirrobo» section: one request at a time, touched only on the main thread. A failure is
 * shown once and never retried or stored; only a new tap or refresh sends again.
 */
class AntiTheft(
    private val network: AntiTheftNetwork,
    private val scope: CoroutineScope,
    private val onChange: () -> Unit,
) {
    var view: AntiTheftView = AntiTheftView.Consulting
        private set

    private var busy = false

    fun refresh() {
        if (busy) return
        start(AntiTheftView.Consulting) {
            when (val reply = network.status()) {
                is AntiTheftReply.Active -> AntiTheftView.Active(reply.endsAtMs)
                AntiTheftReply.Inactive -> AntiTheftView.Inactive()
                AntiTheftReply.Failed -> AntiTheftView.QueryFailed
            }
        }
    }

    fun activate() {
        if (busy || view !is AntiTheftView.Inactive) return
        start(AntiTheftView.Activating) {
            when (val reply = network.activate()) {
                is AntiTheftReply.Active -> AntiTheftView.Active(reply.endsAtMs)
                AntiTheftReply.Inactive, AntiTheftReply.Failed -> AntiTheftView.Inactive(failed = true)
            }
        }
    }

    private fun start(pending: AntiTheftView, request: suspend () -> AntiTheftView) {
        busy = true
        show(pending)
        scope.launch {
            val result = request()
            withContext(Dispatchers.Main) {
                busy = false
                show(result)
            }
        }
    }

    private fun show(next: AntiTheftView) {
        view = next
        onChange()
    }
}

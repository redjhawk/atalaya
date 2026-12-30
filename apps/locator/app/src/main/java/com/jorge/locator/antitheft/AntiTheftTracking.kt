package com.jorge.locator.antitheft

import com.jorge.locator.commands.AntiTheftStatusHandler
import com.jorge.locator.location.Battery
import kotlinx.coroutines.CoroutineScope
import java.io.File

/** The anti-theft state the server answers: [endsAt] is server time (Unix ms), `null` when not active. */
data class AntiTheftState(val active: Boolean, val endsAt: Long?) {
    fun isActiveAt(nowMs: Long): Boolean = false

    companion object {
        val NONE = AntiTheftState(false, null)
    }
}

/** Parses the `200` body of `GET /anti-theft-status/{device}`; `null` when it is not the contract's shape. */
fun parseAntiTheftState(text: String): AntiTheftState? = null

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

/** The known anti-theft state saved in `anti-theft.json` under [dir]. Not implemented yet. */
class AntiTheftStore(private val dir: File) {
    fun load(): AntiTheftState = AntiTheftState.NONE

    fun save(state: AntiTheftState) = Unit
}

/** The known anti-theft state for tracking: saved in [store], refreshed by [fetch]. Not implemented yet. */
class AntiTheftTracking(
    private val store: AntiTheftStore,
    private val fetch: suspend () -> AntiTheftState?,
    private val scope: CoroutineScope,
) : AntiTheftSource, AntiTheftStatusHandler {
    var known: AntiTheftState = AntiTheftState.NONE
        private set

    override fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState = known

    override fun stop() = Unit

    override suspend fun statusChanged(): Boolean = false

    suspend fun refresh(): Boolean = false
}

const val HIGH_FREQUENCY_MIN_PCT = 5

fun batteryTooLow(battery: Battery?): Boolean = false

fun highFrequencyAt(state: AntiTheftState, battery: Battery?, nowMs: Long): Boolean = false

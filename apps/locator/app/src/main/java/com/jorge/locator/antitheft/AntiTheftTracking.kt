package com.jorge.locator.antitheft

import com.jorge.locator.commands.AntiTheftStatusHandler
import com.jorge.locator.location.Battery
import kotlinx.coroutines.CoroutineScope
import java.io.File

/** The anti-theft state the server answers: [endsAt] is server time (Unix ms), `null` when not active. */
data class AntiTheftState(val active: Boolean, val endsAt: Long?) {
    companion object {
        val NONE = AntiTheftState(false, null)
    }
}

/** Parses the `200` body of `GET /anti-theft-status/{device}`. Not implemented yet. */
@Suppress("UNUSED_PARAMETER")
fun parseAntiTheftState(text: String): AntiTheftState? = null

/** What the core needs: the known state and its changes. */
interface AntiTheftSource {
    fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState

    fun stop()
}

object NoAntiTheft : AntiTheftSource {
    override fun start(onChange: (AntiTheftState) -> Unit) = AntiTheftState.NONE

    override fun stop() = Unit
}

/** The known anti-theft state saved under [dir]. Not implemented yet. */
@Suppress("UNUSED_PARAMETER")
class AntiTheftStore(dir: File) {
    fun load(): AntiTheftState = AntiTheftState.NONE

    fun save(state: AntiTheftState) = Unit
}

/** The known anti-theft state for tracking. Not implemented yet. */
@Suppress("UNUSED_PARAMETER")
class AntiTheftTracking(
    store: AntiTheftStore,
    fetch: suspend () -> AntiTheftState?,
    scope: CoroutineScope,
) : AntiTheftSource, AntiTheftStatusHandler {
    var known: AntiTheftState = AntiTheftState.NONE
        private set

    override fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState = known

    override fun stop() = Unit

    override suspend fun statusChanged(): Boolean = false

    suspend fun refresh(): Boolean = false
}

@Suppress("UNUSED_PARAMETER")
fun highFrequencyAt(state: AntiTheftState, battery: Battery?, nowMs: Long): Boolean = false

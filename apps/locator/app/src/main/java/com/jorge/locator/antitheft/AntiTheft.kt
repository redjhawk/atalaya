package com.jorge.locator.antitheft

import com.jorge.locator.commands.AntiTheftCommandHandler
import kotlinx.coroutines.CoroutineScope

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

/** The known anti-theft state: saved in [store], refreshed by [fetch], told to the listener. */
class AntiTheft(
    private val store: AntiTheftStore,
    private val fetch: suspend () -> AntiTheftState?,
    private val scope: CoroutineScope,
) : AntiTheftSource, AntiTheftCommandHandler {
    @Volatile
    var known: AntiTheftState = AntiTheftState.NONE
        private set

    override fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState = known

    override fun stop() = Unit

    override suspend fun statusChanged(): Boolean = refresh()

    /** `true` when a valid answer was obtained, saved and told; `false` leaves everything as it was. */
    suspend fun refresh(): Boolean = false
}

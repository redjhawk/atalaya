package com.jorge.locator.contacts

import android.Manifest.permission.READ_CONTACTS
import com.jorge.locator.location.Clock
import com.jorge.locator.status.PermissionState
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The device agenda; may throw (security error, null cursor). */
fun interface ContactSource {
    fun read(): List<RawContact>
}

/** The two server calls of a sync. */
interface ContactsNetwork {
    /** The policy's default region; null when not obtained. */
    suspend fun region(): String?

    /** True only when the sync was accepted. */
    suspend fun send(body: String): Boolean
}

/** Sends the agenda to the server: on service start, after a change, every 24 hours, with retries. */
class ContactSync(
    private val clock: Clock,
    private val permissions: PermissionState,
    private val source: ContactSource,
    private val network: ContactsNetwork,
    private val store: SyncStore,
    private val scope: CoroutineScope,
) {
    private enum class Outcome { ACCEPTED, FAILED, NO_PERMISSION }

    private val lock = Any()
    private var running = false
    private var again = false
    private var timer: Job? = null
    private var retryPending = false
    private var debouncePending = false
    private var backoffMs = FIRST_RETRY_MS

    fun serviceStarted() = request()

    fun agendaChanged() = synchronized(lock) {
        debouncePending = true
        arm(DEBOUNCE_MS)
    }

    fun networkAvailable() {
        if (synchronized(lock) { retryPending }) request()
    }

    private fun request() = synchronized(lock) {
        timer?.cancel()
        timer = null
        debouncePending = false
        if (running) {
            again = true
        } else {
            running = true
            scope.launch { runLoop() }
        }
    }

    private suspend fun runLoop() {
        try {
            var outcome: Outcome
            do {
                synchronized(lock) { again = false }
                outcome = once()
            } while (synchronized(lock) { again.also { if (!it) settle(outcome) } })
        } catch (e: CancellationException) {
            synchronized(lock) { running = false }
            throw e
        }
    }

    /**
     * Ends a run: arms the next wake-up for [outcome], unless an agenda change
     * arrived during the run, whose debounce timer stays armed. Called under [lock].
     */
    private fun settle(outcome: Outcome) {
        running = false
        if (outcome == Outcome.FAILED) retryPending = true
        if (debouncePending) return
        when (outcome) {
            Outcome.ACCEPTED -> arm(DAY_MS)
            Outcome.FAILED -> {
                arm(backoffMs)
                backoffMs = minOf(backoffMs * 2, MAX_RETRY_MS)
            }
            Outcome.NO_PERMISSION -> {
                val due = store.dueAt()?.minus(clock.nowMs())
                arm(if (due != null && due > 0) due else DAY_MS)
            }
        }
    }

    private suspend fun once(): Outcome {
        if (!permissions.isGranted(READ_CONTACTS)) {
            synchronized(lock) { retryPending = false }
            return Outcome.NO_PERMISSION
        }
        val accepted = try {
            network.region()?.let(store::saveRegion)
            val region = store.region()
            network.send(encodePhoto(buildPhoto(source.read(), region)))
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // Discarded unlogged: its message may carry agenda data.
            false
        }
        if (!accepted) return Outcome.FAILED
        store.saveDueAt(clock.nowMs() + DAY_MS)
        synchronized(lock) {
            retryPending = false
            backoffMs = FIRST_RETRY_MS
        }
        return Outcome.ACCEPTED
    }

    /** Replaces the pending wake-up with one in [ms]. Called under [lock]. */
    private fun arm(ms: Long) {
        timer?.cancel()
        timer = scope.launch {
            delay(ms)
            request()
        }
    }

    private companion object {
        const val DEBOUNCE_MS = 10_000L
        const val FIRST_RETRY_MS = 30_000L
        const val MAX_RETRY_MS = 1_800_000L
        const val DAY_MS = 24 * 60 * 60 * 1_000L
    }
}

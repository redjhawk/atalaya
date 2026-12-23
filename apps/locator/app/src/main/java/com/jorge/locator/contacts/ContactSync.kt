package com.jorge.locator.contacts

import com.jorge.locator.location.Clock
import com.jorge.locator.status.PermissionState
import kotlinx.coroutines.CoroutineScope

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
@Suppress("UNUSED_PARAMETER", "unused")
class ContactSync(
    private val clock: Clock,
    private val permissions: PermissionState,
    private val source: ContactSource,
    private val network: ContactsNetwork,
    private val store: SyncStore,
    private val scope: CoroutineScope,
) {
    fun serviceStarted() = Unit

    fun agendaChanged() = Unit

    fun networkAvailable() = Unit
}

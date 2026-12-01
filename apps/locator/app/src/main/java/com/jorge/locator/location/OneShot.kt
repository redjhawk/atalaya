package com.jorge.locator.location

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred

class OneShot(
    private val source: LocationSource,
    private val device: DeviceState,
    private val cache: LastFixCache,
    private val clock: Clock,
    private val scope: CoroutineScope,
) {
    // TODO(issue #26): stub, implementation pending; the report never completes.
    @Synchronized
    fun request(): Deferred<Report> = CompletableDeferred()

    companion object {
        const val TIME_LIMIT_MS = 30_000L
        const val MAX_LAST_KNOWN_AGE_MS = 120_000L
    }
}

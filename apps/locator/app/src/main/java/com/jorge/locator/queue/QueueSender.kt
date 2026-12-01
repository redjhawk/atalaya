package com.jorge.locator.queue

import com.jorge.locator.location.Clock
import com.jorge.locator.location.Report
import kotlinx.coroutines.CoroutineScope

/** Decides when the queue is sent and retries failed batches. */
class QueueSender(
    private val queue: OfflineQueue,
    private val client: TelemetryClient,
    private val deviceIds: DeviceIdStore,
    private val address: DeviceApiAddress,
    private val connectivity: Connectivity,
    private val clock: Clock,
    private val scope: CoroutineScope,
) {
    fun start() {
    }

    fun enqueue(report: Report) {
    }

    companion object {
        val RETRY_WAITS_MS: List<Long> = listOf(30_000L, 60_000L, 120_000L, 240_000L, 480_000L, 900_000L)
    }
}

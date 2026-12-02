package com.jorge.locator.queue

import com.jorge.locator.location.Clock
import com.jorge.locator.location.Fix
import com.jorge.locator.location.Report
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.IOException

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
    private val triggers = Channel<Unit>(Channel.CONFLATED)
    private var failures = 0
    private var retryJob: Job? = null

    fun start() {
        connectivity.onAvailable { trigger() }
        scope.launch { for (t in triggers) attempt() }
        trigger()
    }

    /** Queues [report] (blocking file write, any thread, never throws) and triggers an attempt. */
    fun enqueue(report: Report) {
        queue.add(report)
        attemptSoon()
    }

    /** Queues a tracking point (a fix without sample) and triggers an attempt, as [enqueue] of a report. */
    fun enqueue(fix: Fix) {
        queue.add(fix)
        attemptSoon()
    }

    private fun attemptSoon() {
        try {
            deviceIds.id()
        } catch (e: IOException) {
            // The attempt retries creating it.
        }
        trigger()
    }

    /** Attempts a send now, as when the network comes back. */
    fun wake() = trigger()

    private fun trigger() {
        triggers.trySend(Unit)
    }

    private fun attempt() {
        val api = address.current() ?: return
        if (!connectivity.isAvailable()) return
        val deviceId = try {
            deviceIds.id()
        } catch (e: IOException) {
            return failed()
        }
        val sent = mutableSetOf<String>()
        var unconfirmed = false
        while (true) {
            val batch = queue.nextBatch(sent) ?: break
            val fixIds = batch.fixes.map { it.id }
            val sampleIds = batch.samples.map { it.id }
            sent += fixIds
            sent += sampleIds
            when (val result = client.send(api, deviceId, batch)) {
                is SendResult.Confirmed -> {
                    queue.remove(
                        result.confirmation.fixes.filter { it in fixIds },
                        result.confirmation.samples.filter { it in sampleIds },
                    )
                    queue.markConfirmed(clock.nowMs())
                    val confirmed = result.confirmation.fixes.toSet() + result.confirmation.samples
                    if (confirmed.containsAll(fixIds + sampleIds)) failures = 0 else unconfirmed = true
                }
                SendResult.Rejected -> queue.remove(fixIds, sampleIds)
                SendResult.Failed -> return failed()
            }
        }
        // Items a 200 left out stay queued and are retried later (FR-OFFQUEUE-012).
        if (unconfirmed) failed() else retryJob?.cancel()
    }

    private fun failed() {
        failures++
        retryJob?.cancel()
        val wait = RETRY_WAITS_MS[minOf(failures, RETRY_WAITS_MS.size) - 1]
        retryJob = scope.launch {
            delay(wait)
            trigger()
        }
    }

    companion object {
        val RETRY_WAITS_MS: List<Long> = listOf(30_000L, 60_000L, 120_000L, 240_000L, 480_000L, 900_000L)
    }
}

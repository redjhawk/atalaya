package com.jorge.locator.queue

import com.jorge.locator.location.Clock
import com.jorge.locator.location.Report
import java.io.File

/** Persistent queue of fixes and samples waiting to be sent. */
class OfflineQueue(private val dir: File, private val clock: Clock) : QueueStatus {
    @Synchronized
    fun add(report: Report) {
    }

    @Synchronized
    fun nextBatch(exclude: Set<String>): Batch? = null

    @Synchronized
    fun remove(fixIds: Collection<String>, sampleIds: Collection<String>) {
    }

    @Synchronized
    fun markConfirmed(atMs: Long) {
    }

    @Synchronized
    override fun count(): Int = 0

    @Synchronized
    override fun lastConfirmedMs(): Long? = null

    companion object {
        const val MAX_ELEMENTS = 5000
        const val MAX_AGE_MS = 86_400_000L
        const val MAX_BATCH_ITEMS = 500
    }
}

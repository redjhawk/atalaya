package com.jorge.locator.queue

/** What the status screen reads of the offline queue. */
interface QueueStatus {
    /** Unix ms of the last confirmed batch, or null when none. */
    fun lastConfirmedMs(): Long?

    fun count(): Int
}

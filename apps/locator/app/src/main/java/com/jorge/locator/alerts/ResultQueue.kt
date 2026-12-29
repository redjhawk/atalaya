package com.jorge.locator.alerts

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * The `unsent` list of the store (TS-ANTIALERT-019). A result is stored before it is posted and leaves the list once
 * the server stored it (`200`) or rejected it for good (`400`). [lock] guards every store change.
 */
internal class ResultQueue(private val api: AlertsApi, private val store: AlertStore, private val lock: Mutex) {
    /** Stores [result], then tries to post it. */
    suspend fun add(result: ResultBody) {
        lock.withLock {
            val data = store.read()
            store.write(data.copy(unsent = data.unsent + result))
        }
        send(result)
    }

    /** Posts the stored results, oldest first, until one has to be retried later. */
    suspend fun flush() {
        val pending = lock.withLock { store.read().unsent }
        for (result in pending) {
            if (send(result) == PostOutcome.RETRY) return
        }
    }

    private suspend fun send(result: ResultBody): PostOutcome {
        val outcome = withContext(Dispatchers.IO) { api.post(result) }
        if (outcome == PostOutcome.STORED || outcome == PostOutcome.REJECTED) {
            lock.withLock {
                val data = store.read()
                val index = data.unsent.indexOf(result)
                if (index >= 0) store.write(data.copy(unsent = data.unsent.filterIndexed { i, _ -> i != index }))
            }
        }
        return outcome
    }
}

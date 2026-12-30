package com.jorge.locator.alerts

import com.jorge.locator.commands.AntiTheftCommandHandler
import com.jorge.locator.kiosk.DeviceZone
import com.jorge.locator.location.Clock
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

private const val CALL_MS = 30_000L

/**
 * Queries the alerts, alerts the new events by SMS and calls, and reports each result (TS-ANTIALERT-017).
 *
 * Queries update the store under [lock] and queue their work; one worker runs the queued alert rounds and result
 * flushes one after the other, so alerts never overlap and go in the order they were found.
 */
class AlertEngine(
    private val clock: Clock,
    private val zone: DeviceZone,
    private val lastFix: LastFix,
    private val sms: SmsSender,
    private val dialer: Dialer,
    private val pause: Pause,
    private val api: AlertsApi,
    private val store: AlertStore,
    private val scope: CoroutineScope,
    private val endAlarm: EndAlarm,
    private val guard: AlertCallGuard,
) : AntiTheftCommandHandler {
    private val lock = Mutex()
    private val results = ResultQueue(api, store, lock)
    private val tasks = Channel<suspend () -> Unit>(Channel.UNLIMITED)

    @Volatile
    private var lastQueryFailed = true

    init {
        scope.launch {
            for (task in tasks) {
                try {
                    task()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    // A failed task never stops the later ones; what it did not finish stays in the store.
                }
            }
        }
    }

    /** Queries route 1 and handles the answer; `true` only on a `200`. */
    override suspend fun reload(): Boolean {
        val query = withContext(Dispatchers.IO) { api.fetch() }
        lastQueryFailed = query == null
        if (query == null) return false
        lock.withLock { onQuery(query) }
        return true
    }

    /** Query, flush, arm the end alarm. */
    suspend fun onServiceStarted() {
        if (!reload()) enqueue { results.flush() }
        lock.withLock { armEnd(store.read().state.activation) }
    }

    /** Query again when the last one failed, then flush. */
    suspend fun networkAvailable() {
        if (lastQueryFailed) reload()
        enqueue { results.flush() }
    }

    /** The end alarm went off. */
    suspend fun onEndDue() {
        lock.withLock {
            val data = store.read()
            val activation = data.state.activation ?: return
            if (activation.closedLocally || clock.nowMs() < activation.endsAt) return
            val closed = activation.copy(closedLocally = true)
            val end = AlertEvent(activation.id, EXPIRED, activation.endsAt)
            val known = end in data.alerted
            store.write(
                data.copy(
                    state = data.state.copy(activation = closed),
                    alerted = if (known) data.alerted else data.alerted + end,
                ),
            )
            armEnd(closed)
            if (!known) enqueue { round(end) }
        }
    }

    /** Returns once every queued alert and result flush has run. */
    suspend fun awaitIdle() {
        val done = CompletableDeferred<Unit>()
        enqueue { done.complete(Unit) }
        done.await()
    }

    /** Stores what [query] says, marks its new events alerted and queues their alerts. Runs under [lock]. */
    private fun onQuery(query: AlertQuery) {
        val data = store.read()
        val local = data.state.activation
        val activation = activationOf(query, local)
        val unsent = if (local != null && endedElsewhere(local, query)) {
            data.unsent.filterNot { it.activationId == local.id && it.type == EXPIRED && it.at == local.endsAt }
        } else {
            data.unsent
        }
        val fresh = query.pending.distinct().filter { it !in data.alerted }
        store.write(
            AlertData(
                state = AlertState(query.deviceName, activation, query.numbers),
                alerted = data.alerted + fresh,
                unsent = unsent,
            ),
        )
        val alert = toAlert(fresh)
        fresh.filter { it != alert }.sortedBy { it.at }.forEach { event ->
            offline(event, query.numbers)?.let { body -> enqueue { results.add(body) } }
        }
        if (alert != null) enqueue { round(alert) }
        enqueue { results.flush() }
        armEnd(activation)
    }

    private fun activationOf(query: AlertQuery, local: StoredActivation?): StoredActivation? {
        val id = query.activationId ?: return null
        val endsAt = query.endsAt ?: return null
        if (!query.active) return null
        val closed = local != null && local.closedLocally && local.id == id && local.endsAt == endsAt
        return StoredActivation(id, endsAt, closed)
    }

    /** The query shows the locally ended activation closed or renewed without its `EXPIRED` (FR-ANTIALERT-052). */
    private fun endedElsewhere(local: StoredActivation, query: AlertQuery): Boolean {
        if (!local.closedLocally) return false
        if (query.active) return query.activationId != local.id || query.endsAt != local.endsAt
        return AlertEvent(local.id, EXPIRED, local.endsAt) !in query.pending
    }

    /** The latest new event, or null when it closes an activation that also started unseen (FR-ANTIALERT-040, 041). */
    private fun toAlert(fresh: List<AlertEvent>): AlertEvent? {
        val latest = fresh.withIndex().maxWithOrNull(compareBy({ it.value.at }, { it.index }))?.value ?: return null
        val closes = latest.type == DEACTIVATED || latest.type == EXPIRED
        val startedUnseen = fresh.any { it.activationId == latest.activationId && it.type == ACTIVATED }
        return if (closes && startedUnseen) null else latest
    }

    private fun offline(event: AlertEvent, numbers: List<AlertNumber>): ResultBody? {
        if (numbers.isEmpty()) return null
        val none = StatusBody(NOT_SENT_OFFLINE, null, null)
        return ResultBody(event.activationId, event.type, event.at, numbers.map { ResultEntry(it.name, it.number, none, none) })
    }

    private fun armEnd(activation: StoredActivation?) {
        if (activation == null || activation.closedLocally) endAlarm.cancel() else endAlarm.arm(activation.endsAt)
    }

    private fun enqueue(task: suspend () -> Unit) {
        tasks.trySend(task)
    }

    /** Every SMS in list order, then every call, each hung up 30 s after dialing started (FR-ANTIALERT-044, 048). */
    private suspend fun round(event: AlertEvent) {
        val state = lock.withLock { store.read().state }
        val text = AlertTexts.sms(
            event.type,
            event.at,
            state.activation?.endsAt,
            state.deviceName.orEmpty(),
            zone.zone(),
            lastFix.latest(),
            clock.nowMs(),
        )
        for (number in state.numbers) {
            results.add(result(event, number, sms = sendSms(number.number, text)))
        }
        for (number in state.numbers) {
            results.add(result(event, number, call = call(number.number)))
        }
    }

    private fun result(event: AlertEvent, number: AlertNumber, sms: StatusBody? = null, call: StatusBody? = null) =
        ResultBody(event.activationId, event.type, event.at, listOf(ResultEntry(number.name, number.number, sms, call)))

    private suspend fun sendSms(number: String, text: String): StatusBody {
        val outcome = withContext(Dispatchers.IO) {
            try {
                sms.send(number, text)
            } catch (e: SecurityException) {
                SendOutcome.Failed(Reason.NO_PERMISSION)
            } catch (e: Exception) {
                SendOutcome.Failed(Reason.ERROR)
            }
        }
        return when (outcome) {
            is SendOutcome.Sent -> StatusBody("sent", outcome.atMs, null)
            is SendOutcome.Failed -> failed(outcome.reason)
        }
    }

    private suspend fun call(number: String): StatusBody {
        guard.allow(number)
        try {
            val outcome = withContext(Dispatchers.IO) {
                try {
                    dialer.dial(number)
                } catch (e: SecurityException) {
                    DialOutcome.Failed(Reason.NO_PERMISSION)
                } catch (e: Exception) {
                    DialOutcome.Failed(Reason.ERROR)
                }
            }
            return when (outcome) {
                is DialOutcome.Failed -> failed(outcome.reason)
                is DialOutcome.Dialing -> {
                    pause.until(clock, outcome.startMs + CALL_MS)
                    hangUp()
                    StatusBody("done", outcome.startMs, null)
                }
            }
        } finally {
            guard.clear()
        }
    }

    /** Without `ANSWER_PHONE_CALLS` the call stays up; it is still `done` (FR-ANTIALERT-055). */
    private fun hangUp() {
        try {
            dialer.hangUp()
        } catch (e: Exception) {
            // The call ends when the other side or the network ends it.
        }
    }

    private fun failed(reason: Reason) = StatusBody("failed", clock.nowMs(), reason.wire)

    private companion object {
        const val NOT_SENT_OFFLINE = "not_sent_offline"
    }
}

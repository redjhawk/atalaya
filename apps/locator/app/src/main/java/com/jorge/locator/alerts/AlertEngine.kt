package com.jorge.locator.alerts

import com.jorge.locator.commands.AntiTheftCommandHandler
import com.jorge.locator.kiosk.DeviceZone
import com.jorge.locator.location.Clock
import kotlinx.coroutines.CoroutineScope

/** Queries the alerts, alerts the new events by SMS and calls, and reports each result (TS-ANTIALERT-017). */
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
    /** Queries route 1 and handles the answer; `true` only on a `200`. */
    override suspend fun reload(): Boolean = false

    /** Query, flush, arm the end alarm. */
    suspend fun onServiceStarted() {}

    /** Query again when the last one failed, then flush. */
    suspend fun networkAvailable() {}

    /** The end alarm went off. */
    suspend fun onEndDue() {}

    /** Returns once every queued alert and result flush has run. */
    suspend fun awaitIdle() {}
}

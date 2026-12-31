package com.jorge.locator.foreground

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.antitheft.AntiTheftSource
import com.jorge.locator.antitheft.AntiTheftState
import com.jorge.locator.antitheft.NoAntiTheft
import com.jorge.locator.antitheft.highFrequencyAt
import com.jorge.locator.location.Battery
import com.jorge.locator.location.Clock
import com.jorge.locator.location.DeviceState
import com.jorge.locator.location.Fix
import com.jorge.locator.location.LastFixCache
import com.jorge.locator.location.LocationSource
import com.jorge.locator.location.OneShot
import com.jorge.locator.location.Report
import com.jorge.locator.location.TrackingState
import com.jorge.locator.location.sampleAt
import com.jorge.locator.status.PermissionState
import com.jorge.locator.tracking.ActivityRecognition
import com.jorge.locator.tracking.BatteryMonitor
import com.jorge.locator.tracking.Tracker
import com.jorge.locator.tracking.TrackingLocation
import com.jorge.locator.tracking.reducedAfter
import com.jorge.locator.tracking.trackingStateOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** A start as Android delivers it; `null` in [LocationServiceCore.onStart] is the restart after a kill. */
data class StartIntent(val action: String? = null, val extraKeys: Set<String> = emptySet())

enum class AfterKill { RESTART, DO_NOT_RESTART }

/** The location service's behaviour: state, notification text, permission rules and restart policy. */
class LocationServiceCore(
    source: LocationSource,
    private val device: DeviceState,
    private val cache: LastFixCache,
    private val clock: Clock,
    private val permissions: PermissionState,
    private val surface: NotificationSurface,
    private val scope: CoroutineScope,
    tracking: TrackingLocation,
    recognition: ActivityRecognition,
    playServices: Boolean,
    private val battery: BatteryMonitor,
    private val antiTheft: AntiTheftSource = NoAntiTheft,
    private val onReport: (Report) -> Unit = {},
    onPoint: (Fix) -> Unit = {},
) {
    private enum class State { STOPPED, IDLE, BUSY }

    private val oneShot = OneShot(source, device, cache, clock, scope, onReport, tracking = { stateForSample() })
    private val tracker =
        Tracker(tracking, recognition, permissions, playServices, scope, clock, onPoint, onStillChange = ::reportIfChanged)
    private var state = State.STOPPED
    private var watched: Deferred<Report>? = null
    private var reduced = false
    private var watchingBattery = false
    private var lastSent: TrackingState? = null
    private var checking: Job? = null
    private var known = AntiTheftState.NONE
    private var lastBattery: Battery? = null
    private var highFrequency = false
    private var watchingAntiTheft = false
    private var expiry: Job? = null

    /**
     * Handles one start; no start ever stops a running service. A late dismissal of a stopped
     * service stops the start it caused, so the service never stays started without a notification.
     */
    fun onStart(intent: StartIntent?): AfterKill {
        if (intent?.action == ACTION_DISMISSED && state == State.STOPPED) {
            stop()
            return AfterKill.DO_NOT_RESTART
        }
        when {
            intent == null || intent.action == ACTION_BOOT -> onBootOrRestart()
            intent.action == ACTION_DISMISSED -> onDismissed()
            else -> onFixStart()
        }
        return AfterKill.RESTART
    }

    /**
     * A fix asked by a command (#31): the same as a start, returning the one-shot to wait for; `null` when the service
     * cannot run in the foreground.
     */
    fun requestFix(): Deferred<Report>? = onFixStart()

    private fun onFixStart(): Deferred<Report>? {
        if (!permissions.isGranted(POST_NOTIFICATIONS)) {
            cache.write(null)
            stop()
            return null
        }
        watchBattery()
        watchAntiTheft()
        state = State.BUSY
        foreground()
        if (canRunIdle(permissions)) tracker.start()
        // The one-shot report is the start sample.
        lastSent = trackingState()
        checkPeriodically()
        val request = oneShot.request()
        if (request !== watched) {
            watched = request
            scope.launch {
                request.join()
                ended(request)
            }
        }
        return request
    }

    private fun onBootOrRestart() {
        when {
            state != State.STOPPED -> foreground()
            canRunIdle(permissions) -> {
                watchBattery()
                watchAntiTheft()
                state = State.IDLE
                foreground()
                tracker.start()
                reportState()
                checkPeriodically()
            }
            else -> stop()
        }
    }

    private fun onDismissed() {
        surface.show(notification())
    }

    private fun ended(request: Deferred<Report>) {
        if (request !== watched) return
        watched = null
        if (canRunIdle(permissions)) {
            state = State.IDLE
            surface.show(notification())
            tracker.start()
        } else {
            stop()
        }
    }

    private fun stop() {
        checking?.cancel()
        checking = null
        expiry?.cancel()
        expiry = null
        antiTheft.stop()
        watchingAntiTheft = false
        highFrequency = false
        known = AntiTheftState.NONE
        lastSent = null
        tracker.stop()
        battery.stop()
        watchingBattery = false
        reduced = false
        state = State.STOPPED
        surface.stop()
    }

    /** Starts following the battery once per run; the first mode comes from the current battery, from normal. */
    private fun watchBattery() {
        if (watchingBattery) return
        watchingBattery = true
        val current = try {
            battery.start(::onBattery)
        } catch (e: RuntimeException) {
            null
        }
        lastBattery = current
        reduced = reducedAfter(false, current)
        tracker.setReduced(reduced)
    }

    /** Applies a battery change at once; only a mode change touches the request and the notification. */
    private fun onBattery(now: Battery?) {
        lastBattery = now
        if (state == State.STOPPED) return
        val next = reducedAfter(reduced, now)
        val changed = next != reduced
        if (changed) {
            reduced = next
            tracker.setReduced(next)
            if (state == State.IDLE) surface.show(notification())
        }
        // The high-frequency mode first, so one sample tells the state both changes give.
        applyMode()
        if (changed) reportIfChanged()
    }

    /** Starts following the anti-theft state once per run; the first mode comes from the known state. */
    private fun watchAntiTheft() {
        if (watchingAntiTheft) return
        watchingAntiTheft = true
        known = antiTheft.start { next -> scope.launch { onAntiTheft(next) } }
        applyMode(initial = true)
    }

    private fun onAntiTheft(next: AntiTheftState) {
        if (state == State.STOPPED) return
        known = next
        applyMode()
    }

    /** Enters or leaves high-frequency tracking by the known state, the battery and the clock; re-arms the expiry. */
    private fun applyMode(initial: Boolean = false) {
        val next = highFrequencyAt(known, lastBattery, clock.nowMs())
        if (next != highFrequency) {
            highFrequency = next
            tracker.setHighFrequency(next)
            if (!initial) reportIfChanged()
        }
        armExpiry()
    }

    private fun armExpiry() {
        expiry?.cancel()
        expiry = null
        val now = clock.nowMs()
        val endsAt = known.endsAt
        if (!known.isActiveAt(now) || endsAt == null) return
        expiry = scope.launch {
            delay(endsAt - now)
            applyMode()
        }
    }

    private fun trackingState(): TrackingState =
        trackingStateOf(hasLocation(permissions), highFrequency, reduced, tracker.stillSince)

    /** The state a sample produced now carries; it becomes the last one reported. */
    private fun stateForSample(): TrackingState = trackingState().also { lastSent = it }

    private fun reportState() {
        onReport(Report(null, device.sampleAt(clock.nowMs(), stateForSample())))
    }

    private fun reportIfChanged() {
        if (state == State.STOPPED || trackingState() == lastSent) return
        reportState()
    }

    /** Android has no callback for the app's own permissions: look every 30 s while running. */
    private fun checkPeriodically() {
        if (checking != null) return
        checking = scope.launch {
            while (true) {
                delay(TRACKING_CHECK_MS)
                applyMode()
                reportIfChanged()
            }
        }
    }

    private fun foreground() {
        val type = if (hasLocation(permissions)) ForegroundType.LOCATION else ForegroundType.SHORT_SERVICE
        surface.startForeground(notification(), type)
    }

    private fun notification(): ServiceNotification =
        ServiceNotification(NOTIFICATION_ID, CHANNEL, notificationText())

    private fun notificationText(): String = when {
        state == State.BUSY -> BUSY_TEXT
        reduced -> REDUCED_TEXT
        else -> IDLE_TEXT
    }

    companion object {
        const val ACTION_BOOT = "com.jorge.locator.action.BOOT"
        const val ACTION_DISMISSED = "com.jorge.locator.action.NOTIFICATION_DISMISSED"
        const val NOTIFICATION_ID = 1
        const val TRACKING_CHECK_MS = 30_000L
        const val IDLE_TEXT = "Rastreo activo"
        const val BUSY_TEXT = "Obteniendo la ubicación"
        const val REDUCED_TEXT = "Rastreo reducido: batería baja"
        val CHANNEL = Channel("location", "Ubicación", Importance.LOW)

        /** Location (fine or coarse) and notifications granted. */
        fun canRunIdle(permissions: PermissionState): Boolean =
            hasLocation(permissions) && permissions.isGranted(POST_NOTIFICATIONS)

        private fun hasLocation(permissions: PermissionState): Boolean =
            permissions.isGranted(ACCESS_FINE_LOCATION) || permissions.isGranted(ACCESS_COARSE_LOCATION)
    }
}

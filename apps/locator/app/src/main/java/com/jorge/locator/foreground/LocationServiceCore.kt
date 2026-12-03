package com.jorge.locator.foreground

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.location.Clock
import com.jorge.locator.location.DeviceState
import com.jorge.locator.location.Fix
import com.jorge.locator.location.LastFixCache
import com.jorge.locator.location.LocationSource
import com.jorge.locator.location.OneShot
import com.jorge.locator.location.Report
import com.jorge.locator.status.PermissionState
import com.jorge.locator.tracking.ActivityRecognition
import com.jorge.locator.tracking.BatteryMonitor
import com.jorge.locator.tracking.Tracker
import com.jorge.locator.tracking.TrackingLocation
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.launch

/** A start as Android delivers it; `null` in [LocationServiceCore.onStart] is the restart after a kill. */
data class StartIntent(val action: String? = null, val extraKeys: Set<String> = emptySet())

enum class AfterKill { RESTART, DO_NOT_RESTART }

/** The location service's behaviour: state, notification text, permission rules and restart policy. */
class LocationServiceCore(
    source: LocationSource,
    device: DeviceState,
    private val cache: LastFixCache,
    clock: Clock,
    private val permissions: PermissionState,
    private val surface: NotificationSurface,
    private val scope: CoroutineScope,
    tracking: TrackingLocation,
    recognition: ActivityRecognition,
    playServices: Boolean,
    @Suppress("UNUSED_PARAMETER") battery: BatteryMonitor,
    onReport: (Report) -> Unit = {},
    onPoint: (Fix) -> Unit = {},
) {
    private enum class State { STOPPED, IDLE, BUSY }

    private val oneShot = OneShot(source, device, cache, clock, scope, onReport)
    private val tracker = Tracker(tracking, recognition, permissions, playServices, scope, onPoint)
    private var state = State.STOPPED
    private var watched: Deferred<Report>? = null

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
        state = State.BUSY
        foreground()
        if (canRunIdle(permissions)) tracker.start()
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
                state = State.IDLE
                foreground()
                tracker.start()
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
        tracker.stop()
        state = State.STOPPED
        surface.stop()
    }

    private fun foreground() {
        val type = if (hasLocation(permissions)) ForegroundType.LOCATION else ForegroundType.SHORT_SERVICE
        surface.startForeground(notification(), type)
    }

    private fun notification(): ServiceNotification =
        ServiceNotification(NOTIFICATION_ID, CHANNEL, if (state == State.BUSY) BUSY_TEXT else IDLE_TEXT)

    companion object {
        const val ACTION_BOOT = "com.jorge.locator.action.BOOT"
        const val ACTION_DISMISSED = "com.jorge.locator.action.NOTIFICATION_DISMISSED"
        const val NOTIFICATION_ID = 1
        const val IDLE_TEXT = "Rastreo activo"
        const val BUSY_TEXT = "Obteniendo la ubicación"
        val CHANNEL = Channel("location", "Ubicación", Importance.LOW)

        /** Location (fine or coarse) and notifications granted. */
        fun canRunIdle(permissions: PermissionState): Boolean =
            hasLocation(permissions) && permissions.isGranted(POST_NOTIFICATIONS)

        private fun hasLocation(permissions: PermissionState): Boolean =
            permissions.isGranted(ACCESS_FINE_LOCATION) || permissions.isGranted(ACCESS_COARSE_LOCATION)
    }
}

package com.jorge.locator.foreground

import com.jorge.locator.location.Clock
import com.jorge.locator.location.DeviceState
import com.jorge.locator.location.LastFixCache
import com.jorge.locator.location.LocationSource
import com.jorge.locator.status.PermissionState
import kotlinx.coroutines.CoroutineScope

/** A start as Android delivers it; `null` in [LocationServiceCore.onStart] is the restart after a kill. */
data class StartIntent(val action: String? = null, val extraKeys: Set<String> = emptySet())

enum class AfterKill { RESTART, DO_NOT_RESTART }

/** The location service's behaviour: state, notification text, permission rules and restart policy. */
@Suppress("UnusedPrivateProperty", "unused")
class LocationServiceCore(
    private val source: LocationSource,
    private val device: DeviceState,
    private val cache: LastFixCache,
    private val clock: Clock,
    private val permissions: PermissionState,
    private val surface: NotificationSurface,
    private val scope: CoroutineScope,
) {
    // Stub for the tests stage: the behaviour is not implemented yet.
    fun onStart(intent: StartIntent?): AfterKill = AfterKill.DO_NOT_RESTART

    companion object {
        const val ACTION_BOOT = "com.jorge.locator.action.BOOT"
        const val ACTION_DISMISSED = "com.jorge.locator.action.NOTIFICATION_DISMISSED"
        const val NOTIFICATION_ID = 1
        const val IDLE_TEXT = "Atalaya activo"
        const val BUSY_TEXT = "Obteniendo la ubicación"
        val CHANNEL = Channel("location", "Ubicación", Importance.LOW)

        /** Location (fine or coarse) and notifications granted. */
        fun canRunIdle(permissions: PermissionState): Boolean = false
    }
}

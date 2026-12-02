package com.jorge.locator.tracking

import com.jorge.locator.location.Fix
import com.jorge.locator.status.PermissionState
import kotlinx.coroutines.CoroutineScope

/** Continuous tracking by movement. Not implemented yet (#83). */
@Suppress("UnusedPrivateProperty", "unused")
class Tracker(
    private val location: TrackingLocation,
    private val recognition: ActivityRecognition,
    private val permissions: PermissionState,
    private val playServices: Boolean,
    private val scope: CoroutineScope,
    private val onPoint: (Fix) -> Unit,
) {
    fun start() {
        // Not implemented yet.
    }

    fun stop() {
        // Not implemented yet.
    }

    companion object {
        const val MOVING_INTERVAL_MS = 120_000L
        const val STOP_INTERVAL_MS = 1_000L
        const val STOP_TIMEOUT_MS = 30_000L
        const val MIN_DISTANCE_M = 50.0
    }
}

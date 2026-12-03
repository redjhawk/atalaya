package com.jorge.locator.tracking

import android.Manifest.permission.ACTIVITY_RECOGNITION
import com.jorge.locator.location.Fix
import com.jorge.locator.location.Reading
import com.jorge.locator.location.toFix
import com.jorge.locator.status.PermissionState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Continuous tracking by movement. While moving, a balanced request stores a point every 50 m; on `STILL` one stop
 * point is taken and no active request stays open until movement resumes. Passive readings are stored at 50 m or more
 * from the last point; one in `STILL` also resumes moving. With recognition, 10 min in moving without a point at
 * 50 m or more from the previous one go still as on `STILL`. Points go only to [onPoint].
 */
class Tracker(
    private val location: TrackingLocation,
    private val recognition: ActivityRecognition,
    private val permissions: PermissionState,
    private val playServices: Boolean,
    private val scope: CoroutineScope,
    private val onPoint: (Fix) -> Unit,
) {
    private enum class State { OFF, MOVING, STOPPING, STILL }

    private val kind = if (playServices) RequestKind.BALANCED else RequestKind.NETWORK
    private var state = State.OFF
    private var active: Subscription? = null
    private var passive: Subscription? = null
    private var stopTimeout: Job? = null
    private var noMovement: Job? = null
    private var recognizing = false
    private var last: Fix? = null

    /** Starts tracking; does nothing when already started. */
    fun start() {
        if (state != State.OFF) return
        state = State.MOVING
        openMoving()
        passive = subscribe(location::listenPassive, { passive }, ::onFarReading)
        recognizing = playServices && permissions.isGranted(ACTIVITY_RECOGNITION) && recognition.start(::onActivity)
        armNoMovement()
    }

    fun stop() {
        recognition.stop()
        recognizing = false
        noMovement?.cancel()
        noMovement = null
        stopTimeout?.cancel()
        stopTimeout = null
        active?.close()
        active = null
        passive?.close()
        passive = null
        state = State.OFF
    }

    private fun onActivity(activity: Activity) {
        when {
            activity == Activity.STILL && state == State.MOVING -> startStopping()
            activity == Activity.STILL -> Unit
            state == State.STOPPING -> {
                stopTimeout?.cancel()
                active?.close()
                resume()
            }
            state == State.STILL -> resume()
        }
    }

    private fun startStopping() {
        noMovement?.cancel()
        noMovement = null
        active?.close()
        val request = ActiveRequest(kind, STOP_INTERVAL_MS, 0.0)
        active = subscribe({ location.request(request, it) }, { active }, ::onStopReading)
        stopTimeout = scope.launch {
            delay(STOP_TIMEOUT_MS)
            settle()
        }
        state = State.STOPPING
    }

    private fun resume() {
        openMoving()
        state = State.MOVING
        armNoMovement()
    }

    /** Restarts the no-movement count; only with recognition, which is what can report movement again. */
    private fun armNoMovement() {
        if (!recognizing) return
        noMovement?.cancel()
        noMovement = scope.launch {
            delay(NO_MOVEMENT_MS)
            if (state == State.MOVING) startStopping()
        }
    }

    private fun openMoving() {
        val request = ActiveRequest(kind, MOVING_INTERVAL_MS, MIN_DISTANCE_M)
        active = subscribe({ location.request(request, it) }, { active }, ::onFarReading)
    }

    /** Opens a subscription whose readings reach [handle] only while it is still [current]. */
    private fun subscribe(
        open: ((Reading) -> Unit) -> Subscription,
        current: () -> Subscription?,
        handle: (Reading) -> Unit,
    ): Subscription {
        lateinit var sub: Subscription
        sub = open { reading -> if (current() === sub) handle(reading) }
        return sub
    }

    private fun onFarReading(reading: Reading) {
        if (state == State.OFF || !reading.isValidPoint()) return
        val prev = last
        if (prev != null && distanceM(prev.lat, prev.lon, reading.lat, reading.lon) < MIN_DISTANCE_M) return
        store(reading)
        when (state) {
            State.MOVING -> if (prev != null) armNoMovement()
            State.STILL -> resume()
            else -> Unit
        }
    }

    private fun onStopReading(reading: Reading) {
        if (state != State.STOPPING || !reading.isValidPoint()) return
        store(reading)
        settle()
    }

    private fun settle() {
        stopTimeout?.cancel()
        stopTimeout = null
        active?.close()
        active = null
        state = State.STILL
    }

    private fun store(reading: Reading) {
        val fix = reading.toFix()
        last = fix
        onPoint(fix)
    }

    companion object {
        const val MOVING_INTERVAL_MS = 120_000L
        const val STOP_INTERVAL_MS = 1_000L
        const val STOP_TIMEOUT_MS = 30_000L
        const val MIN_DISTANCE_M = 50.0
        const val NO_MOVEMENT_MS = 600_000L
    }
}

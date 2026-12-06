package com.jorge.locator.tracking

import android.Manifest.permission.ACTIVITY_RECOGNITION
import com.jorge.locator.location.Clock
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
 * 50 m or more from the previous one go still as on `STILL`. Hybrid accuracy: a moving reading worse than 100 m
 * switches the moving request to high accuracy; 3 readings in a row of 50 m or better switch it back to balanced.
 * Reduced tracking (low battery): the moving request asks every 15 min, the accuracy rule is off and the no-movement
 * count is 30 min, re-armed by every stored point.
 * Points go only to [onPoint]. [stillSince] is the instant the current stop began, set when the stop-point request
 * opens and cleared on resume or stop; each change while running is told to [onStillChange].
 */
class Tracker(
    private val location: TrackingLocation,
    private val recognition: ActivityRecognition,
    private val permissions: PermissionState,
    private val playServices: Boolean,
    private val scope: CoroutineScope,
    private val clock: Clock,
    private val onPoint: (Fix) -> Unit,
    private val onStillChange: () -> Unit = {},
) {
    /** When the current stop began (the stop-point request opened); `null` while moving or off. */
    var stillSince: Long? = null
        private set

    private enum class State { OFF, MOVING, STOPPING, STILL }

    private val kind = if (playServices) RequestKind.BALANCED else RequestKind.NETWORK
    private val highKind = if (playServices) RequestKind.HIGH else RequestKind.GPS
    private var state = State.OFF
    private var high = false
    private var goodInRow = 0
    private var active: Subscription? = null
    private var passive: Subscription? = null
    private var stopTimeout: Job? = null
    private var noMovement: Job? = null
    private var recognizing = false
    private var recognitionCheck: Job? = null
    private var last: Fix? = null
    private var reduced = false

    /** Starts tracking; when already started, only tries recognition again (a late grant). */
    fun start() {
        if (state != State.OFF) {
            tryRecognition()
            return
        }
        state = State.MOVING
        openMoving()
        passive = subscribe(location::listenPassive, { passive }, ::onFarReading)
        tryRecognition()
        armNoMovement()
        if (!recognizing && playServices) launchRecognitionCheck()
    }

    /** Starts recognition when not running yet and granted now; only registers the activity listener. */
    private fun tryRecognition() {
        if (recognizing || !playServices || !permissions.isGranted(ACTIVITY_RECOGNITION)) return
        recognizing = recognition.start(::onActivity)
    }

    /** Tries recognition every [RECOGNITION_CHECK_MS] until it runs: Android announces no runtime grant. */
    private fun launchRecognitionCheck() {
        recognitionCheck = scope.launch {
            while (!recognizing) {
                delay(RECOGNITION_CHECK_MS)
                tryRecognition()
            }
        }
    }

    /** Switches between normal and reduced tracking; while moving, reopens the moving request in the new mode. */
    fun setReduced(on: Boolean) {
        if (on == reduced) return
        reduced = on
        if (state != State.MOVING) return
        active?.close()
        openMoving()
        armNoMovement()
    }

    fun stop() {
        recognitionCheck?.cancel()
        recognitionCheck = null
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
        high = false
        goodInRow = 0
        reduced = false
        stillSince = null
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
        high = false
        goodInRow = 0
        val request = ActiveRequest(kind, STOP_INTERVAL_MS, 0.0)
        active = subscribe({ location.request(request, it) }, { active }, ::onStopReading)
        stopTimeout = scope.launch {
            delay(STOP_TIMEOUT_MS)
            settle()
        }
        state = State.STOPPING
        if (stillSince == null) {
            stillSince = clock.nowMs()
            onStillChange()
        }
    }

    private fun resume() {
        openMoving()
        state = State.MOVING
        armNoMovement()
        if (stillSince != null) {
            stillSince = null
            onStillChange()
        }
    }

    /** Restarts the no-movement count; only with recognition, which is what can report movement again. */
    private fun armNoMovement() {
        if (!recognizing) return
        noMovement?.cancel()
        noMovement = scope.launch {
            delay(if (reduced) REDUCED_NO_MOVEMENT_MS else NO_MOVEMENT_MS)
            if (state == State.MOVING) startStopping()
        }
    }

    /** Opens the moving request of the current mode: reduced, or balanced (normal tracking always begins balanced). */
    private fun openMoving() {
        if (reduced) {
            val request = ActiveRequest(kind, REDUCED_INTERVAL_MS, MIN_DISTANCE_M, REDUCED_INTERVAL_MS)
            active = subscribe({ location.request(request, it) }, { active }, ::onMovingReading)
        } else {
            openMovingRequest(kind)
        }
        high = false
        goodInRow = 0
    }

    private fun openMovingRequest(k: RequestKind) {
        val request = ActiveRequest(k, MOVING_INTERVAL_MS, MIN_DISTANCE_M)
        active = subscribe({ location.request(request, it) }, { active }, ::onMovingReading)
    }

    /** Stores like any far reading, then applies the accuracy rule to the moving request. */
    private fun onMovingReading(reading: Reading) {
        onFarReading(reading)
        if (reduced || state != State.MOVING || !reading.isValidPoint()) return
        if (!high) {
            if (reading.acc > BAD_ACC_M) {
                active?.close()
                openMovingRequest(highKind)
                high = true
                goodInRow = 0
            }
        } else {
            goodInRow = if (reading.acc <= GOOD_ACC_M) goodInRow + 1 else 0
            if (goodInRow >= GOOD_IN_ROW) {
                active?.close()
                openMoving()
            }
        }
    }

    /** Opens a subscription whose readings reach [handle] only while it is still [current]. */
    private fun subscribe(
        open: ((Reading) -> Unit) -> Subscription,
        current: () -> Subscription?,
        handle: (Reading) -> Unit,
    ): Subscription {
        lateinit var sub: Subscription
        sub = open { reading ->
            if (current() === sub) {
                tryRecognition()
                handle(reading)
            }
        }
        return sub
    }

    private fun onFarReading(reading: Reading) {
        if (state == State.OFF || !reading.isValidPoint()) return
        val prev = last
        if (prev != null && distanceM(prev.lat, prev.lon, reading.lat, reading.lon) < MIN_DISTANCE_M) return
        store(reading)
        when (state) {
            State.MOVING -> if (prev != null || reduced) armNoMovement()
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
        const val BAD_ACC_M = 100.0
        const val GOOD_ACC_M = 50.0
        const val GOOD_IN_ROW = 3
        const val REDUCED_INTERVAL_MS = 900_000L
        const val REDUCED_NO_MOVEMENT_MS = 1_800_000L
        const val RECOGNITION_CHECK_MS = 300_000L
    }
}

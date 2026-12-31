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
 * Continuous tracking by movement. While moving, a high-accuracy request (network provider without Play services)
 * stores a point every 50 m whatever its accuracy; on `STILL` one stop point is taken with the same request kind and no
 * active request stays open until movement resumes. Passive readings are stored at 50 m or more from the last point;
 * one in `STILL` also resumes moving. With recognition, 10 min in moving without a point at 50 m or more from the
 * previous one go still as on `STILL`. Reduced tracking (low battery) is never high accuracy: the moving request is
 * balanced every 15 min, the stop point balanced, and the no-movement count is 30 min, re-armed by every stored point.
 * Points go only to [onPoint]. [stillSince] is the instant the current stop began, set when the stop-point request
 * opens and cleared on resume or stop; each change while running is told to [onStillChange].
 * In high-frequency tracking (anti-theft) one request of 30 s, 0 m, high accuracy (GPS provider without Play services)
 * stores every reading, quiet or moving, until [setHighFrequency] leaves it.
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

    private enum class State { OFF, MOVING, STOPPING, STILL, HIGH_FREQ }

    private val kind = if (playServices) RequestKind.BALANCED else RequestKind.NETWORK
    private val moveKind = if (playServices) RequestKind.HIGH else RequestKind.NETWORK
    private val highKind = if (playServices) RequestKind.HIGH else RequestKind.GPS
    private var state = State.OFF
    private var active: Subscription? = null
    private var passive: Subscription? = null
    private var stopTimeout: Job? = null
    private var noMovement: Job? = null
    private var recognizing = false
    private var recognitionCheck: Job? = null
    private var last: Fix? = null
    private var reduced = false
    private var highFrequency = false

    /** Starts tracking; when already started, only tries recognition again (a late grant). */
    fun start() {
        if (state != State.OFF) {
            tryRecognition()
            return
        }
        passive = subscribe(location::listenPassive, { passive }, ::onFarReading)
        if (highFrequency) {
            state = State.HIGH_FREQ
            openHighFrequency()
        } else {
            state = State.MOVING
            openMoving()
        }
        tryRecognition()
        if (!highFrequency) armNoMovement()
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

    /**
     * Switches between normal and reduced tracking. While moving, reopens the moving request in the new mode; entering
     * reduced tracking while taking the stop point drops the high-accuracy stop request and goes still.
     */
    fun setReduced(on: Boolean) {
        if (on == reduced) return
        reduced = on
        when (state) {
            State.MOVING -> {
                active?.close()
                openMoving()
                armNoMovement()
            }
            State.STOPPING -> if (on) settle()
            else -> Unit
        }
    }

    /**
     * Enters or leaves high-frequency tracking (anti-theft). Leaving opens the moving request and starts the
     * no-movement count at that instant; one request is open at every moment.
     */
    fun setHighFrequency(on: Boolean) {
        if (on == highFrequency) return
        highFrequency = on
        when {
            state == State.OFF -> Unit
            on -> enterHighFrequency()
            state == State.HIGH_FREQ -> {
                active?.close()
                state = State.MOVING
                openMoving()
                armNoMovement()
            }
        }
    }

    private fun enterHighFrequency() {
        noMovement?.cancel()
        noMovement = null
        stopTimeout?.cancel()
        stopTimeout = null
        active?.close()
        state = State.HIGH_FREQ
        openHighFrequency()
        if (stillSince != null) {
            stillSince = null
            onStillChange()
        }
    }

    private fun openHighFrequency() {
        val request = ActiveRequest(highKind, HIGH_FREQUENCY_INTERVAL_MS, 0.0)
        active = subscribe({ location.request(request, it) }, { active }, ::onHighFrequencyReading)
    }

    /** Every valid reading of the high-frequency request is a point, also within 50 m of the last one. */
    private fun onHighFrequencyReading(reading: Reading) {
        if (state != State.HIGH_FREQ || !reading.isValidPoint()) return
        store(reading)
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
        reduced = false
        highFrequency = false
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
        val request = ActiveRequest(if (reduced) kind else moveKind, STOP_INTERVAL_MS, 0.0)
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

    /** Opens the moving request of the current mode: reduced (balanced, 15 min), or high accuracy in normal tracking. */
    private fun openMoving() {
        val request = if (reduced) {
            ActiveRequest(kind, REDUCED_INTERVAL_MS, MIN_DISTANCE_M, REDUCED_INTERVAL_MS)
        } else {
            ActiveRequest(moveKind, MOVING_INTERVAL_MS, MIN_DISTANCE_M)
        }
        active = subscribe({ location.request(request, it) }, { active }, ::onFarReading)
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
        const val REDUCED_INTERVAL_MS = 900_000L
        const val REDUCED_NO_MOVEMENT_MS = 1_800_000L
        const val RECOGNITION_CHECK_MS = 300_000L
        const val HIGH_FREQUENCY_INTERVAL_MS = 30_000L
    }
}

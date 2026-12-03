package com.jorge.locator

import com.jorge.locator.foreground.ForegroundType
import com.jorge.locator.foreground.NotificationSurface
import com.jorge.locator.foreground.ServiceNotification
import com.jorge.locator.location.Battery
import com.jorge.locator.location.Clock
import com.jorge.locator.location.DeviceState
import com.jorge.locator.location.LocationSource
import com.jorge.locator.location.Network
import com.jorge.locator.location.Reading
import com.jorge.locator.queue.Connectivity
import com.jorge.locator.queue.DeviceApiAddress
import com.jorge.locator.queue.QueueStatus
import com.jorge.locator.status.PermissionState
import com.jorge.locator.tracking.ActiveRequest
import com.jorge.locator.tracking.Activity
import com.jorge.locator.tracking.ActivityRecognition
import com.jorge.locator.tracking.BatteryMonitor
import com.jorge.locator.tracking.Subscription
import com.jorge.locator.tracking.TrackingLocation
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.test.TestCoroutineScheduler
import okhttp3.HttpUrl
import java.util.concurrent.CopyOnWriteArrayList

// Not automated (see testcases.md): TC-017, TC-018, TC-019, TC-020 and TC-021 are the manual device checklist of
// apps/locator/README.md; TC-022 and TC-023 are a README check at review; TC-024 is the Gradle build command itself.
// Issue #26: TC-052, TC-053, TC-054, TC-055, TC-056 and TC-057 are the manual device checklist, TC-058 and TC-059 a
// README check at review, TC-060 the Gradle build command itself. TC-001 (app name and version) is unchanged by #26
// and stays automated in StatusPresenterTest.
// Issue #30: TC-052, TC-053, TC-054, TC-056 (redefined) and TC-095, TC-096, TC-097, TC-098, TC-099, TC-100, TC-101,
// TC-102, TC-103, TC-104 are the manual device checklist; TC-059, TC-105, TC-106 and TC-107 a README check at review;
// TC-108 the Gradle build command itself. TC-003, TC-005 and TC-010 stay automated in StatusPresenterTest and
// StatusScreenTest; TC-049 and TC-050 stay automated in LastFixCacheTest, all unchanged by #30.
// Issue #27: TC-102, TC-103, TC-104 and TC-105 are the manual device checklist, TC-106 and TC-107 a README check at
// review, TC-108 the Gradle build command itself.
// Issue #81: TC-106 and TC-126 are a README and docs/OPERATIONS.md check at review, TC-108 the Gradle build command
// itself.
// Issue #83: TC-052, TC-053, TC-054, TC-056, TC-096, TC-098, TC-100, TC-101, TC-104 (redefined) and TC-162, TC-163,
// TC-164, TC-165, TC-166, TC-167, TC-168, TC-169 are the manual device checklist; TC-105, TC-107, TC-170, TC-171 and
// TC-172 a README and test-source check at review; TC-173 the Gradle build command itself. The catalogue names TC-084
// and TC-110 only as the end of the earlier locator ranges (TC-084 keeps its #30 test), and TC-111 and TC-125 only as
// the bounds of the server and agent catalogues, which this locator change does not touch.
// Issue #100: TC-186 and TC-187 are the manual device checklist; TC-170 and TC-171 (changed) a README check at review;
// TC-173 (changed) the Gradle build command itself.
// Issue #84: TC-211 and TC-212 are the manual device checklist; TC-208, TC-209 and TC-210 a README and test-source
// check at review; TC-207 the Gradle build command itself.

// Issue #85: TC-247, TC-248, TC-249 and TC-250 are the manual device checklist; TC-240, TC-244, TC-245 and TC-246 a
// README, manifest, service and test-source check at review; TC-243 the Gradle build command itself.
// Issue #86: TC-280 is the manual device checklist and a README check at review; TC-277 and TC-278 a test-source and
// README check at review. TC-279 is automated in server/tests/tracking_status_readme.rs.

/**
 * The battery: [start] keeps the callback and returns [current] (or throws when [throws]); [report] sets [current]
 * and calls the callback while started; [stop] drops it. `null` is an unreadable battery.
 */
class FakeBatteryMonitor(var current: Battery? = Battery(80, false), var throws: Boolean = false) : BatteryMonitor {
    private var listener: ((Battery?) -> Unit)? = null

    override fun start(onChange: (Battery?) -> Unit): Battery? {
        if (throws) throw IllegalStateException("battery unreadable")
        listener = onChange
        return current
    }

    override fun stop() {
        listener = null
    }

    fun report(battery: Battery?) {
        current = battery
        listener?.invoke(battery)
    }
}
// Issue #98: TC-182 is the manual device checklist; TC-183 a README check at review; TC-173 (changed) the Gradle
// build command itself; TC-146 (unchanged) keeps its test in StillTest.

/**
 * The tracking location provider. Records every active request opened ([opened]) and every passive registration;
 * [deliver] hands a reading to the open active request, [deliverPassive] to the registered passive listener, and
 * [deliverLate] to the last active request opened even when it is already closed, as a slow provider can.
 */
class FakeTrackingLocation(private val clock: Clock? = null) : TrackingLocation {
    private inner class Sub(val request: ActiveRequest?, val onReading: (Reading) -> Unit) : Subscription {
        var open = true

        override fun close() {
            if (open && request != null) events += TrackingEvent.Closed(request)
            open = false
        }
    }

    private val subs = mutableListOf<Sub>()

    /** Every active request opened or closed and every reading delivered, in order. */
    val events = mutableListOf<TrackingEvent>()

    /** The most active requests open at the same moment during the run. */
    var maxActiveOpen = 0
        private set

    /** Every active request ever opened, in order. */
    val opened = mutableListOf<ActiveRequest>()

    /** The clock time at which each request of [opened] was opened, when the fake has a clock. */
    val openedAtMs = mutableListOf<Long>()

    var passiveRegistrations = 0
        private set

    /** The open requests that are not the passive listener. */
    val activeRequests: List<ActiveRequest>
        get() = subs.filter { it.open }.mapNotNull { it.request }

    val passiveRegistered: Boolean
        get() = subs.any { it.open && it.request == null }

    override fun request(request: ActiveRequest, onReading: (Reading) -> Unit): Subscription =
        Sub(request, onReading).also {
            subs += it
            opened += request
            clock?.let { c -> openedAtMs += c.nowMs() }
            events += TrackingEvent.Opened(request)
            maxActiveOpen = maxOf(maxActiveOpen, activeRequests.size)
        }

    override fun listenPassive(onReading: (Reading) -> Unit): Subscription = Sub(null, onReading).also {
        subs += it
        passiveRegistrations++
    }

    fun deliver(reading: Reading) {
        val sub = subs.lastOrNull { it.open && it.request != null } ?: return
        events += TrackingEvent.Delivered(sub.request, reading)
        sub.onReading(reading)
    }

    fun deliverLate(reading: Reading) {
        subs.lastOrNull { it.request != null }?.onReading?.invoke(reading)
    }

    fun deliverPassive(reading: Reading) {
        val sub = subs.lastOrNull { it.open && it.request == null } ?: return
        events += TrackingEvent.Delivered(null, reading)
        sub.onReading(reading)
    }
}

/** What [FakeTrackingLocation] records; a [Delivered] with a null request went to the passive listener. */
sealed interface TrackingEvent {
    data class Opened(val request: ActiveRequest) : TrackingEvent

    data class Closed(val request: ActiveRequest) : TrackingEvent

    data class Delivered(val request: ActiveRequest?, val reading: Reading) : TrackingEvent
}

/** Activity recognition: [start] returns [available] and keeps the callback; [report] calls it while started. */
class FakeActivityRecognition(private val available: Boolean) : ActivityRecognition {
    private var listener: ((Activity) -> Unit)? = null

    override fun start(onActivity: (Activity) -> Unit): Boolean {
        if (available) listener = onActivity
        return available
    }

    override fun stop() {
        listener = null
    }

    fun report(activity: Activity) {
        listener?.invoke(activity)
    }
}

/** Network state; [comeBack] sets it available and calls every registered listener, as Android does. */
class FakeConnectivity(var available: Boolean = true, val wifiName: String? = null) : Connectivity {
    private val listeners = CopyOnWriteArrayList<() -> Unit>()

    override fun isAvailable(): Boolean = available

    override fun onAvailable(listener: () -> Unit) {
        listeners += listener
    }

    fun lose() {
        available = false
    }

    fun comeBack() {
        available = true
        listeners.forEach { it() }
    }
}

class FakeDeviceApiAddress(var url: HttpUrl?) : DeviceApiAddress {
    override fun current(): HttpUrl? = url
}

class FakeQueueStatus(private val lastConfirmed: Long?, private val elements: Int) : QueueStatus {
    override fun lastConfirmedMs(): Long? = lastConfirmed

    override fun count(): Int = elements
}

class FakePermissionState(vararg granted: String) : PermissionState {
    val granted: MutableSet<String> = granted.toMutableSet()

    override fun isGranted(permission: String): Boolean = permission in granted
}

/**
 * Location source whose three operations are scripted per test. "Delivers at T0+X" is `{ delay(X); reading }`,
 * "never" is `awaitCancellation()`, "error" is `{ delay(X); throw IOException() }`.
 */
class FakeLocationSource(
    var highAccuracy: suspend () -> Reading?,
    var lastKnown: suspend () -> Reading? = { null },
    var network: suspend () -> Reading? = { awaitCancellation() },
) : LocationSource {
    var highAccuracyRequests = 0
        private set

    /** Requests of the three operations together. */
    var requests = 0
        private set

    override suspend fun highAccuracy(): Reading? {
        highAccuracyRequests++
        requests++
        return highAccuracy.invoke()
    }

    override suspend fun lastKnown(): Reading? {
        requests++
        return lastKnown.invoke()
    }

    override suspend fun network(): Reading? {
        requests++
        return network.invoke()
    }
}

sealed interface SurfaceEvent {
    data class Foreground(val notification: ServiceNotification, val type: ForegroundType) : SurfaceEvent

    data class Show(val notification: ServiceNotification) : SurfaceEvent

    data object Stop : SurfaceEvent
}

/**
 * The notification surface as Android shows it. Besides the calls of the service it models what the person and
 * Android do: [dismissedByPerson] removes the notification from the shade, [processDied] drops the process.
 */
class FakeNotificationSurface : NotificationSurface {
    val events = mutableListOf<SurfaceEvent>()
    val visible = mutableMapOf<Int, ServiceNotification>()
    var running = false
        private set
    val ids = mutableSetOf<Int>()

    /** Surface calls after which more than one notification was visible, or a running service showed none. */
    var inconsistentStates = 0
        private set

    override fun startForeground(notification: ServiceNotification, type: ForegroundType) {
        events += SurfaceEvent.Foreground(notification, type)
        visible[notification.id] = notification
        ids += notification.id
        running = true
        check()
    }

    override fun show(notification: ServiceNotification) {
        events += SurfaceEvent.Show(notification)
        visible[notification.id] = notification
        ids += notification.id
        check()
    }

    override fun stop() {
        events += SurfaceEvent.Stop
        visible.clear()
        running = false
        check()
    }

    fun dismissedByPerson() {
        visible.clear()
    }

    fun processDied() {
        visible.clear()
        running = false
    }

    /** Every notification shown or updated, in order. */
    val shown: List<ServiceNotification>
        get() = events.mapNotNull {
            when (it) {
                is SurfaceEvent.Foreground -> it.notification
                is SurfaceEvent.Show -> it.notification
                SurfaceEvent.Stop -> null
            }
        }

    val visibleTexts: List<String>
        get() = visible.values.map { it.text }

    val lastForegroundType: ForegroundType?
        get() = events.filterIsInstance<SurfaceEvent.Foreground>().lastOrNull()?.type

    private fun check() {
        if (visible.size > 1 || (running && visible.size != 1)) inconsistentStates++
    }
}

class FakeDeviceState(
    var batteryState: Battery = Battery(level = 72, charging = false),
    var networkState: Network = Network(type = "mobile", signal = -90),
) : DeviceState {
    override fun battery(): Battery = batteryState

    override fun network(): Network = networkState
}

class FakeClock(var nowMs: Long) : Clock {
    override fun nowMs(): Long = nowMs
}

/** Reads the test's virtual time, so the clock and coroutine delays agree. */
class VirtualClock(private val scheduler: TestCoroutineScheduler, private val startMs: Long) : Clock {
    override fun nowMs(): Long = startMs + scheduler.currentTime
}

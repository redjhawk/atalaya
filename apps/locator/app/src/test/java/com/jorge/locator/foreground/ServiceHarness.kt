@file:OptIn(ExperimentalCoroutinesApi::class)

package com.jorge.locator.foreground

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.FakeActivityRecognition
import com.jorge.locator.FakeBatteryMonitor
import com.jorge.locator.FakeDeviceState
import com.jorge.locator.FakeTrackingLocation
import com.jorge.locator.FakeLocationSource
import com.jorge.locator.FakeNotificationSurface
import com.jorge.locator.FakePermissionState
import com.jorge.locator.location.HI
import com.jorge.locator.location.LastFixCache
import com.jorge.locator.location.clockAtT0
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import java.io.File

// Example values of testcases.md (all fake).
const val IDLE = "Rastreo activo"
const val OLD = "Atalaya activo"
const val BUSY = "Obteniendo la ubicación"
const val PREV_JSON = """{"lat":-1.5,"lon":-2.5,"acc":20.0,"ts":999999910000,"prov":"fused"}"""

val LOCATION = arrayOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)
val WITH_PERMISSIONS = arrayOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION, POST_NOTIFICATIONS)

/** The shell command: explicit component, no action, no extras. */
val SHELL = StartIntent()
val BOOT = StartIntent(action = "com.jorge.locator.action.BOOT")
val DISMISSAL = StartIntent(action = "com.jorge.locator.action.NOTIFICATION_DISMISSED")

/** High-accuracy delivers HI five seconds after it is asked. */
fun hiAfter5s() = FakeLocationSource(highAccuracy = { delay(5_000); HI })

/** High-accuracy never answers, no last known position, network never. */
fun noPosition() = FakeLocationSource(
    highAccuracy = { awaitCancellation() },
    lastKnown = { null },
    network = { awaitCancellation() },
)

/**
 * One device running the location service. T0 is the virtual time at creation; [at] moves virtual time to T0+ms.
 * The core runs in a child scope of the test's background scope, so [restartInNewProcess] can drop it.
 */
class ServiceHarness(
    private val test: TestScope,
    val dir: File,
    val permissions: FakePermissionState,
    var source: FakeLocationSource,
    prev: String? = PREV_JSON,
) {
    val surface = FakeNotificationSurface()
    var tracking = FakeTrackingLocation()
        private set
    val results = mutableListOf<AfterKill>()
    private val baseMs = test.testScheduler.currentTime
    private val clock = test.clockAtT0()
    private var process = Job()
    private var core: LocationServiceCore

    init {
        dir.mkdirs()
        if (prev != null) File(dir, "last.json").writeText(prev)
        core = newCore()
    }

    private fun newCore(): LocationServiceCore {
        process = Job(test.backgroundScope.coroutineContext[Job])
        val scope = CoroutineScope(test.backgroundScope.coroutineContext + process)
        tracking = FakeTrackingLocation()
        return LocationServiceCore(
            source,
            FakeDeviceState(),
            LastFixCache(dir),
            clock,
            permissions,
            surface,
            scope,
            tracking,
            FakeActivityRecognition(available = false),
            playServices = true,
            battery = FakeBatteryMonitor(),
        )
    }

    fun start(intent: StartIntent?): AfterKill {
        val result = core.onStart(intent)
        results += result
        test.runCurrent()
        return result
    }

    /** A command asks for a fix (#31). */
    fun requestFix() = core.requestFix().also { test.runCurrent() }

    /** The person swipes the notification away; Android then delivers the dismissal start. */
    fun dismiss() {
        surface.dismissedByPerson()
        start(DISMISSAL)
    }

    /** Android kills the process and restarts the service in a new one, with a new location source. */
    fun restartInNewProcess(newSource: FakeLocationSource) {
        dropProcess()
        source = newSource
        core = newCore()
        start(null)
    }

    fun dropProcess() {
        process.cancel()
        surface.processDied()
        test.runCurrent()
    }

    fun at(ms: Long) {
        val delta = baseMs + ms - test.testScheduler.currentTime
        if (delta > 0) test.advanceTimeBy(delta)
        test.runCurrent()
    }

    /** `last.json` as text, or null when it does not exist. */
    fun cache(): String? = File(dir, "last.json").takeIf { it.exists() }?.readText()
}

/** Runs [block] with [dir] read-only, then makes it writable again so the temporary folder can be removed. */
fun <T> readOnly(dir: File, block: () -> T): T {
    dir.setWritable(false)
    try {
        return block()
    } finally {
        dir.setWritable(true)
    }
}

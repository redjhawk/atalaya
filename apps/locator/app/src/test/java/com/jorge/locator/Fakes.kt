package com.jorge.locator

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
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.test.TestCoroutineScheduler
import okhttp3.HttpUrl
import java.util.concurrent.CopyOnWriteArrayList

// Not automated (see testcases.md): TC-017, TC-018, TC-019, TC-020 and TC-021 are the manual device checklist of
// apps/locator/README.md; TC-022 and TC-023 are a README check at review; TC-024 is the Gradle build command itself.
// Issue #26: TC-052, TC-053, TC-054, TC-055, TC-056 and TC-057 are the manual device checklist, TC-058 and TC-059 a
// README check at review, TC-060 the Gradle build command itself. TC-001 (app name and version) is unchanged by #26
// and stays automated in StatusPresenterTest.
// Issue #27: TC-102, TC-103, TC-104 and TC-105 are the manual device checklist, TC-106 and TC-107 a README check at
// review, TC-108 the Gradle build command itself.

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

    override suspend fun highAccuracy(): Reading? {
        highAccuracyRequests++
        return highAccuracy.invoke()
    }

    override suspend fun lastKnown(): Reading? = lastKnown.invoke()

    override suspend fun network(): Reading? = network.invoke()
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

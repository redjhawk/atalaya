package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import org.junit.Assert.assertEquals
import org.junit.Test

/** Without Google Play services tracking keeps the platform network provider, never `gps` (#112). */
class HighNoPlayServicesTest : TrackingTestBase() {
    @Test
    fun `TC-016 without Play services moving asks the network provider every 5 min at most and 50 m`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS, playServices = false)
            d.start(BOOT)
            d.activeAt(60_000, P0, 150.0, prov = "network")
            d.activeAt(180_000, P1, 8.0, prov = "network")
            listOf(
                d.tracking.activeRequests.map { it.isMoving(RequestKind.NETWORK) },
                d.tracking.opened.map { it.kind }.distinct(),
                d.serverLats(),
            )
        }

        assertEquals(listOf(listOf(true), listOf(RequestKind.NETWORK), listOf(10.0, 10.0005)), outcome)
    }

    // Without Play services there is no activity recognition, so tracking never reaches a stop point (FR-TRACKING-010):
    // the only stop-related check left is that STILL reports and reduced tracking keep the network provider.
    @Test
    fun `TC-017 without Play services no request other than the network provider is ever asked, also reduced`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS, playServices = false)
            d.start(BOOT)
            d.activeAt(60_000, P0, 25.0, prov = "network")
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(700_000)
            d.battery(14, false)
            d.at(800_000)
            val reduced = d.tracking.activeRequests.map { it.isReduced(RequestKind.NETWORK) }
            d.at(900_000)
            d.battery(80, false)
            d.at(3_600_000)
            listOf(reduced, d.tracking.opened.map { it.kind }.distinct(), d.tracking.maxActiveOpen)
        }

        assertEquals(listOf(listOf(true), listOf(RequestKind.NETWORK), 1), outcome)
    }
}

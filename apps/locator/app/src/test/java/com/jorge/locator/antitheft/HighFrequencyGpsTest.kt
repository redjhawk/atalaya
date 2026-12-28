package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.queue.H
import com.jorge.locator.tracking.ActiveRequest
import com.jorge.locator.tracking.P0
import com.jorge.locator.tracking.RequestKind
import com.jorge.locator.tracking.TrackingHarness
import com.jorge.locator.tracking.TrackingTestBase
import org.junit.Assert.assertEquals
import org.junit.Test

/** High-frequency tracking without Google Play services: the platform `gps` provider (FR-ATTRACK-029). */
class HighFrequencyGpsTest : TrackingTestBase() {
    private fun TrackingHarness.gpsOpened(): Int = tracking.opened.count { it.kind == RequestKind.GPS }

    @Test
    fun `TC-057 without Play services the activation opens one gps request of 30 s and 0 m and stores every reading`() {
        val outcome = run {
            val d = device(playServices = false, antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val open = d.tracking.activeRequests
            (1..3).forEach { k ->
                d.at(60_000L + 30_000L * k)
                d.active(P0)
            }
            listOf(open, d.serverFixes().size, d.tracking.activeRequests)
        }

        val gps = listOf(ActiveRequest(RequestKind.GPS, 30_000L, 0.0))
        assertEquals(listOf(gps, 3, gps), outcome)
    }

    @Test
    fun `TC-058 leaving by deactivation, ends_at or battery closes the gps request and opens none after`() {
        val exits = listOf<TrackingHarness.() -> Unit>(
            { deactivate() },
            { at(H) },
            { battery(4, false) },
        )
        val outcome = exits.map { exit ->
            run {
                val d = device(playServices = false, antiTheft = true)
                d.start(BOOT)
                d.at(60_000)
                d.activate(H)
                val inside = d.inHighFrequency(RequestKind.GPS)
                d.at(120_000)
                d.exit()
                val opened = d.tracking.opened.size
                d.at(H + 600_000)
                listOf(
                    inside,
                    d.tracking.activeRequests.none { it.kind == RequestKind.GPS },
                    d.tracking.opened.drop(opened).none { it.kind == RequestKind.GPS },
                    d.tracking.activeRequests.size,
                )
            }
        }

        assertEquals(List(3) { listOf(true, true, true, 1) }, outcome)
    }

    @Test
    fun `TC-059 without Play services normal and reduced tracking never ask the gps provider, nor under 5 %`() {
        val outcome = listOf(
            run {
                val d = device(playServices = false, antiTheft = true)
                d.start(BOOT)
                d.at(60_000)
                d.active(P0)
                d.at(H)
                d.gpsOpened()
            },
            run {
                val d = device(playServices = false, antiTheft = true)
                d.batteryAtStart(10)
                d.start(BOOT)
                d.at(H)
                d.gpsOpened()
            },
            run {
                val d = device(playServices = false, antiTheft = true)
                d.batteryAtStart(4)
                d.start(BOOT)
                d.at(60_000)
                d.activate(H)
                d.at(120_000)
                listOf(d.gpsOpened(), d.tracking.activeRequests.size)
            },
        )

        assertEquals(listOf(0, 0, listOf(0, 1)), outcome)
    }
}

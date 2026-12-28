package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.queue.H
import com.jorge.locator.foreground.IDLE
import com.jorge.locator.tracking.ActiveRequest
import com.jorge.locator.tracking.LOW
import com.jorge.locator.tracking.TrackingHarness
import com.jorge.locator.tracking.RequestKind
import com.jorge.locator.tracking.TrackingTestBase
import com.jorge.locator.tracking.isHigh
import com.jorge.locator.tracking.isReduced
import org.junit.Assert.assertEquals
import org.junit.Test

/** The battery during an activation (FR-ATTRACK-022 to -024). Times are ms after T0. */
class HighFrequencyBatteryTest : TrackingTestBase() {
    /** "high" in high frequency, "reduced" with the one reduced request open. */
    private fun TrackingHarness.mode(): String = when {
        inHighFrequency() -> "high"
        tracking.activeRequests.map { it.isReduced() } == listOf(true) -> "reduced"
        else -> tracking.activeRequests.toString()
    }

    @Test
    fun `TC-051 under 5 % unplugged is reduced, plugged or 5 % and more is high frequency, at once`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val readings = listOf(4 to false, 4 to true, 4 to false, 5 to false, 10 to false, 1 to true)
            val modes = readings.map { (level, plug) ->
                d.battery(level, plug)
                d.mode()
            }
            listOf(modes, d.nowMs, d.tracking.maxActiveOpen)
        }

        assertEquals(
            listOf(listOf("reduced", "high", "reduced", "high", "high", "high"), 60_000L, 1),
            outcome,
        )
    }

    @Test
    fun `TC-052 an unreadable battery does not prevent high frequency`() {
        val inside = run {
            val d = device(antiTheft = true)
            d.battery.current = null
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            d.inHighFrequency()
        }

        assertEquals(true, inside)
    }

    @Test
    fun `TC-053 plugging in under 5 % replaces the reduced request by the high-frequency one`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            d.battery(4, false)
            val reduced = d.tracking.activeRequests.map { it.isReduced() }
            d.battery(4, true)
            listOf(reduced, d.tracking.activeRequests, d.tracking.maxActiveOpen)
        }

        assertEquals(
            listOf(listOf(true), listOf(ActiveRequest(RequestKind.HIGH, 30_000L, 0.0)), 1),
            outcome,
        )
    }

    @Test
    fun `TC-054 at 12 % unplugged the activation is high frequency and its end goes to reduced tracking`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.batteryAtStart(12)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val inside = d.inHighFrequency()
            d.at(H)
            listOf(inside, d.tracking.activeRequests.map { it.isReduced() })
        }

        assertEquals(listOf(true, listOf(true)), outcome)
    }

    @Test
    fun `TC-054 a battery back at 20 % during the activation ends in normal tracking`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.batteryAtStart(12)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            d.at(120_000)
            d.battery(20, false)
            d.at(H)
            d.tracking.activeRequests.map { it.isHigh() }
        }

        assertEquals(listOf(true), outcome)
    }

    @Test
    fun `TC-055 the 15 % and 20 % limits keep deciding the reduced text during the activation`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            listOf(14, 19, 20).map { level ->
                d.battery(level, false)
                d.inHighFrequency() to d.surface.visibleTexts
            }
        }

        assertEquals(
            listOf(true to listOf(LOW), true to listOf(LOW), true to listOf(IDLE)),
            outcome,
        )
    }

    @Test
    fun `TC-056 an activation that arrives under 5 % unplugged is reduced tracking`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.batteryAtStart(4)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            listOf(d.tracking.activeRequests.map { it.isReduced() }, d.everHighFrequency())
        }

        assertEquals(listOf(listOf(true), false), outcome)
    }
}

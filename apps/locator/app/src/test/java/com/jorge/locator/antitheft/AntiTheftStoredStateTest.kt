package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.queue.H
import com.jorge.locator.queue.json
import com.jorge.locator.tracking.P0
import com.jorge.locator.tracking.TrackingHarness
import com.jorge.locator.tracking.TrackingTestBase
import com.jorge.locator.tracking.isHigh
import com.jorge.locator.tracking.isReduced
import org.junit.Assert.assertEquals
import org.junit.Test

/** The saved known state across the death of the process (FR-ATTRACK-028). Times are ms after T0. */
class AntiTheftStoredStateTest : TrackingTestBase() {
    /** Boot at T0; at T0+60000 a valid answer activates until T0+60000+30 min; the process dies offline. */
    private fun TrackingHarness.diesInsideOffline() {
        start(BOOT)
        at(60_000)
        activate(1_860_000)
        loseNetwork()
        restartInNewProcess()
    }

    @Test
    fun `TC-047 a new process without network starts in high frequency from the saved state and leaves at ends_at`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.diesInsideOffline()
            val atStart = d.inHighFrequency()
            val queued = d.count()
            d.at(90_000)
            d.active(P0)
            d.at(120_000)
            d.active(P0)
            val points = d.count() - queued
            d.at(1_860_000)
            listOf(atStart, points, d.tracking.activeRequests.map { it.isHigh() })
        }

        assertEquals(listOf(true, 2, listOf(true)), outcome)
    }

    @Test
    fun `TC-048 when the network returns the offline points are sent and an inactive answer leaves`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.diesInsideOffline()
            (1..3).forEach { k ->
                d.at(60_000L + 30_000L * k)
                d.active(P0)
            }
            d.networkComesBack()
            val queries = d.statusQueries
            d.answerInactive()
            d.connectionOpens()
            listOf(d.serverFixes().size, d.statusQueries - queries, d.tracking.activeRequests.map { it.isHigh() })
        }

        assertEquals(listOf(3, 1, listOf(true)), outcome)
    }

    @Test
    fun `TC-048 when the network returns a later ends_at keeps the mode without cutting the request`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.diesInsideOffline()
            d.at(90_000)
            d.active(P0)
            d.networkComesBack()
            val closed = d.closedCount()
            d.answerActive(H)
            d.connectionOpens()
            d.at(1_860_000)
            listOf(d.closedCount() - closed, d.inHighFrequency())
        }

        assertEquals(listOf(0, true), outcome)
    }

    @Test
    fun `TC-049 an expired, inactive or missing saved state starts normal tracking offline`() {
        val scenarios = listOf<TrackingHarness.() -> Unit>(
            {
                start(BOOT)
                at(60_000)
                activate(120_000)
                loseNetwork()
                at(120_001)
                restartInNewProcess()
            },
            {
                start(BOOT)
                at(60_000)
                deactivate()
                loseNetwork()
                restartInNewProcess()
            },
            {
                loseNetwork()
                start(BOOT)
            },
        )
        val outcome = scenarios.map { scenario ->
            run {
                val d = device(antiTheft = true)
                d.scenario()
                d.tracking.activeRequests.map { it.isHigh() }
            }
        }

        assertEquals(List(3) { listOf(true) }, outcome)
    }

    @Test
    fun `TC-049 an expired saved state with a low battery starts reduced tracking`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(120_000)
            d.loseNetwork()
            d.at(120_001)
            d.batteryAtStart(10)
            d.restartInNewProcess()
            listOf(d.tracking.activeRequests.map { it.isReduced() }, d.everHighFrequency())
        }

        assertEquals(listOf(listOf(true), false), outcome)
    }

    @Test
    fun `TC-050 a failed query after the restart keeps the saved state and its ends_at`() {
        val outcome = listOf(500 to "", 200 to """{"active": true}""").map { (code, body) ->
            run {
                val d = device(antiTheft = true)
                d.start(BOOT)
                d.at(60_000)
                d.activate(1_860_000)
                val saved = d.savedState()
                d.answerStatus(code, body)
                d.restartInNewProcess()
                val inside = d.inHighFrequency()
                val unchanged = d.savedState() == saved && saved != null
                d.at(1_859_999)
                val beforeEnd = d.inHighFrequency()
                d.at(1_860_000)
                listOf(inside, unchanged, beforeEnd, d.tracking.activeRequests.map { it.isHigh() })
            }
        }

        assertEquals(List(2) { listOf(true, true, true, listOf(true)) }, outcome)
    }

    @Test
    fun `TC-063 the start sample of a process inside the mode carries anti_theft, or reduced under 5 %`() {
        val outcome = listOf(80, 4).map { level ->
            run {
                val d = device(antiTheft = true)
                d.alwaysActive(1_860_000)
                d.start(BOOT)
                d.at(60_000)
                d.activate(1_860_000)
                d.batteryAtStart(level)
                d.at(70_000)
                val before = d.serverSamples().size
                d.restartInNewProcess()
                d.trackingOf(d.serverSamples()[before])
            }
        }

        assertEquals(listOf(json("""{"state":"anti_theft"}"""), json("""{"state":"reduced"}""")), outcome)
    }
}

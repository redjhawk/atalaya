package com.jorge.locator.antitheft

import com.google.android.gms.location.Priority
import com.jorge.locator.TrackingEvent
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.queue.H
import com.jorge.locator.service.toFusedRequest
import com.jorge.locator.tracking.ActiveRequest
import com.jorge.locator.tracking.Activity
import com.jorge.locator.tracking.P0
import com.jorge.locator.tracking.P1
import com.jorge.locator.tracking.RequestKind
import com.jorge.locator.tracking.TrackingTestBase
import com.jorge.locator.tracking.isHigh
import org.junit.Assert.assertEquals
import org.junit.Test

/** Entering, leaving and renewing high-frequency tracking (FR-ATTRACK-001 to -008). Times are ms after T0. */
class HighFrequencyEntryExitTest : TrackingTestBase() {
    @Test
    fun `TC-027 an active answer opens one high-accuracy request of 30 s and 0 m and closes the previous one`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            val before = d.tracking.activeRequests.single()
            d.activate(H)
            val open = d.tracking.activeRequests
            val fused = open.map { it.toFusedRequest() }
            listOf(
                open,
                fused.map { it.priority },
                fused.map { it.isWaitForAccurateLocation },
                TrackingEvent.Closed(before) in d.tracking.events,
            )
        }

        assertEquals(
            listOf(
                listOf(ActiveRequest(RequestKind.HIGH, 30_000L, 0.0)),
                listOf(Priority.PRIORITY_HIGH_ACCURACY),
                listOf(false),
                true,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-041 the mode ends exactly at ends_at by the device clock, offline and without asking the server`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            d.loseNetwork()
            val queries = d.statusQueries
            d.at(H - 1)
            val justBefore = d.inHighFrequency()
            d.at(H)
            listOf(justBefore, d.tracking.activeRequests.map { it.isHigh() }, d.statusQueries - queries)
        }

        assertEquals(listOf(true, listOf(true), 0), outcome)
    }

    @Test
    fun `TC-042 after leaving at ends_at the no-movement count starts from the exit`() {
        val stops = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            d.at(H)
            d.at(H + 599_999)
            val early = d.stopOpenedAt()
            d.at(H + 600_000)
            listOf(early, d.stopOpenedAt())
        }

        assertEquals(listOf(emptyList(), listOf(H + 600_000)), stops)
    }

    @Test
    fun `TC-043 an inactive answer leaves at once for the normal moving request`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val inside = d.inHighFrequency()
            d.at(120_000)
            d.deactivate()
            listOf(inside, d.tracking.activeRequests.map { it.isHigh() })
        }

        assertEquals(listOf(true, listOf(true)), outcome)
    }

    @Test
    fun `TC-044 a renewal keeps the same request, loses no reading and moves the end`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val opened = d.tracking.opened.size
            val closed = d.closedCount()
            d.at(90_000)
            d.active(P0)
            d.activate(2 * H)
            d.at(120_000)
            d.active(P0)
            d.activate(2 * H)
            val touched = listOf(d.tracking.opened.size - opened, d.closedCount() - closed)
            d.at(H)
            val atFirstEnd = d.inHighFrequency()
            d.at(2 * H)
            listOf(touched, d.serverFixes().size, atFirstEnd, d.tracking.activeRequests.map { it.isHigh() })
        }

        assertEquals(listOf(listOf(0, 0), 2, true, listOf(true)), outcome)
    }

    @Test
    fun `TC-045 an active answer whose ends_at is now or past does not enter`() {
        val entered = listOf(0L, -1L).map { offset ->
            run {
                val d = device(antiTheft = true)
                d.start(BOOT)
                d.at(60_000)
                d.activate(60_000 + offset)
                d.everHighFrequency()
            }
        }

        assertEquals(listOf(false, false), entered)
    }

    @Test
    fun `TC-045 an active answer with ends_at past while inside leaves`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val inside = d.inHighFrequency()
            d.at(120_000)
            d.activate(100_000)
            listOf(inside, d.tracking.activeRequests.map { it.isHigh() })
        }

        assertEquals(listOf(true, listOf(true)), outcome)
    }

    @Test
    fun `TC-046 enter, renew, leave, enter, leave by battery and enter keep at most one request open`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            val modes = mutableListOf<Boolean>()
            d.activate(H)
            modes += d.inHighFrequency()
            d.activate(2 * H)
            modes += d.inHighFrequency()
            d.deactivate()
            modes += d.inHighFrequency()
            d.at(120_000)
            d.report(Activity.WALKING)
            d.activate(2 * H)
            modes += d.inHighFrequency()
            d.battery(4, false)
            modes += d.inHighFrequency()
            d.battery(4, true)
            modes += d.inHighFrequency()
            d.active(P1)
            listOf(modes, d.tracking.maxActiveOpen)
        }

        assertEquals(listOf(listOf(true, true, false, true, false, true), 1), outcome)
    }
}

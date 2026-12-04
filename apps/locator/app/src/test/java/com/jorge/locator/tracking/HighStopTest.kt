package com.jorge.locator.tracking

import com.jorge.locator.TrackingEvent
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.service.toFusedRequest
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.assertEquals
import org.junit.Test

/** The stop point in normal tracking with Google Play services is asked with high accuracy (#112). */
class HighStopTest : TrackingTestBase() {
    /** Boot start and moving point P0 at T0+60000 with the high accuracy moving request. */
    private fun TestScope.moving(): TrackingHarness {
        val d = device()
        d.start(BOOT)
        d.activeAt(60_000, P0, 25.0)
        return d
    }

    @Test
    fun `TC-008 STILL closes the moving request, asks the stop point with high accuracy and leaves none after it`() {
        val outcome = run {
            val d = moving()
            val movingRequest = d.tracking.activeRequests.single()
            d.at(100_000)
            d.report(Activity.STILL)
            val stop = d.tracking.activeRequests.toList()
            val movingClosed = d.tracking.events.contains(TrackingEvent.Closed(movingRequest))
            d.at(103_000)
            d.active(NEAR0, acc = 150.0)
            listOf(
                movingClosed,
                stop.map { it.isStop(RequestKind.HIGH) },
                stop.map { it.toFusedRequest().isWaitForAccurateLocation },
                d.serverLats(),
                d.serverAccs(),
                d.tracking.activeRequests.size,
            )
        }

        assertEquals(
            listOf(true, listOf(true), listOf(false), listOf(10.0, 10.0004), listOf(25.0, 150.0), 0),
            outcome,
        )
    }

    @Test
    fun `TC-009 going still by no movement asks the stop point with high accuracy and leaves none after it`() {
        val outcome = run {
            val d = moving()
            d.at(600_000)
            val stop = d.tracking.activeRequests.map { it.isStop(RequestKind.HIGH) }
            d.at(601_000)
            d.active(NEAR0, acc = 150.0)
            listOf(stop, d.serverLats(), d.tracking.activeRequests.size)
        }

        assertEquals(listOf(listOf(true), listOf(10.0, 10.0004), 0), outcome)
    }

    @Test
    fun `TC-010 a high accuracy stop request without a reading closes at 30 s and stores no point`() {
        val outcome = run {
            val d = moving()
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(129_000)
            val at29 = d.tracking.activeRequests.map { it.isStop(RequestKind.HIGH) }
            d.at(130_000)
            val at30 = d.tracking.activeRequests.size
            d.at(131_000)
            d.late(P1)
            listOf(at29, at30, d.serverLats(), d.tracking.activeRequests.size)
        }

        assertEquals(listOf(listOf(true), 0, listOf(10.0), 0), outcome)
    }

    @Test
    fun `TC-011 still after the stop point keeps no active request and a repeated STILL opens none`() {
        val outcomes = listOf("reading", "timeout").map { how ->
            run {
                val d = moving()
                d.at(100_000)
                d.report(Activity.STILL)
                d.at(103_000)
                if (how == "reading") d.active(NEAR0)
                d.at(130_000)
                val opened = d.tracking.opened.size
                val counts = (200_000L..3_800_000L step 600_000L).map {
                    d.at(it)
                    d.report(Activity.STILL)
                    d.tracking.activeRequests.size
                }
                how to (counts.distinct() to d.tracking.opened.size - opened)
            }
        }

        assertEquals(listOf("reading" to (listOf(0) to 0), "timeout" to (listOf(0) to 0)), outcomes)
    }
}

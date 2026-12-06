package com.jorge.locator.tracking

import com.jorge.locator.TrackingEvent
import com.jorge.locator.foreground.BOOT
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.assertEquals
import org.junit.Test

/** Reduced tracking never uses high accuracy; normal tracking does again when the battery recovers (#112). */
class HighReducedTest : TrackingTestBase() {
    /** Boot start at B(10, unplugged): reduced tracking from the start, moving point P0 at T0+60000. */
    private fun TestScope.reducedFromStart(): TrackingHarness {
        val d = device()
        d.batteryAtStart(10)
        d.start(BOOT)
        d.activeAt(60_000, P0, 25.0)
        return d
    }

    private fun TrackingHarness.anyHigh() = tracking.opened.any { it.kind == RequestKind.HIGH }

    @Test
    fun `TC-005 the battery recovering to the threshold replaces the reduced request by one high accuracy request`() {
        val outcome = run {
            val d = reducedFromStart()
            val reduced = d.tracking.activeRequests.single()
            d.at(120_000)
            d.battery(20, false)
            listOf(
                d.tracking.events.contains(TrackingEvent.Closed(reduced)),
                d.tracking.activeRequests.map { it.isHigh() },
                d.tracking.maxActiveOpen,
            )
        }

        assertEquals(listOf(true, listOf(true), 1), outcome)
    }

    @Test
    fun `TC-005 the battery recovering while still opens no request`() {
        val outcome = run {
            val d = reducedFromStart()
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(101_000)
            d.active(NEAR0)
            d.at(120_000)
            d.battery(80, false)
            d.at(180_000)
            d.tracking.activeRequests.size to d.anyHigh()
        }

        assertEquals(0 to false, outcome)
    }

    @Test
    fun `TC-013 reduced tracking moves with the balanced 15 min request whatever the accuracy`() {
        val outcome = run {
            val d = reducedFromStart()
            val first = d.tracking.activeRequests.single()
            d.activeAt(960_000, P1, 150.0)
            d.activeAt(1_860_000, P2, 8.0)
            listOf(
                d.openShapes(),
                d.tracking.activeRequests.map { it === first },
                d.anyHigh(),
                d.serverLats(),
                d.serverAccs(),
            )
        }

        assertEquals(
            listOf(listOf("reduced"), listOf(true), false, listOf(10.0, 10.0005, 10.001), listOf(25.0, 150.0, 8.0)),
            outcome,
        )
    }

    @Test
    fun `TC-014 the reduced stop point is balanced and leaves no request, after a reading or at 30 s`() {
        val outcomes = listOf("reading", "timeout").map { how ->
            run {
                val d = reducedFromStart()
                d.at(100_000)
                d.report(Activity.STILL)
                val stop = d.tracking.activeRequests.map { it.isStop(RequestKind.BALANCED) }
                d.at(101_000)
                if (how == "reading") d.active(NEAR0)
                d.at(130_000)
                how to listOf(stop, d.tracking.activeRequests.size, d.anyHigh())
            }
        }

        assertEquals(
            listOf("reading" to listOf(listOf(true), 0, false), "timeout" to listOf(listOf(true), 0, false)),
            outcomes,
        )
    }

    @Test
    fun `TC-015 the battery dropping while moving replaces the high accuracy request by the reduced one`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 25.0)
            val high = d.tracking.activeRequests.single()
            d.at(120_000)
            d.battery(14, false)
            listOf(
                high.isHigh(),
                d.tracking.events.contains(TrackingEvent.Closed(high)),
                d.openShapes(),
                d.tracking.maxActiveOpen,
            )
        }

        assertEquals(listOf(true, true, listOf("reduced"), 1), outcome)
    }

    @Test
    fun `TC-015 the battery dropping while the high accuracy stop request is open ends it with no request left`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 25.0)
            d.at(100_000)
            d.report(Activity.STILL)
            val stop = d.tracking.activeRequests.map { it.isStop(RequestKind.HIGH) }
            d.at(110_000)
            d.battery(14, false)
            val afterDrop = d.tracking.activeRequests.size
            d.at(200_000)
            listOf(stop, afterDrop, d.tracking.activeRequests.size, d.serverLats(), d.tracking.maxActiveOpen)
        }

        assertEquals(listOf(listOf(true), 0, 0, listOf(10.0), 1), outcome)
    }
}

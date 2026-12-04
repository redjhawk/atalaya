package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import org.junit.Assert.assertEquals
import org.junit.Test

/** Whole runs through every transition: one tracking request at most, high only while moving or stopping (#112). */
class HighDayTest : TrackingTestBase() {
    @Test
    fun `TC-012 every transition keeps at most one active tracking request`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 25.0)
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(101_000)
            d.active(NEAR0)
            d.at(200_000)
            d.report(Activity.WALKING)
            d.activeAt(260_000, P2, 25.0)
            d.at(300_000)
            d.battery(14, false)
            d.at(400_000)
            d.battery(80, false)
            d.activeAt(460_000, P3, 25.0)
            d.at(500_000)
            d.report(Activity.STILL)
            val stopping = d.openShapes()
            d.at(502_000)
            d.report(Activity.WALKING)
            val resumed = d.openShapes()
            d.at(560_000)
            listOf(stopping, resumed, d.openShapes(), d.tracking.maxActiveOpen, d.serverLats())
        }

        assertEquals(
            listOf(
                listOf("stop"),
                listOf("moving"),
                listOf("moving"),
                1,
                listOf(10.0, 10.0004, 10.001, 10.0015),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-019 a day asks high accuracy only while moving or for the stop point and none while still`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 25.0)
            d.activeAt(180_000, P1, 25.0)
            d.at(240_000)
            d.report(Activity.STILL)
            d.at(241_000)
            d.active(P2)
            val still = (300_000L..3_900_000L step 600_000L).map {
                d.at(it)
                d.tracking.activeRequests.size
            }
            d.at(4_000_000)
            d.report(Activity.IN_VEHICLE)
            d.activeAt(4_060_000, P3, 25.0)
            d.requestFix()
            d.at(4_100_000)
            listOf(
                d.tracking.opened.map { it.kind to it.shape() },
                still.distinct(),
                d.source.highAccuracyRequests,
            )
        }

        assertEquals(
            listOf(
                listOf(RequestKind.HIGH to "moving", RequestKind.HIGH to "stop", RequestKind.HIGH to "moving"),
                listOf(0),
                1,
            ),
            outcome,
        )
    }
}

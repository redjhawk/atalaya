package com.jorge.locator.tracking

import android.Manifest.permission.ACTIVITY_RECOGNITION
import com.jorge.locator.TrackingEvent
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.service.toFusedRequest
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.assertEquals
import org.junit.Test

/** High accuracy in motion (#112): normal tracking with Google Play services always moves with high accuracy. */
class HighMovingTest : TrackingTestBase() {
    /** Boot start, moving point P0 at T0+60000, STILL at T0+100000 and the stop reading NEAR0 at T0+103000. */
    private fun TestScope.stillAfterStopPoint(): TrackingHarness {
        val d = device()
        d.start(BOOT)
        d.activeAt(60_000, P0, 25.0)
        d.at(100_000)
        d.report(Activity.STILL)
        d.at(103_000)
        d.active(NEAR0)
        return d
    }

    @Test
    fun `TC-001 the start opens one high accuracy request every 5 min at most, 50 m, without waiting`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            val r = d.tracking.activeRequests
            listOf(
                r.size,
                r.map { it.kind },
                r.map { it.intervalMs <= 300_000L },
                r.map { it.minDistanceM },
                r.map { it.toFusedRequest().isWaitForAccurateLocation },
            )
        }

        assertEquals(
            listOf(1, listOf(RequestKind.HIGH), listOf(true), listOf(50.0), listOf(false)),
            outcome,
        )
    }

    @Test
    fun `TC-002 an activity other than STILL while still opens one high accuracy request, once`() {
        val outcome = run {
            val d = stillAfterStopPoint()
            val still = d.tracking.activeRequests.size
            d.at(200_000)
            d.report(Activity.WALKING)
            val moving = d.tracking.activeRequests.map { it.isHigh() }
            val opened = d.tracking.opened.size
            d.at(210_000)
            d.report(Activity.WALKING)
            listOf(still, moving, d.tracking.activeRequests.map { it.isHigh() }, d.tracking.opened.size - opened)
        }

        assertEquals(listOf(0, listOf(true), listOf(true), 0), outcome)
    }

    @Test
    fun `TC-003 a passive reading 50 m or more away while still resumes with high accuracy, 49 m does not`() {
        val outcome = run {
            val d = stillAfterStopPoint()
            d.at(200_000)
            d.passive(Pos(10.00084, 20.0))
            val at49 = d.tracking.activeRequests.size
            d.at(300_000)
            d.passive(P2)
            listOf(at49, d.tracking.activeRequests.map { it.isHigh() }, d.serverLats())
        }

        assertEquals(listOf(0, listOf(true), listOf(10.0, 10.0004, 10.001)), outcome)
    }

    @Test
    fun `TC-004 a late recognition grant while moving keeps one high accuracy request, even granted twice`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.activeAt(30_000, P0, 25.0)
            d.at(60_000)
            d.permissions.granted += ACTIVITY_RECOGNITION
            d.at(70_000)
            d.start(SHELL)
            d.at(360_000)
            d.start(SHELL)
            listOf(d.tracking.activeRequests.map { it.isHigh() }, d.tracking.opened.size, d.tracking.maxActiveOpen)
        }

        assertEquals(listOf(listOf(true), 1, 1), outcome)
    }

    @Test
    fun `TC-006 readings with any accuracy are stored and never touch the high accuracy request`() {
        val accs = listOf(8.0, 150.0, 12.0, 100.0, 101.0, 0.0, 10.0, 20.0, 30.0)
        val outcome = run {
            val d = device()
            d.start(BOOT)
            val first = d.tracking.activeRequests.single()
            val points = listOf(P0, P1, P2, P3, P4, P5, P6, Pos(10.0035, 20.0), Pos(10.004, 20.0))
            accs.zip(points).forEachIndexed { k, (acc, p) -> d.activeAt(60_000L + k * 60_000L, p, acc) }
            listOf(
                d.serverAccs(),
                d.serverLats(),
                d.tracking.activeRequests.map { it === first },
                d.tracking.opened.size,
                d.tracking.events.count { it is TrackingEvent.Closed },
            )
        }

        assertEquals(
            listOf(
                listOf(8.0, 150.0, 12.0, 100.0, 101.0, 0.0, 10.0, 20.0, 30.0),
                listOf(10.0, 10.0005, 10.001, 10.0015, 10.002, 10.0025, 10.003, 10.0035, 10.004),
                listOf(true),
                1,
                0,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-007 a moving reading follows the existing store rule whatever its accuracy and keeps the request`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 8.0)
            d.activeAt(120_000, NEAR0, 150.0)
            d.activeAt(180_000, P1, Double.NaN)
            d.activeAt(240_000, P2, 150.0)
            listOf(
                d.serverLats(),
                d.serverAccs(),
                d.tracking.activeRequests.map { it.isHigh() },
                d.tracking.opened.size,
            )
        }

        assertEquals(listOf(listOf(10.0, 10.001), listOf(8.0, 150.0), listOf(true), 1), outcome)
    }
}

package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.IDLE
import org.junit.Assert.assertEquals
import org.junit.Test

class LowBatteryStillTest : TrackingTestBase() {
    /** Still at P0 (STILL at T0+60000, stop reading P0 at T0+61000), then the battery reports B(14, unplugged). */
    private fun TrackingHarness.stillThenLow() {
        start(BOOT)
        at(60_000)
        report(Activity.STILL)
        at(61_000)
        active(P0)
        at(120_000)
        battery(14, false)
        at(180_000)
    }

    @Test
    fun `TC-228 low battery while still opens nothing and walking opens the reduced request`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.report(Activity.STILL)
            d.at(61_000)
            d.active(P0)
            d.at(120_000)
            val openedBefore = d.tracking.opened.size
            d.battery(14, false)
            d.at(180_000)
            val texts = d.surface.visibleTexts
            d.at(3_720_000)
            val still = listOf(d.tracking.opened.size - openedBefore, d.tracking.activeRequests.size)
            val passive = d.tracking.passiveRegistered
            d.report(Activity.WALKING)
            listOf(still, passive, texts, d.openShapes())
        }

        assertEquals(listOf(listOf(0, 0), true, listOf(LOW), listOf("reduced")), outcome)
    }

    @Test
    fun `TC-229 charging while still opens nothing and walking opens the normal moving request`() {
        val outcome = run {
            val d = device()
            d.stillThenLow()
            val reduced = d.surface.visibleTexts
            d.at(240_000)
            val openedBefore = d.tracking.opened.size
            d.battery(14, true)
            d.at(300_000)
            val texts = d.surface.visibleTexts
            d.at(599_999)
            val still = listOf(d.tracking.opened.size - openedBefore, d.tracking.activeRequests.size)
            d.at(600_000)
            d.report(Activity.WALKING)
            listOf(reduced, still, texts, d.openShapes())
        }

        assertEquals(listOf(listOf(LOW), listOf(0, 0), listOf(IDLE), listOf("moving")), outcome)
    }

    @Test
    fun `TC-230 a far passive reading resumes reduced tracking while a near one does not`() {
        val outcome = run {
            val d = device()
            d.stillThenLow()
            d.at(240_000)
            d.passive(near(2))
            val afterNear = d.tracking.activeRequests.size
            d.at(300_000)
            d.passive(P1)
            listOf(afterNear, d.openShapes(), d.serverLats())
        }

        assertEquals(listOf(0, listOf("reduced"), listOf(10.0, 10.0005)), outcome)
    }

    @Test
    fun `TC-231 still in reduced tracking takes the balanced stop point and stores it`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            val openedBefore = d.tracking.opened.size
            d.activeAt(960_000, P0, 25.0)
            d.at(1_000_000)
            d.report(Activity.STILL)
            val stopping = d.openShapes()
            val noHigh = d.tracking.opened.drop(openedBefore).none { it.kind == RequestKind.HIGH }
            d.at(1_001_000)
            d.active(P1)
            listOf(stopping, noHigh, d.tracking.activeRequests.size, d.serverLats())
        }

        assertEquals(listOf(listOf("stop"), true, 0, listOf(10.0, 10.0005)), outcome)
    }

    @Test
    fun `TC-231 a stop request that never answers closes after 30 s in reduced tracking`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.activeAt(960_000, P0, 25.0)
            d.at(1_000_000)
            d.report(Activity.STILL)
            d.at(1_029_999)
            val open = d.openShapes()
            d.at(1_030_000)
            listOf(open, d.tracking.activeRequests.size, d.serverLats())
        }

        assertEquals(listOf(listOf("stop"), 0, listOf(10.0)), outcome)
    }

    @Test
    fun `TC-232 moving one point every 15 min keeps the reduced request open`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.activeAt(960_000, P0, 25.0)
            d.activeAt(1_860_000, P1, 25.0)
            d.activeAt(2_760_000, P2, 25.0)
            d.activeAt(3_660_000, P3, 25.0)
            d.openShapes()
        }

        assertEquals(listOf("reduced"), outcome)
    }

    @Test
    fun `TC-232 no point at 50 m for 30 min goes still in reduced tracking, not before`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.at(960_000)
            d.active(near(0))
            d.at(1_860_000)
            d.active(near(1))
            d.at(2_759_999)
            val before = d.openShapes()
            d.at(2_760_000)
            listOf(before, d.openShapes(), d.serverLats())
        }

        assertEquals(listOf(listOf("reduced"), listOf("stop"), listOf(10.0)), outcome)
    }

    @Test
    fun `TC-233 entering reduced tracking restarts the no-movement count at 30 min`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 25.0)
            d.at(540_000)
            d.battery(14, false)
            d.at(660_000)
            val atTen = d.openShapes()
            d.at(2_339_999)
            val before = d.openShapes()
            d.at(2_340_000)
            listOf(atTen, before, d.openShapes())
        }

        assertEquals(listOf(listOf("reduced"), listOf("reduced"), listOf("stop")), outcome)
    }

    @Test
    fun `TC-233 leaving reduced tracking restarts the no-movement count at 10 min`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.activeAt(960_000, P0, 25.0)
            d.at(2_400_000)
            d.battery(14, true)
            val switched = d.openShapes()
            d.at(2_999_999)
            val before = d.openShapes()
            d.at(3_000_000)
            listOf(switched, before, d.openShapes())
        }

        assertEquals(listOf(listOf("moving"), listOf("moving"), listOf("stop")), outcome)
    }

    @Test
    fun `TC-234 without recognition reduced tracking never goes still`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(60_000)
            d.battery(14, false)
            d.at(120_000)
            val early = d.openShapes()
            d.at(7_260_000)
            listOf(early, d.openShapes(), d.tracking.opened.none { it.shape() == "stop" })
        }

        assertEquals(listOf(listOf("reduced"), listOf("reduced"), true), outcome)
    }
}

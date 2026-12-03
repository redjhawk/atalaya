package com.jorge.locator.tracking

import android.Manifest.permission.ACTIVITY_RECOGNITION
import com.jorge.locator.foreground.BOOT
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.assertEquals
import org.junit.Test

class StillTest : TrackingTestBase() {
    /** Boot start, moving point P0 at T0+60000, STILL at T0+100000 and stop reading NEAR0 at T0+103000. */
    private fun TestScope.stillAfterStopPoint(): TrackingHarness {
        val d = device()
        d.start(BOOT)
        d.at(60_000)
        d.active(P0)
        d.at(100_000)
        d.report(Activity.STILL)
        d.at(103_000)
        d.active(NEAR0)
        return d
    }

    @Test
    fun `TC-139 still leaves one balanced stop point and no active request for an hour`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(100_000)
            d.report(Activity.STILL)
            val stopKinds = d.tracking.activeRequests.map { it.kind }
            d.at(103_000)
            d.active(NEAR0)
            val hour = (103_000L..3_700_000L step 299_750L).map {
                d.at(it)
                listOf(d.tracking.activeRequests.size, d.tracking.passiveRegistered)
            }
            listOf(stopKinds, d.serverLats(), d.serverTs().lastOrNull(), hour.distinct())
        }

        assertEquals(
            listOf(
                listOf(RequestKind.BALANCED),
                listOf(10.0, 10.0004),
                1_000_000_103_000L,
                listOf(listOf(0, true)),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-140 without a stop reading within 30 s the request closes and a late reading is ignored`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(129_999)
            val before = d.tracking.activeRequests.size
            d.at(130_000)
            val after = d.tracking.activeRequests.size
            d.at(131_000)
            d.late(P1)
            listOf(before, after, d.serverLats(), d.count())
        }

        assertEquals(listOf(1, 0, listOf(10.0), 0), outcome)
    }

    @Test
    fun `TC-141 a stop reading 1 ms before the limit is stored`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(129_999)
            d.active(P1)
            d.serverLats() to d.tracking.activeRequests.size
        }

        assertEquals(listOf(10.0, 10.0005) to 0, outcome)
    }

    @Test
    fun `TC-142 a repeated still gives no second stop point`() {
        val outcome = run {
            val d = stillAfterStopPoint()
            val openedBefore = d.tracking.opened.size
            val seen = listOf(200_000L, 300_000L).map {
                d.at(it)
                d.report(Activity.STILL)
                d.tracking.activeRequests.size
            }
            d.at(400_000)
            listOf(seen, d.tracking.opened.size - openedBefore, d.serverLats())
        }

        assertEquals(listOf(listOf(0, 0), 0, listOf(10.0, 10.0004)), outcome)
    }

    @Test
    fun `TC-143 any activity other than still resumes the moving request`() {
        val outcomes = listOf(Activity.WALKING, Activity.IN_VEHICLE, Activity.UNKNOWN).map { activity ->
            run {
                val d = stillAfterStopPoint()
                d.at(3_700_000)
                d.report(activity)
                val active = d.tracking.activeRequests.map { it.isMoving() }
                d.at(3_760_000)
                d.active(P2)
                activity to (active to d.serverLats().lastOrNull())
            }
        }

        assertEquals(
            listOf(Activity.WALKING, Activity.IN_VEHICLE, Activity.UNKNOWN).map { it to (listOf(true) to 10.001) },
            outcomes,
        )
    }

    @Test
    fun `TC-144 two stops give one stop point each`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.report(Activity.STILL)
            d.at(61_000)
            d.active(P0)
            d.at(120_000)
            d.report(Activity.WALKING)
            d.at(180_000)
            d.active(P1)
            d.at(240_000)
            d.report(Activity.STILL)
            d.at(241_000)
            d.active(FAR1)
            d.at(300_000)
            d.serverLats() to d.tracking.activeRequests.size
        }

        assertEquals(listOf(10.0, 10.0005, 10.0009) to 0, outcome)
    }

    @Test
    // Also FR-TRACKING-010 (#100): the hour without readings passes six 10-min no-movement limits, which do not apply.
    fun `TC-145 without recognition tracking never stops`() {
        val runs = listOf(
            Triple("no permission", WITH_PERMISSIONS, true),
            Triple("no Play services", WITH_RECOGNITION, false),
        )
        val outcomes = runs.map { (name, permissions, playServices) ->
            run {
                val d = device(permissions = permissions, playServices = playServices)
                d.start(BOOT)
                d.at(60_000)
                d.report(Activity.STILL)
                val kind = if (playServices) RequestKind.BALANCED else RequestKind.NETWORK
                val seen = (0L..3_600_000L step 300_000L).map {
                    d.at(it)
                    d.tracking.activeRequests.map { r -> r.isMoving(kind) }
                }
                name to (seen.distinct() to d.tracking.opened.size)
            }
        }

        assertEquals(
            listOf("no permission" to (listOf(listOf(true)) to 1), "no Play services" to (listOf(listOf(true)) to 1)),
            outcomes,
        )
    }

    @Test
    fun `TC-146 recognition granted later is used from the next start`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(60_000)
            d.permissions.granted += ACTIVITY_RECOGNITION
            d.restartInNewProcess()
            d.report(Activity.STILL)
            d.at(61_000)
            d.active(P0)
            d.tracking.activeRequests.size to d.serverLats()
        }

        assertEquals(0 to listOf(10.0), outcome)
    }
}

package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import org.junit.Assert.assertEquals
import org.junit.Test

class NoMovementTest : TrackingTestBase() {
    /** Starts with [BOOT] and, in the restart run, moves the service to a new process at T0. */
    private fun TrackingHarness.startAlreadyStill(restart: Boolean) {
        start(BOOT)
        if (restart) restartInNewProcess()
    }

    /** The already-still run of TC-174: everything it observed, and the requests the provider recorded. */
    private fun stillAtStart(restart: Boolean): Pair<List<Any>, List<ActiveRequest>> = run {
        val d = device()
        d.startAlreadyStill(restart)
        d.at(60_000)
        d.active(P0)
        d.at(120_000)
        d.active(NEAR0)
        d.at(599_999)
        val beforeLimit = d.tracking.activeRequests.map { it.isMoving() }
        d.at(600_000)
        val movingAtLimit = d.tracking.activeRequests.count { it.isMoving() }
        d.at(601_000)
        d.active(NEAR0)
        val after = (601_000L..4_200_000L step 300_000L).map {
            d.at(it)
            d.tracking.activeRequests.size to d.tracking.passiveRegistered
        }
        listOf(beforeLimit, movingAtLimit, d.serverLats(), d.serverTs(), after.distinct()) to d.tracking.opened.toList()
    }

    @Test
    fun `TC-174 started already still and never notified goes still after 10 min without movement`() {
        val outcomes = listOf(false, true).map { stillAtStart(it).first }

        val expected = listOf(
            listOf(true),
            0,
            listOf(10.0, 10.0004),
            listOf(1_000_000_060_000L, 1_000_000_601_000L),
            listOf(0 to true),
        )
        assertEquals(listOf(expected, expected), outcomes)
    }

    /** TC-185 (#84): the run delivers only readings with `acc` 25, so hybrid accuracy never opens a high request. */
    @Test
    fun `TC-185 every request recorded through moving, stop and timeout is balanced`() {
        val kinds = listOf(false, true).flatMap { stillAtStart(it).second }.map { it.kind }.distinct()

        assertEquals(listOf(RequestKind.BALANCED), kinds)
    }

    @Test
    fun `TC-175 with no reading at all the last active request closes 10 min 30 s after the start`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(629_999)
            val before = d.tracking.activeRequests.size
            val after = (630_000L..4_200_000L step 300_000L).map {
                d.at(it)
                d.tracking.activeRequests.size
            }
            listOf(before, after.distinct(), d.serverFixes().size, d.count())
        }

        assertEquals(listOf(1, listOf(0), 0, 0), outcome)
    }

    @Test
    fun `TC-176 a point at 50 m or more restarts the count, active or passive, and a nearer one does not`() {
        val outcomes = listOf("active", "passive").map { how ->
            run {
                val d = device()
                d.start(BOOT)
                d.at(60_000)
                d.active(P0)
                d.at(300_000)
                if (how == "active") d.active(P1) else d.passive(P1)
                d.at(500_000)
                d.active(FAR1)
                d.at(600_000)
                val atFirstLimit = d.tracking.activeRequests.map { it.isMoving() }
                d.at(899_999)
                val beforeLimit = d.tracking.activeRequests.map { it.isMoving() }
                d.at(930_000)
                how to listOf(atFirstLimit, beforeLimit, d.tracking.activeRequests.size, d.serverLats())
            }
        }

        val expected = listOf(listOf(true), listOf(true), 0, listOf(10.0, 10.0005))
        assertEquals(listOf("active" to expected, "passive" to expected), outcomes)
    }

    @Test
    fun `TC-177 the first point near the limit does not delay going still`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(590_000)
            d.active(P0)
            d.at(630_000)
            d.tracking.activeRequests.size to d.serverLats()
        }

        assertEquals(0 to listOf(10.0), outcome)
    }

    @Test
    fun `TC-178 STILL before the limit goes still at once and nothing stops again while still`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(120_000)
            d.report(Activity.STILL)
            d.at(121_000)
            d.active(NEAR0)
            val counts = mutableListOf(d.tracking.activeRequests.size)
            d.at(600_000)
            counts += d.tracking.activeRequests.size
            d.at(700_000)
            d.report(Activity.STILL)
            counts += d.tracking.activeRequests.size
            d.at(1_300_000)
            counts += d.tracking.activeRequests.size
            listOf(d.serverLats(), counts.distinct(), d.tracking.opened.size)
        }

        assertEquals(listOf(listOf(10.0, 10.0004), listOf(0), 2), outcome)
    }

    @Test
    fun `TC-183 without recognition the no-movement timeout does not apply`() {
        val runs = listOf(
            Triple("no permission", WITH_PERMISSIONS, true),
            Triple("no Play services", WITH_RECOGNITION, false),
        )
        val outcomes = runs.map { (name, permissions, playServices) ->
            run {
                val d = device(permissions = permissions, playServices = playServices)
                d.start(BOOT)
                d.at(60_000)
                d.active(P0)
                d.at(120_000)
                d.active(NEAR0)
                val kind = if (playServices) RequestKind.BALANCED else RequestKind.NETWORK
                val seen = (0L..1_800_000L step 60_000L).map {
                    d.at(it)
                    d.tracking.activeRequests.map { r -> r.isMoving(kind) }
                }
                name to listOf(seen.distinct(), d.serverLats())
            }
        }

        assertEquals(
            listOf(
                "no permission" to listOf(listOf(listOf(true)), listOf(10.0)),
                "no Play services" to listOf(listOf(listOf(true)), listOf(10.0)),
            ),
            outcomes,
        )
    }
}

package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import org.junit.Assert.assertEquals
import org.junit.Test

class PassiveTest : TrackingTestBase() {
    @Test
    fun `TC-147 a passive reading is stored at 50 m or more from the last stored point`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.report(Activity.WALKING)
            d.at(60_000)
            d.active(P0)
            d.at(70_000)
            d.passive(P1, prov = "gps")
            d.at(80_000)
            d.passive(FAR1, prov = "gps")
            listOf(d.serverLats(), d.serverProvs(), d.serverTs())
        }

        assertEquals(
            listOf(listOf(10.0, 10.0005), listOf("fused", "gps"), listOf(1_000_000_060_000L, 1_000_000_070_000L)),
            outcome,
        )
    }

    @Test
    fun `TC-148 passive readings while still are stored without an active request`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(103_000)
            d.active(P0)
            val afterStop = d.serverFixes().size
            val active = listOf(200_000L to NEAR0, 300_000L to P1).map { (t, p) ->
                d.at(t)
                d.passive(p)
                d.tracking.activeRequests.size
            }
            listOf(afterStop, d.serverLats().drop(afterStop), active)
        }

        assertEquals(listOf(1, listOf(10.0005), listOf(0, 0)), outcome)
    }

    @Test
    fun `TC-149 the first passive reading is stored and a duplicate is not`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(30_000)
            d.passive(P0)
            d.passive(P0)
            d.serverLats()
        }

        assertEquals(listOf(10.0), outcome)
    }

    @Test
    fun `TC-150 invalid passive readings are not stored`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(70_000)
            d.passive(P2, prov = "passive")
            d.passive(d.reading(P2, prov = "gps").copy(acc = -1.0))
            d.serverLats()
        }

        assertEquals(listOf(10.0), outcome)
    }
}

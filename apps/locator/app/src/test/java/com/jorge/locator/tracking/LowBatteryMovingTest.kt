package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.location.T0
import org.junit.Assert.assertEquals
import org.junit.Test

class LowBatteryMovingTest : TrackingTestBase() {
    private val highKinds = setOf(RequestKind.HIGH)

    @Test
    fun `TC-223 bad accuracy in reduced tracking is stored and never opens a high request`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            val openedBefore = d.tracking.opened.size
            val after = mutableListOf<List<String>>()
            d.activeAt(960_000, P0, 150.0)
            after += d.openShapes()
            d.activeAt(1_860_000, P1, 200.0)
            after += d.openShapes()
            d.activeAt(2_760_000, P2, 101.0)
            after += d.openShapes()
            listOf(after, d.tracking.opened.drop(openedBefore).none { it.kind in highKinds }, d.serverLats(), d.serverAccs())
        }

        assertEquals(
            listOf(
                List(3) { listOf("reduced") },
                true,
                listOf(10.0, 10.0005, 10.001),
                listOf(150.0, 200.0, 101.0),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-224 high goes to reduced and back to normal opens high accuracy again whatever the accuracy`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 40.0)
            d.activeAt(120_000, P1, 150.0)
            val going = d.openKinds()
            d.at(180_000)
            d.battery(14, false)
            d.at(240_000)
            val reduced = d.openShapes()
            d.at(1_200_000)
            d.battery(14, true)
            d.at(1_259_999)
            val normal = d.openKinds() to d.openShapes()
            d.at(1_260_000)
            d.active(P2, acc = 150.0)
            listOf(going, reduced, normal, d.openShapes(), d.tracking.maxActiveOpen)
        }

        assertEquals(
            listOf(
                listOf(RequestKind.HIGH),
                listOf("reduced"),
                listOf(RequestKind.HIGH) to listOf("moving"),
                listOf("moving"),
                1,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-225 one hour moving in reduced tracking sends a point every 15 min within 15 min`() {
        val times = listOf(60_000L, 960_000L, 1_860_000L, 2_760_000L, 3_660_000L)
        val points = listOf(P0, P1, P2, P3, P4)
        val outcome = run {
            val d = device()
            d.reducedMoving()
            times.zip(points).forEach { (t, p) -> d.activeAt(t, p, 25.0) }
            d.at(3_700_000)
            val inTime = d.requests.flatMap { r -> r.fixTs.map { ts -> r.atMs <= ts + 900_000L } }
            listOf(d.serverLats(), d.serverTs(), inTime, d.count())
        }

        assertEquals(
            listOf(
                listOf(10.0, 10.0005, 10.001, 10.0015, 10.002),
                times.map { T0 + it },
                List(5) { true },
                0,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-226 reduced points taken offline are sent once when the network returns`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.loseNetwork()
            d.activeAt(960_000, P0, 25.0)
            d.activeAt(1_860_000, P1, 25.0)
            d.at(1_999_999)
            val offline = d.serverFixes().size
            d.at(2_000_000)
            d.networkComesBack()
            d.at(2_060_000)
            listOf(offline, d.serverLats(), d.count())
        }

        assertEquals(listOf(0, listOf(10.0, 10.0005), 0), outcome)
    }

    @Test
    fun `TC-227 passive readings are stored as before in reduced tracking`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.active(P0)
            d.at(120_000)
            d.passive(P1)
            d.at(130_000)
            d.passive(Pos(10.0006, 20.0))
            d.serverLats() to d.openShapes()
        }

        assertEquals(listOf(10.0, 10.0005) to listOf("reduced"), outcome)
    }
}

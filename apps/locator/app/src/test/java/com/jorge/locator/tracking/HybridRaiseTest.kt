package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.IDLE
import org.junit.Assert.assertEquals
import org.junit.Test

class HybridRaiseTest : TrackingTestBase() {
    private val highKinds = setOf(RequestKind.HIGH, RequestKind.GPS)

    @Test
    fun `TC-188 every start path opens only the balanced moving request`() {
        val starts = listOf("Play services" to true, "no Play services" to false).map { (name, playServices) ->
            run {
                val d = device(playServices = playServices)
                d.start(BOOT)
                val kind = if (playServices) RequestKind.BALANCED else RequestKind.NETWORK
                name to (d.tracking.activeRequests.map { it.isMoving(kind) } to d.tracking.opened.none { it.kind in highKinds })
            }
        }
        val restart = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 150.0)
            val before = d.openKinds()
            d.restartInNewProcess()
            before to (d.tracking.activeRequests.map { it.isMoving() } to d.tracking.opened.none { it.kind in highKinds })
        }

        assertEquals(
            listOf("Play services", "no Play services").map { it to (listOf(true) to true) } to
                (listOf(RequestKind.HIGH) to (listOf(true) to true)),
            starts to restart,
        )
    }

    @Test
    fun `TC-189 a moving reading over 100 m replaces the moving request by the high one`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            val before = d.surface.visibleTexts
            d.activeAt(60_000, P0, 40.0)
            val afterGood = d.tracking.activeRequests.map { it.isMoving() }
            d.activeAt(120_000, P1, 150.0)
            val afterBad = d.tracking.activeRequests.toList()
            val after = d.surface.visibleTexts
            d.activeAt(240_000, P2, 8.0)
            listOf(afterGood, afterBad, d.serverLats(), d.serverAccs(), before, after)
        }

        assertEquals(
            listOf(
                listOf(true),
                listOf(ActiveRequest(RequestKind.HIGH, Tracker.MOVING_INTERVAL_MS, 50.0)),
                listOf(10.0, 10.0005, 10.001),
                listOf(40.0, 150.0, 8.0),
                listOf(IDLE),
                listOf(IDLE),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-190 only an accuracy strictly over 100 m goes high`() {
        val outcomes = listOf(100.0, 80.0, 100.5).map { acc ->
            run {
                val d = device()
                d.start(BOOT)
                d.activeAt(60_000, P0, acc)
                acc to (d.openKinds() to d.serverLats())
            }
        }

        assertEquals(
            listOf(
                100.0 to (listOf(RequestKind.BALANCED) to listOf(10.0)),
                80.0 to (listOf(RequestKind.BALANCED) to listOf(10.0)),
                100.5 to (listOf(RequestKind.HIGH) to listOf(10.0)),
            ),
            outcomes,
        )
    }

    @Test
    fun `TC-191 an invalid reading neither raises nor counts toward lowering`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 150.0, prov = "bogus")
            val afterBogus = d.openKinds()
            d.activeAt(120_000, P1, 40.0)
            d.activeAt(180_000, P2, 150.0)
            val high = d.openKinds()
            listOf(P3, P4, P5).forEachIndexed { i, p -> d.activeAt(240_000L + i * 60_000L, p, 10.0, prov = "bogus") }
            listOf(afterBogus, high, d.openKinds(), d.serverLats())
        }

        assertEquals(
            listOf(
                listOf(RequestKind.BALANCED),
                listOf(RequestKind.HIGH),
                listOf(RequestKind.HIGH),
                listOf(10.0005, 10.001),
            ),
            outcome,
        )
    }
}

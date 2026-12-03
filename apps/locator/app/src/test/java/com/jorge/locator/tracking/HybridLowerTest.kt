package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import org.junit.Assert.assertEquals
import org.junit.Test

class HybridLowerTest : TrackingTestBase() {
    @Test
    fun `TC-192 three moving readings in a row of 50 m or less go back to balanced`() {
        val outcome = run {
            val d = device()
            d.goHigh()
            d.activeAt(240_000, P2, 10.0)
            val afterOne = d.openKinds()
            d.activeAt(360_000, P3, 12.0)
            val afterTwo = d.openKinds()
            d.activeAt(480_000, P4, 9.0)
            val afterThree = d.tracking.activeRequests.map { it.isMoving() }
            listOf(afterOne, afterTwo, afterThree, d.serverLats())
        }

        assertEquals(
            listOf(
                listOf(RequestKind.HIGH),
                listOf(RequestKind.HIGH),
                listOf(true),
                listOf(10.0, 10.0005, 10.001, 10.0015, 10.002),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-193 a reading over 50 m resets the count of good readings`() {
        val outcome = run {
            val d = device()
            d.goHigh()
            val readings = listOf(P2 to 10.0, P3 to 80.0, P4 to 12.0, P5 to 9.0)
            readings.forEachIndexed { i, (p, acc) -> d.activeAt(240_000L + i * 120_000L, p, acc) }
            val afterP5 = d.openKinds()
            d.activeAt(720_000, P6, 11.0)
            listOf(afterP5, d.openKinds(), d.serverLats())
        }

        assertEquals(
            listOf(
                listOf(RequestKind.HIGH),
                listOf(RequestKind.BALANCED),
                listOf(10.0, 10.0005, 10.001, 10.0015, 10.002, 10.0025, 10.003),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-194 an accuracy of exactly 50 m counts as good`() {
        val outcome = run {
            val d = device()
            val high = d.goHigh()
            listOf(P2, P3, P4).forEachIndexed { i, p -> d.activeAt(240_000L + i * 120_000L, p, 50.0) }
            high to d.tracking.activeRequests.map { it.isMoving() }
        }

        assertEquals(listOf(RequestKind.HIGH) to listOf(true), outcome)
    }

    @Test
    fun `TC-195 the good count starts at zero on going high and switching repeats`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            val readings = listOf(P0 to 10.0, P1 to 12.0, P2 to 150.0, P3 to 9.0, P4 to 11.0, P5 to 8.0, P6 to 200.0)
            val seen = readings.mapIndexed { i, (p, acc) ->
                d.activeAt(60_000L + i * 120_000L, p, acc)
                d.openKinds()
            }
            seen.drop(3) to d.tracking.opened.count { it.kind == RequestKind.HIGH }
        }

        assertEquals(
            listOf(
                listOf(RequestKind.HIGH),
                listOf(RequestKind.HIGH),
                listOf(RequestKind.BALANCED),
                listOf(RequestKind.HIGH),
            ) to 2,
            outcome,
        )
    }
}

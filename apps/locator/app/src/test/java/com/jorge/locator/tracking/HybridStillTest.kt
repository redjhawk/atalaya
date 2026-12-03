package com.jorge.locator.tracking

import org.junit.Assert.assertEquals
import org.junit.Test

class HybridStillTest : TrackingTestBase() {
    private val stopRequest = ActiveRequest(RequestKind.BALANCED, Tracker.STOP_INTERVAL_MS, 0.0)

    @Test
    fun `TC-196 still while high takes a balanced stop point and resumes balanced`() {
        val outcome = run {
            val d = device()
            val high = d.goHigh()
            d.at(180_000)
            d.report(Activity.STILL)
            val stopping = d.tracking.activeRequests.toList()
            d.activeAt(181_000, P2, 20.0)
            val afterStop = d.tracking.activeRequests.size
            d.at(899_999)
            val beforeResume = d.tracking.activeRequests.size
            d.at(900_000)
            d.report(Activity.WALKING)
            val resumed = d.tracking.activeRequests.map { it.isMoving() }
            listOf(high, stopping, afterStop, beforeResume, resumed, d.serverLats())
        }

        assertEquals(
            listOf(listOf(RequestKind.HIGH), listOf(stopRequest), 0, 0, listOf(true), listOf(10.0, 10.0005, 10.001)),
            outcome,
        )
    }

    @Test
    fun `TC-197 the no-movement timeout while high stops balanced and a passive reading resumes balanced`() {
        val outcome = run {
            val d = device()
            d.goHigh()
            d.at(719_999)
            val beforeTimeout = d.openKinds()
            d.at(720_000)
            val stopping = d.tracking.activeRequests.toList()
            d.activeAt(721_000, P2, 30.0)
            val still = (721_000L..999_999L step 69_749L).map {
                d.at(it)
                d.tracking.activeRequests.size
            }
            d.at(1_000_000)
            d.passive(P3, acc = 20.0)
            listOf(
                beforeTimeout,
                stopping,
                still.distinct(),
                d.tracking.activeRequests.map { it.isMoving() },
                d.serverLats(),
            )
        }

        assertEquals(
            listOf(
                listOf(RequestKind.HIGH),
                listOf(stopRequest),
                listOf(0),
                listOf(true),
                listOf(10.0, 10.0005, 10.001, 10.0015),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-198 still without a stop point opens no request for an hour`() {
        val outcome = run {
            val d = device()
            val high = d.goHigh()
            d.at(180_000)
            d.report(Activity.STILL)
            val openedBefore = d.tracking.opened.size
            val hour = (210_000L..3_780_000L step 297_500L).map {
                d.at(it)
                d.tracking.activeRequests.size
            }
            listOf(high, hour.distinct(), d.tracking.opened.drop(openedBefore).none { it.kind == RequestKind.HIGH })
        }

        assertEquals(listOf(listOf(RequestKind.HIGH), listOf(0), true), outcome)
    }

    @Test
    fun `TC-199 a stop point with bad accuracy is stored and does not go high`() {
        val outcome = run {
            val d = device()
            val high = d.goHigh()
            d.at(180_000)
            d.report(Activity.STILL)
            val openedBefore = d.tracking.opened.size
            d.activeAt(181_000, P2, 300.0)
            val after = (181_000L..900_000L step 59_916L).map {
                d.at(it)
                d.tracking.activeRequests.size
            }
            listOf(high, d.serverAccs().last(), after.distinct(), d.tracking.opened.size - openedBefore)
        }

        assertEquals(listOf(listOf(RequestKind.HIGH), 300.0, listOf(0), 0), outcome)
    }

    @Test
    fun `TC-200 movement while stopping from high resumes balanced`() {
        val outcome = run {
            val d = device()
            val high = d.goHigh()
            d.at(180_000)
            d.report(Activity.STILL)
            d.at(185_000)
            d.report(Activity.WALKING)
            high to d.tracking.activeRequests.map { it.isMoving() }
        }

        assertEquals(listOf(RequestKind.HIGH) to listOf(true), outcome)
    }
}

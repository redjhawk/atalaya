package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.queue.cut
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.assertEquals
import org.junit.Test

class OfflineTrackingTest : TrackingTestBase() {
    /** Boot start without network; moving points P1, P2, P3 at T0+240000, T0+480000, T0+720000. */
    private fun TestScope.walkWithoutNetwork(): TrackingHarness {
        val d = device(permissions = WITH_PERMISSIONS)
        d.loseNetwork()
        d.start(BOOT)
        listOf(P1, P2, P3).forEachIndexed { i, p ->
            d.at(240_000L * (i + 1))
            d.active(p)
        }
        return d
    }

    @Test
    fun `TC-151 points wait in the queue and are sent oldest first when the network returns`() {
        val outcome = run {
            val d = walkWithoutNetwork()
            d.at(800_000)
            // Queued: the three points and the start sample of #86.
            val before = d.requests.size to d.count()
            d.networkComesBack()
            val ids = d.requests.flatMap { it.fixIds }
            listOf(before, d.serverLats(), ids.size == ids.toSet().size, d.count())
        }

        assertEquals(listOf(0 to 4, listOf(10.0005, 10.001, 10.0015), true, 0), outcome)
    }

    @Test
    fun `TC-152 a lost confirmation resends the same three client ids`() {
        val outcome = run {
            val d = walkWithoutNetwork()
            d.at(800_000)
            d.responses.answer(cut)
            d.networkComesBack()
            d.at(1_400_000)
            val perRequest = d.requests.map { it.fixIds.toSet() }
            listOf(perRequest.size >= 2, perRequest.flatten().toSet().size, d.count())
        }

        assertEquals(listOf(true, 3, 0), outcome)
    }

    @Test
    fun `TC-153 queued points survive a process restart`() {
        val outcome = run {
            val d = walkWithoutNetwork()
            d.at(800_000)
            d.restartInNewProcess()
            d.networkComesBack()
            d.serverLats()
        }

        assertEquals(listOf(10.0005, 10.001, 10.0015), outcome)
    }
}

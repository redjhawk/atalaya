package com.jorge.locator.queue

import com.jorge.locator.location.T0
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RetryTest : QueueTestBase() {
    @Test
    fun `TC-086 retries wait 30 s then 1 2 4 8 min then 15 min repeated`() = queueTest {
        val expected = listOf(0L, 30_000L, 90_000L, 210_000L, 450_000L, 930_000L, 1_830_000L, 2_730_000L).map { T0 + it }
        responses.otherwise = status(503)
        enqueue(R1)

        expected.drop(1).forEach {
            at(it - 1)
            at(it)
        }

        assertEquals(expected, requests.map { it.atMs })
    }

    @Test
    fun `TC-086 retries take no real waiting`() {
        val started = System.nanoTime()

        `TC-086 retries wait 30 s then 1 2 4 8 min then 15 min repeated`()

        assertTrue((System.nanoTime() - started) < 5_000_000_000L)
    }

    @Test
    fun `TC-087 a confirmed batch resets the wait`() = queueTest {
        responses.answer(status(503), status(503), echo)
        responses.otherwise = status(503)
        enqueue(R1)
        at(T0 + 30_000L)
        at(T0 + 90_000L)
        at(T0 + 100_000L)
        enqueue(R2)

        at(T0 + 129_999L)
        at(T0 + 130_000L)

        assertEquals(
            listOf(0L, 30_000L, 90_000L, 100_000L, 130_000L).map { T0 + it },
            requests.map { it.atMs },
        )
    }

    @Test
    fun `TC-088 a new report does not wait for the pending retry`() = queueTest {
        responses.answer(status(503), status(503))
        enqueue(R1)
        at(T0 + 30_000L)
        at(T0 + 40_000L)

        enqueue(R2)

        assertEquals(
            listOf(T0 + 40_000L, json("[$R1_FIX_JSON]"), json("[$R1_SAMPLE_JSON, $R2_SAMPLE_JSON]"), 0),
            listOf(
                requests.lastOrNull()?.atMs,
                requests.lastOrNull()?.fixes?.withoutIds(),
                requests.lastOrNull()?.samples?.withoutIds(),
                count(),
            ),
        )
    }

    @Test
    fun `TC-089 a retry without network waits for the network to return`() = queueTest {
        responses.answer(status(503))
        enqueue(R1)
        at(T0 + 10_000L)
        loseNetwork()
        at(T0 + 30_000L)
        at(T0 + 1_000_000L)

        networkComesBack()

        assertEquals(
            Pair(listOf(T0, T0 + 1_000_000L), 0),
            Pair(requests.map { it.atMs }, count()),
        )
    }
}

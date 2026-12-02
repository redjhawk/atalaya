package com.jorge.locator.queue

import com.jorge.locator.location.T0
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test

class BatchTest : QueueTestBase() {
    @Test
    fun `TC-074 nothing is sent before the network returns`() = queueTest {
        loseNetwork()

        enqueue(R1, R2, R3)

        assertEquals(Pair(0, 5), Pair(requests.size, count()))
    }

    @Test
    fun `TC-074 accumulated reports are sent oldest first when the network returns`() = queueTest {
        loseNetwork()
        enqueue(R1, R2, R3)

        networkComesBack()

        assertEquals(
            Triple(
                listOf(listOf(999_999_990_000L, 1_000_000_002_000L)),
                listOf(listOf(1_000_000_000_000L, 1_000_000_001_000L, 1_000_000_002_000L)),
                0,
            ),
            Triple(requests.map { it.fixTs }, requests.map { it.sampleTs }, count()),
        )
    }

    @Test
    fun `TC-075 unreachable server keeps reports until the network returns`() = queueTest {
        address.url = refusedAddress()
        loseNetwork()
        enqueue(R1, R2)
        val whileUnreachable = count()
        address.url = server.url("/")

        networkComesBack()

        assertEquals(
            Triple(3, listOf(Pair(1, 2)), 0),
            Triple(whileUnreachable, requests.map { Pair(it.fixes.size, it.samples.size) }, count()),
        )
    }

    @Test
    fun `TC-076 over 500 items are split in batches of 500 oldest first in one attempt`() = queueTest {
        loseNetwork()
        val ts = (0..1200).map { T0 - 1_201_000L + 1_000L * it }
        enqueue(*ts.map { report(ts = it) }.toTypedArray())

        networkComesBack()

        val expected = listOf(ts.subList(0, 500), ts.subList(500, 1000), ts.subList(1000, 1201))
        assertEquals(
            Triple(expected, expected, 0),
            Triple(requests.map { it.fixTs }, requests.map { it.sampleTs }, count()),
        )
    }

    @Test
    fun `TC-077 samples alone over the limit make no empty batch`() = queueTest {
        loseNetwork()
        enqueue(*Array(501) { report(ts = T0 - 501 + it, withFix = false) })

        networkComesBack()

        assertEquals(
            listOf(Pair(0, 500), Pair(0, 1)),
            requests.map { Pair(it.fixes.size, it.samples.size) },
        )
    }

    @Test
    fun `TC-077 the second batch holds the newest sample`() = queueTest {
        loseNetwork()
        enqueue(*Array(501) { report(ts = T0 - 501 + it, withFix = false) })

        networkComesBack()

        assertEquals(listOf(T0 - 1), requests.lastOrNull()?.sampleTs)
    }

    @Test
    fun `TC-078 fixes with equal time go in order of entry`() = queueTest {
        loseNetwork()
        enqueue(*Array(501) { report(ts = 999_999_990_000L, sampleTs = T0 - 501 + it, lon = it.toDouble()) })

        networkComesBack()

        assertEquals(
            listOf((0 until 500).map { it.toDouble() }, listOf(500.0)),
            requests.map { request -> request.fixes.map { it.getValue("lon").jsonPrimitive.double } },
        )
    }

    @Test
    fun `TC-079 partial confirmation removes only the listed element`() = queueTest {
        responses.answer({ confirm(it.fixIds, emptyList()) })

        enqueue(R1)

        assertEquals(1, count())
    }

    @Test
    fun `TC-079 unconfirmed sample is sent again with the next report`() = queueTest {
        responses.answer({ confirm(it.fixIds, emptyList()) })
        enqueue(R1)
        val unconfirmed = requests.firstOrNull()?.samples.orEmpty()

        enqueue(R2)

        assertEquals(
            Triple(2, unconfirmed + listOf(json(R2_SAMPLE_JSON)), 0),
            Triple(
                requests.size,
                requests.lastOrNull()?.samples.orEmpty().let { it.take(1) + it.drop(1).withoutIds() },
                count(),
            ),
        )
    }

    @Test
    fun `TC-080 attempt stops at the first failing batch`() = queueTest {
        loseNetwork()
        val ts = (0 until 600).map { T0 - 600_000L + 1_000L * it }
        enqueue(*ts.map { report(ts = it) }.toTypedArray())
        responses.answer(echo)
        responses.otherwise = status(503)

        networkComesBack()

        assertEquals(Pair(2, 200), Pair(requests.size, count()))
    }

    @Test
    fun `TC-080 the newest reports wait for the retry`() = queueTest {
        loseNetwork()
        val ts = (0 until 600).map { T0 - 600_000L + 1_000L * it }
        enqueue(*ts.map { report(ts = it) }.toTypedArray())
        responses.answer(echo)
        responses.otherwise = status(503)
        networkComesBack()

        at(T0 + 29_999L)
        val beforeRetry = requests.size
        at(T0 + 30_000L)

        assertEquals(
            Triple(2, 3, ts.subList(500, 600)),
            Triple(beforeRetry, requests.size, requests.lastOrNull()?.fixTs),
        )
    }
}

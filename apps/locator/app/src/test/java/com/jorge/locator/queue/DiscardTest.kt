package com.jorge.locator.queue

import com.jorge.locator.location.T0
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test

class DiscardTest : QueueTestBase() {
    private val QueueHarness.sentFixTs: List<Long> get() = requests.flatMap { it.fixTs }
    private val QueueHarness.sentSampleTs: List<Long> get() = requests.flatMap { it.sampleTs }

    @Test
    fun `TC-090 exactly 24 h is kept and older is discarded on enqueue`() = queueTest {
        loseNetwork()

        enqueue(report(ts = T0 - DAY), report(ts = T0 - DAY - 1), report(ts = T0 + 60_000L))

        assertEquals(4, count())
    }

    @Test
    fun `TC-090 only reports within 24 h or in the future are sent`() = queueTest {
        loseNetwork()
        enqueue(report(ts = T0 - DAY), report(ts = T0 - DAY - 1), report(ts = T0 + 60_000L))

        networkComesBack()

        assertEquals(
            listOf(Pair(listOf(T0 - DAY, T0 + 60_000L), listOf(T0 - DAY, T0 + 60_000L))),
            requests.map { Pair(it.fixTs, it.sampleTs) },
        )
    }

    @Test
    fun `TC-091 age is measured when the batch is built`() = queueTest {
        loseNetwork()
        enqueue(R1)
        at(T0 + DAY)

        networkComesBack()

        assertEquals(
            listOf(Pair(emptyList<Long>(), listOf(T0))),
            requests.map { Pair(it.fixTs, it.sampleTs) },
        )
    }

    @Test
    fun `TC-092 expired elements are discarded on enqueue`() = queueTest {
        loseNetwork()
        enqueue(R1)
        at(T0 + DAY + 1)

        enqueue(report(ts = T0 + DAY, withFix = false))

        assertEquals(1, count())
    }

    @Test
    fun `TC-092 only the fresh report is sent`() = queueTest {
        loseNetwork()
        enqueue(R1)
        at(T0 + DAY + 1)
        enqueue(report(ts = T0 + DAY, withFix = false))

        networkComesBack()

        assertEquals(
            listOf(Pair(emptyList<Long>(), listOf(T0 + DAY))),
            requests.map { Pair(it.fixTs, it.sampleTs) },
        )
    }

    @Test
    fun `TC-093 an element of a failed batch that expires is never sent`() = queueTest {
        responses.answer(status(503))
        enqueue(R1)
        val failedIds = requests.firstOrNull()?.ids.orEmpty()
        loseNetwork()
        at(T0 + DAY + 10_000L)
        enqueue(report(ts = T0 + DAY + 10_000L, withFix = false))

        networkComesBack()

        assertEquals(
            listOf(Triple(emptyList<Long>(), listOf(T0 + DAY + 10_000L), false)),
            requests.drop(1).map { request -> Triple(request.fixTs, request.sampleTs, request.ids.any { it in failedIds }) },
        )
    }

    @Test
    fun `TC-093 a queue left with only expired elements sends no empty batch`() = queueTest {
        responses.answer(status(503))
        enqueue(R1)
        loseNetwork()
        at(T0 + DAY + 10_000L)

        networkComesBack()

        assertEquals(Pair(1, 0), Pair(requests.size, count()))
    }

    @Test
    fun `TC-094 a full queue stays at 5000 after an enqueue`() = queueTest {
        loseNetwork()
        enqueue(*fullQueueReports().toTypedArray())

        enqueue(report(ts = T0))

        assertEquals(5000, count())
    }

    @Test
    fun `TC-094 a full queue drops the oldest report to keep the new one`() = queueTest {
        loseNetwork()
        enqueue(*fullQueueReports().toTypedArray())
        enqueue(report(ts = T0))

        networkComesBack()

        assertEquals(
            listOf(true, true, false, false, 2500, 2500),
            listOf(
                T0 in sentFixTs,
                T0 in sentSampleTs,
                T0 - 5_000_000L in sentFixTs,
                T0 - 4_999_000L in sentSampleTs,
                sentFixTs.size,
                sentSampleTs.size,
            ),
        )
    }

    @Test
    fun `TC-095 one element short of full drops only the oldest element`() = queueTest {
        loseNetwork()
        enqueue(report(ts = T0 - 9_000_000L, withFix = false))
        enqueue(*fullQueueReports().take(2499).toTypedArray())

        enqueue(report(ts = T0))
        val after = count()

        networkComesBack()

        assertEquals(
            listOf(5000, 2500, 2500, false),
            listOf(after, sentFixTs.size, sentSampleTs.size, T0 - 9_000_000L in sentSampleTs),
        )
    }

    @Test
    fun `TC-096 a sample entering a full queue drops only the oldest fix`() = queueTest {
        loseNetwork()
        enqueue(*fullQueueReports().toTypedArray())
        enqueue(report(ts = T0, withFix = false))
        val after = count()

        networkComesBack()

        assertEquals(
            listOf(5000, false, true),
            listOf(after, T0 - 5_000_000L in sentFixTs, T0 - 4_999_000L in sentSampleTs),
        )
    }

    @Test
    fun `TC-097 equal times drop the element that entered first`() = queueTest {
        loseNetwork()
        enqueue(report(ts = T0 - 9_000_000L, withFix = false, level = 11))
        enqueue(report(ts = T0 - 9_000_000L, withFix = false, level = 22))
        enqueue(*fullQueueReports().take(2499).toTypedArray())
        enqueue(report(ts = T0, withFix = false))

        networkComesBack()

        assertEquals(
            listOf(22),
            requests.flatMap { it.samples }
                .filter { it.getValue("ts").jsonPrimitive.content == (T0 - 9_000_000L).toString() }
                .map { it.getValue("battery").jsonObject.getValue("level").jsonPrimitive.int },
        )
    }

    @Test
    fun `TC-098 a new report older than everything queued still enters`() = queueTest {
        loseNetwork()
        enqueue(*fullQueueReports().toTypedArray())
        enqueue(report(ts = T0 - 6_000_000L))
        val after = count()

        networkComesBack()

        assertEquals(
            listOf(5000, true, true, false, false),
            listOf(
                after,
                T0 - 6_000_000L in sentFixTs,
                T0 - 6_000_000L in sentSampleTs,
                T0 - 5_000_000L in sentFixTs,
                T0 - 4_999_000L in sentSampleTs,
            ),
        )
    }
}

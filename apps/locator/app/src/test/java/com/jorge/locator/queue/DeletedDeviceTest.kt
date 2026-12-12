package com.jorge.locator.queue

import com.jorge.locator.location.T0
import okhttp3.mockwebserver.MockResponse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * #117 (component `locator`): after a device is deleted on the panel, the device API answers its requests as it
 * answers an unenrolled device. The app is unchanged and must stay well-behaved against those answers.
 */
class DeletedDeviceTest : QueueTestBase() {
    private fun text(code: Int, body: String): Answer = {
        MockResponse().setResponseCode(code).setHeader("Content-Type", "text/plain").setBody(body)
    }

    private fun QueueHarness.values(): List<Any?> {
        val sent = requests.lastOrNull()
        return listOf(count(), sent?.fixes?.withoutIds(), sent?.samples?.withoutIds())
    }

    private fun rejectedKeepsQueue(code: Int) = queueTest {
        responses.answer(status(code))

        enqueue(R1)

        assertEquals(
            listOf(2, null, json("[$R1_FIX_JSON]"), json("[$R1_SAMPLE_JSON]")),
            listOf(count(), queue.lastConfirmedMs()) + values().drop(1),
        )
    }

    @Test
    fun `TC-201 TC-081 401 for a deleted device keeps the queue and no confirmed batch`() = rejectedKeepsQueue(401)

    @Test
    fun `TC-201 TC-081 404 for a deleted device keeps the queue and no confirmed batch`() = rejectedKeepsQueue(404)

    @Test
    fun `TC-201 repeated 401 keep the same ids and values and retry with backoff`() = queueTest {
        responses.otherwise = status(401)

        enqueue(R1)
        at(T0 + 1_800_000L)

        assertEquals(
            listOf(6, 1, 2, null),
            listOf(
                requests.size,
                requests.map { Pair(it.fixes, it.samples) }.distinct().size,
                count(),
                queue.lastConfirmedMs(),
            ),
        )
    }

    @Test
    fun `TC-202 a 401 then a 200 sends the retained elements again and empties the queue`() = queueTest {
        responses.answer(status(401))
        enqueue(R1)

        at(T0 + 30_000L)

        assertEquals(
            Pair(listOf(2, 1, 0), 1_000_000_030_000L),
            Pair(listOf(requests.size, requests.map { it.ids }.distinct().size, count()), queue.lastConfirmedMs()),
        )
    }

    @Test
    fun `TC-202 nothing is lost or duplicated after enrolling again`() = queueTest {
        responses.answer(status(401))
        enqueue(R1)
        at(T0 + 30_000L)

        enqueue(R2)

        assertEquals(
            listOf(json("[]"), json("[$R2_SAMPLE_JSON]")),
            listOf(requests.last().fixes.withoutIds(), requests.last().samples.withoutIds()),
        )
    }

    @Test
    fun `TC-204 the app resumes with the same device id and no extra request`() = queueTest {
        responses.answer(status(401), status(401), status(401))
        enqueue(R1)

        at(T0 + 210_000L)

        assertEquals(
            listOf(4, 1, 0),
            listOf(requests.size, requests.map { it.path }.distinct().size, count()),
        )
    }

    @Test
    fun `TC-205 telemetry uses only the telemetry route of this device`() = queueTest {
        responses.answer(status(401), status(404))
        enqueue(R1)
        at(T0 + 90_000L)
        enqueue(R2)

        val paths = requests.map { it.path }.distinct()
        assertTrue(
            paths.toString(),
            paths.size == 1 && paths.all { it.matches(Regex("^/telemetry/[a-z0-9][a-z0-9-]{0,63}$")) },
        )
    }

    private fun contractAnswerKeepsQueue(code: Int, body: String) = queueTest {
        responses.answer(text(code, body))

        enqueue(R1)

        assertEquals(Pair(2, null), Pair(count(), queue.lastConfirmedMs()))
    }

    @Test
    fun `TC-206 404 device not found keeps the queue`() = contractAnswerKeepsQueue(404, "device not found\n")

    @Test
    fun `TC-206 409 device not deletable keeps the queue`() = contractAnswerKeepsQueue(409, "device not deletable\n")

    @Test
    fun `TC-206 503 database unavailable keeps the queue`() = contractAnswerKeepsQueue(503, "database unavailable\n")

    @Test
    fun `TC-206 204 with an empty body is not a confirmed batch`() = contractAnswerKeepsQueue(204, "")
}

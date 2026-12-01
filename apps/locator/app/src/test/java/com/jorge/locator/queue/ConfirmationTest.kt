package com.jorge.locator.queue

import com.jorge.locator.location.T0
import org.junit.Assert.assertEquals
import org.junit.Test

class ConfirmationTest : QueueTestBase() {
    /** Makes the first attempt fail the way [mode] says: an HTTP status, a cut connection or a refused one. */
    private fun QueueHarness.failFirst(mode: String) {
        when (mode) {
            "refused" -> address.url = refusedAddress()
            "cut" -> responses.answer(cut)
            else -> responses.answer(status(mode.toInt()))
        }
    }

    private fun keepsElements(mode: String) = queueTest {
        failFirst(mode)

        enqueue(R1)

        assertEquals(Pair(2, null), Pair(count(), queue.lastConfirmedMs()))
    }

    private fun retryResendsSame(mode: String) = queueTest {
        failFirst(mode)
        enqueue(R1)
        val first = requests.firstOrNull()
        address.url = server.url("/")

        at(T0 + 30_000L)

        val retry = requests.lastOrNull()
        assertEquals(
            listOf(
                if (mode == "refused") 1 else 2,
                json("[$R1_FIX_JSON]"),
                json("[$R1_SAMPLE_JSON]"),
                (first ?: retry)?.ids,
            ),
            listOf(requests.size, retry?.fixes?.withoutIds(), retry?.samples?.withoutIds(), retry?.ids),
        )
    }

    @Test
    fun `TC-081 503 keeps the elements and no confirmed batch`() = keepsElements("503")

    @Test
    fun `TC-081 401 keeps the elements and no confirmed batch`() = keepsElements("401")

    @Test
    fun `TC-081 500 keeps the elements and no confirmed batch`() = keepsElements("500")

    @Test
    fun `TC-081 404 keeps the elements and no confirmed batch`() = keepsElements("404")

    @Test
    fun `TC-081 cut connection keeps the elements and no confirmed batch`() = keepsElements("cut")

    @Test
    fun `TC-081 refused connection keeps the elements and no confirmed batch`() = keepsElements("refused")

    @Test
    fun `TC-081 503 retry resends the same ids and values`() = retryResendsSame("503")

    @Test
    fun `TC-081 401 retry resends the same ids and values`() = retryResendsSame("401")

    @Test
    fun `TC-081 500 retry resends the same ids and values`() = retryResendsSame("500")

    @Test
    fun `TC-081 404 retry resends the same ids and values`() = retryResendsSame("404")

    @Test
    fun `TC-081 cut connection retry resends the same ids and values`() = retryResendsSame("cut")

    @Test
    fun `TC-081 refused connection retry sends the report`() = retryResendsSame("refused")

    @Test
    fun `TC-082 lost confirmation resends identical items and then confirms`() = queueTest {
        responses.answer(cut)
        enqueue(R1)

        at(T0 + 30_000L)

        assertEquals(
            Triple(listOf(json("[$R1_FIX_JSON]"), json("[$R1_FIX_JSON]")), 0, 1_000_000_030_000L),
            Triple(requests.map { it.fixes.withoutIds() }, count(), queue.lastConfirmedMs()),
        )
    }

    @Test
    fun `TC-082 resent body carries the same ids`() = queueTest {
        responses.answer(cut)
        enqueue(R1)

        at(T0 + 30_000L)

        assertEquals(
            listOf(1, 2),
            listOf(requests.map { Pair(it.fixes, it.samples) }.distinct().size, requests.size),
        )
    }

    @Test
    fun `TC-083 rejected batch is deleted without a confirmed batch`() = queueTest {
        responses.answer(status(400, "invalid batch: fixes[0].lat"))

        enqueue(R1)

        assertEquals(Triple(1, 0, null), Triple(requests.size, count(), queue.lastConfirmedMs()))
    }

    @Test
    fun `TC-083 rejected batch is never sent again`() = queueTest {
        responses.answer(status(400, "invalid batch: fixes[0].lat"))
        enqueue(R1)
        at(T0 + 1_800_000L)
        loseNetwork()
        networkComesBack()

        enqueue(R2)

        assertEquals(
            listOf(Pair(json("[]"), json("[$R2_SAMPLE_JSON]"))),
            requests.drop(1).map { Pair(it.fixes.withoutIds(), it.samples.withoutIds()) },
        )
    }

    @Test
    fun `TC-084 a rejected batch does not affect the rest of the queue`() = queueTest {
        loseNetwork()
        val ts = (0 until 600).map { T0 - 600_000L + 1_000L * it }
        enqueue(*ts.map { report(ts = it) }.toTypedArray())
        responses.answer(status(400))
        networkComesBack()

        enqueue(R2)

        val rejected = requests.firstOrNull()?.ids.orEmpty().toSet()
        assertEquals(
            Triple(emptySet<String>(), ts.subList(500, 600), 0),
            Triple(
                requests.drop(1).flatMap { it.ids }.filter { it in rejected }.toSet(),
                requests.getOrNull(1)?.fixTs,
                count(),
            ),
        )
    }

    @Test
    fun `TC-085 last confirmed batch persists and failures do not change it`() = queueTest {
        at(T0 + 5_000L)
        enqueue(R1)
        val seen = mutableListOf(queue.lastConfirmedMs())
        reopen()
        seen += queue.lastConfirmedMs()
        responses.answer(status(503), status(400), cut)
        at(T0 + 60_000L)
        enqueue(R2)
        seen += queue.lastConfirmedMs()
        at(T0 + 90_000L)
        seen += queue.lastConfirmedMs()
        enqueue(R3)
        seen += queue.lastConfirmedMs()

        assertEquals(
            Pair(List(5) { 1_000_000_005_000L }, 4),
            Pair(seen.toList(), requests.size),
        )
    }
}

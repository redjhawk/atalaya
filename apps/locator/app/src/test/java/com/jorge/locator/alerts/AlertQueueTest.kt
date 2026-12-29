package com.jorge.locator.alerts

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/** Alerts never overlap and go in `at` order, each with the list stored when it starts (FR-ANTIALERT-039, 044). */
class AlertQueueTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    @After
    fun stop() = rigs.forEach { it.close() }

    @Test
    fun `TC-053 events arriving during an alert are alerted after it, in order, with the list of their start`() {
        val d = AlertsRig(tmp.newFolder()).also { rigs += it }
        val started = CountDownLatch(1)
        val gate = CountDownLatch(1)
        d.dialer.beforeDial = { number ->
            if (number == NUM_A.number && started.count > 0) {
                started.countDown()
                gate.await(5, TimeUnit.SECONDS)
            }
        }
        val renewedAt = ACT_AT + 300_000
        val deactivatedAt = ACT_AT + 600_000
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)), numbers = listOf(NUM_A)))
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT), ev("RENEWED", renewedAt)), numbers = listOf(NUM_C)))
        d.answer(
            queryJson(
                pending = listOf(ev("ACTIVATED", ACT_AT), ev("RENEWED", renewedAt), ev("DEACTIVATED", deactivatedAt)),
                numbers = listOf(NUM_C),
                activation = null,
                active = false,
                endsAt = null,
            ),
        )

        val first = thread { kotlinx.coroutines.runBlocking { d.engine.reload() } }
        check(started.await(5, TimeUnit.SECONDS)) { "the first round did not dial" }
        val later = thread {
            kotlinx.coroutines.runBlocking {
                d.engine.reload()
                d.engine.reload()
            }
        }
        // Lets the two queries reach the server while the first round is held, when the engine takes them meanwhile.
        runCatching { waitFor { d.api.queries.size == 3 } }
        gate.countDown()
        first.join(5_000)
        later.join(5_000)
        kotlinx.coroutines.runBlocking { d.engine.awaitIdle() }
        val rounds = d.timeline.filter { it.startsWith("sms") || it.startsWith("dial") || it == "hangup" }

        assertEquals(
            listOf(
                listOf("sms ${NUM_A.number}", "dial ${NUM_A.number}", "hangup"),
                listOf("sms ${NUM_C.number}", "dial ${NUM_C.number}", "hangup"),
                listOf("sms ${NUM_C.number}", "dial ${NUM_C.number}", "hangup"),
            ).flatten() to listOf("ACTIVADO", "RENOVADO", "DESACTIVADO"),
            rounds to d.sms.words,
        )
    }
}

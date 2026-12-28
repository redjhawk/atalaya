package com.jorge.locator.alerts

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * The end alert of the device (FR-ANTIALERT-042, 043, 052). The stored activation 7 ends at [ENDS_AT], which is
 * 00:18 of 15 November 2023 in Europe/Madrid.
 */
class AlertEndTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    @After
    fun stop() = rigs.forEach { it.close() }

    private val endText = "Atalaya: modo antirrobo TERMINADO en Móvil de ejemplo a las 00:18 (1 hora sin renovar)"

    /** A device that knows activation 7 ending at [ENDS_AT], numbers [NUM_A]; [online] false makes every request fail. */
    private fun device(online: Boolean): AlertsRig {
        val d = AlertsRig(tmp.newFolder()).also { rigs += it }
        d.answer(queryJson(numbers = listOf(NUM_A)))
        d.reload()
        if (!online) d.api.postDefault = { status(503, "database unavailable\n") }
        return d
    }

    @Test
    fun `TC-065 the end alarm is armed at the stored end`() {
        val d = device(online = true)

        assertEquals(ENDS_AT, d.alarm.arms.lastOrNull())
    }

    @Test
    fun `TC-065 one millisecond before the end nothing is sent`() {
        val d = device(online = false)
        d.clock.nowMs = ENDS_AT - 1

        d.endDue()

        assertEquals(0 to 0, d.sms.sent.size to d.dialer.dials.size)
    }

    @Test
    fun `TC-065 at the end without network the stored numbers get the TERMINADO SMS, then the call`() {
        val d = device(online = false)
        d.clock.nowMs = ENDS_AT

        d.endDue()

        assertEquals(
            listOf("sms ${NUM_A.number}", "dial ${NUM_A.number}") to listOf(endText),
            d.timeline.filter { it.startsWith("sms") || it.startsWith("dial") } to d.sms.sent.map { it.second.lines().first() },
        )
    }

    @Test
    fun `TC-065 at the end with network the EXPIRED results are posted with the end as at`() {
        val d = device(online = true)
        d.clock.nowMs = ENDS_AT

        d.endDue()

        assertEquals(
            listOf("EXPIRED $ENDS_AT 7", "EXPIRED $ENDS_AT 7"),
            d.api.posts.map { "${it.type} ${it.at} ${it.activationId}" },
        )
    }

    @Test
    fun `TC-065 the activation is marked closed and a restart after the end does not alert again`() {
        val d = device(online = false)
        d.clock.nowMs = ENDS_AT
        d.endDue()
        d.restart()
        d.clock.nowMs = ENDS_AT + 60_000

        d.started()
        d.endDue()

        assertEquals(
            StoredActivation(7, ENDS_AT, true) to 1,
            d.store.load().activation to d.sms.sent.size,
        )
    }

    @Test
    fun `TC-066 when the server lists the EXPIRED the stored results are posted and nothing is sent again`() {
        val d = device(online = false)
        d.clock.nowMs = ENDS_AT
        d.endDue()
        d.api.postDefault = { json(RESULT_RESPONSE) }
        d.answer(
            queryJson(
                pending = listOf(ev("EXPIRED", ENDS_AT)),
                numbers = listOf(NUM_A),
                activation = null,
                active = false,
                endsAt = null,
            ),
        )

        d.reload()

        assertEquals(
            listOf("call +34600000000", "sms +34600000000") to 1,
            d.api.stored.filter { it.type == "EXPIRED" }.flatMap { it.labels }.sorted() to d.sms.sent.size,
        )
    }

    @Test
    fun `TC-066 a 404 before the server registers the EXPIRED keeps the results for the next query`() {
        val d = device(online = true)
        d.api.postDefault = { status(404, "event not found\n") }
        d.clock.nowMs = ENDS_AT
        d.endDue()
        d.api.postDefault = { json(RESULT_RESPONSE) }
        d.answer(
            queryJson(
                pending = listOf(ev("EXPIRED", ENDS_AT)),
                numbers = listOf(NUM_A),
                activation = null,
                active = false,
                endsAt = null,
            ),
        )

        d.reload()

        assertEquals(
            listOf("call +34600000000", "sms +34600000000"),
            d.api.stored.flatMap { it.labels }.sorted(),
        )
    }

    private val renewedAt = ENDS_AT - 60_000
    private val renewedEnd = renewedAt + HOUR_MS

    @Test
    fun `TC-067 a renewal the device did not know discards the local end results and is alerted`() {
        val d = device(online = false)
        d.clock.nowMs = ENDS_AT
        d.endDue()
        d.api.postDefault = { json(RESULT_RESPONSE) }
        d.answer(queryJson(pending = listOf(ev("RENEWED", renewedAt)), numbers = listOf(NUM_A), endsAt = renewedEnd))

        d.reload()

        assertEquals(
            listOf<Any?>(setOf("RENEWED"), listOf("TERMINADO", "RENOVADO"), StoredActivation(7, renewedEnd, false)),
            listOf(d.api.stored.map { it.type }.toSet(), d.sms.words, d.store.load().activation),
        )
    }

    @Test
    fun `TC-067 a deactivation the device did not know discards the local end results and is alerted`() {
        val d = device(online = false)
        d.clock.nowMs = ENDS_AT
        d.endDue()
        d.api.postDefault = { json(RESULT_RESPONSE) }
        d.answer(
            queryJson(
                pending = listOf(ev("DEACTIVATED", renewedAt)),
                numbers = listOf(NUM_A),
                activation = null,
                active = false,
                endsAt = null,
            ),
        )

        d.reload()

        assertEquals(
            listOf<Any?>(setOf("DEACTIVATED"), listOf("TERMINADO", "DESACTIVADO"), null),
            listOf(d.api.stored.map { it.type }.toSet(), d.sms.words, d.store.load().activation),
        )
    }
}

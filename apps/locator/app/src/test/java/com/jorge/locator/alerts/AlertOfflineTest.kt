package com.jorge.locator.alerts

import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.SocketPolicy
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Only the latest new event is alerted; nothing is sent for a closed activation; results wait offline. */
class AlertOfflineTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    private fun device(): AlertsRig = AlertsRig(tmp.newFolder()).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    private val renewedLater = REN_AT + 300_000

    /** ACTIVATED alerted online, then two renewals while offline arrive together. */
    private fun twoRenewals(d: AlertsRig, numbers: List<AlertNumber> = listOf(NUM_A, NUM_B)) {
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)), numbers = numbers))
        d.reload()
        d.answer(
            queryJson(
                pending = listOf(ev("ACTIVATED", ACT_AT), ev("RENEWED", REN_AT), ev("RENEWED", renewedLater)),
                numbers = numbers,
                endsAt = renewedLater + HOUR_MS,
            ),
        )
        d.reload()
    }

    @Test
    fun `TC-054 only the later of two new renewals is alerted`() {
        val d = device()

        twoRenewals(d)

        assertEquals(
            listOf("ACTIVADO", "ACTIVADO", "RENOVADO", "RENOVADO") to 4,
            d.sms.words to d.dialer.dials.size,
        )
    }

    @Test
    fun `TC-054 the earlier renewal is posted not_sent_offline for every number`() {
        val d = device()

        twoRenewals(d)

        fun offline(n: AlertNumber) =
            mapOf("name" to tree("\"${n.name}\""), "number" to tree("\"${n.number}\""), "sms" to OFFLINE, "call" to OFFLINE)

        assertEquals(
            mapOf(NUM_A.number to offline(NUM_A), NUM_B.number to offline(NUM_B)),
            d.api.merged("RENEWED", REN_AT),
        )
    }

    @Test
    fun `TC-079 the older event produces the contract's offline example`() {
        val d = device()

        twoRenewals(d, listOf(NUM_A))

        assertEquals(
            tree(
                """{ "name": "Ejemplo A", "number": "+34600000000",
                     "sms":  { "status": "not_sent_offline", "at": null, "reason": null },
                     "call": { "status": "not_sent_offline", "at": null, "reason": null } }""",
            ),
            kotlinx.serialization.json.JsonObject(d.api.merged("RENEWED", 1700000300000).getValue("+34600000000")),
        )
    }

    private fun closedTogether(d: AlertsRig, end: String) {
        val endAt = if (end == "EXPIRED") ACT_AT + HOUR_MS else ACT_AT + 600_000
        d.answer(
            queryJson(
                pending = listOf(ev("ACTIVATED", ACT_AT), ev(end, endAt)),
                activation = null,
                active = false,
                endsAt = null,
            ),
        )
        d.reload()
    }

    @Test
    fun `TC-055 ACTIVATED and DEACTIVATED new together send nothing`() {
        val d = device()

        closedTogether(d, "DEACTIVATED")

        assertEquals(0 to 0, d.sms.sent.size to d.dialer.dials.size)
    }

    @Test
    fun `TC-055 ACTIVATED and EXPIRED new together send nothing`() {
        val d = device()

        closedTogether(d, "EXPIRED")

        assertEquals(0 to 0, d.sms.sent.size to d.dialer.dials.size)
    }

    @Test
    fun `TC-055 both events of a closed activation are posted entirely not_sent_offline`() {
        val d = device()

        closedTogether(d, "DEACTIVATED")
        val statuses = listOf(d.api.merged("ACTIVATED", ACT_AT), d.api.merged("DEACTIVATED", ACT_AT + 600_000))
            .map { event -> event.mapValues { (_, r) -> listOf(r["sms"], r["call"]) } }

        assertEquals(
            List(2) { mapOf(NUM_A.number to listOf(OFFLINE, OFFLINE), NUM_B.number to listOf(OFFLINE, OFFLINE)) },
            statuses,
        )
    }

    @Test
    fun `TC-055 a DEACTIVATED alone after an alerted ACTIVATED is alerted normally`() {
        val d = device()
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))
        d.reload()
        d.answer(
            queryJson(
                pending = listOf(ev("ACTIVATED", ACT_AT), ev("DEACTIVATED", ACT_AT + 600_000)),
                activation = null,
                active = false,
                endsAt = null,
            ),
        )

        d.reload()

        assertEquals(listOf("ACTIVADO", "ACTIVADO", "DESACTIVADO", "DESACTIVADO"), d.sms.words)
    }

    @Test
    fun `TC-064 results kept while the server is down are sent once after a restart`() {
        val d = device()
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))
        var down = 0
        d.api.postDefault = {
            down++
            if (down % 2 == 0) status(500) else MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AFTER_REQUEST)
        }
        d.reload()
        d.restart()
        d.api.postDefault = { json(RESULT_RESPONSE) }
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))

        d.started()
        d.reload()
        val stored = d.api.stored.flatMap { it.labels }.sorted()

        assertEquals(
            listOf("call +33600000000", "call +34600000000", "sms +33600000000", "sms +34600000000") to 2,
            stored to d.sms.sent.size,
        )
    }

    /** One number, so one SMS and one call result; [answers] answer the first posts in order. */
    private fun twoResults(vararg answers: MockResponse): AlertsRig {
        val d = device()
        answers.forEach { d.api.postAnswers += it }
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)), numbers = listOf(NUM_A)))
        d.reload()
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)), numbers = listOf(NUM_A)))
        d.reload()
        d.answer(queryJson(pending = emptyList(), numbers = listOf(NUM_A)))
        d.reload()
        return d
    }

    private fun AlertsRig.postLog(): List<String> = api.posts.flatMap { p -> p.labels.map { "$it ${p.code}" } }

    @Test
    fun `TC-064 a 200 removes the result, a 400 drops it, a 503 keeps it for later`() {
        val d = twoResults(status(400, "invalid result: example\n"), status(503, "database unavailable\n"))

        assertEquals(
            listOf("sms +34600000000 400", "call +34600000000 503", "call +34600000000 200"),
            d.postLog(),
        )
    }

    @Test
    fun `TC-064 a 401 keeps the result for later`() {
        val d = twoResults(json(RESULT_RESPONSE), status(401, "unauthorized\n"))

        assertEquals(
            listOf("sms +34600000000 200", "call +34600000000 401", "call +34600000000 200"),
            d.postLog(),
        )
    }
}

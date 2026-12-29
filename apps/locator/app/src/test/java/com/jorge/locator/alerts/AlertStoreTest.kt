package com.jorge.locator.alerts

import okhttp3.mockwebserver.SocketPolicy
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The stored list, restarts and no repeats (FR-ANTIALERT-036..038), with the contract's examples of route 1. */
class AlertStoreTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    private fun device(): AlertsRig = AlertsRig(tmp.newFolder()).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    private val contractExample =
        """{ "device_name": "Móvil de ejemplo", "activation_id": 7, "active": true, "ends_at": 1700003900000,
          "numbers": [ { "name": "Ejemplo A", "number": "+34600000000" },
                       { "name": "Ejemplo B", "number": "+33600000000" } ],
          "pending": [ { "activation_id": 7, "type": "ACTIVATED", "at": 1700000000000 } ] }"""

    private val stateOfExample = AlertState(
        deviceName = "Móvil de ejemplo",
        activation = StoredActivation(7, 1700003900000, false),
        numbers = listOf(AlertNumber("Ejemplo A", "+34600000000"), AlertNumber("Ejemplo B", "+33600000000")),
    )

    @Test
    fun `TC-051 a 200 query stores the device name, the activation and the numbers`() {
        val d = device()
        d.answer(queryJson())

        d.reload()

        assertEquals(stateOfExample, d.store.load())
    }

    @Test
    fun `TC-051 after a restart with the server down the stored numbers are alerted`() {
        val d = device()
        d.answer(queryJson())
        d.reload()
        d.server.shutdown()
        d.restart()

        d.clock.nowMs = ENDS_AT
        d.started()
        d.endDue()

        assertEquals(listOf(NUM_A.number, NUM_B.number), d.sms.numbers)
    }

    @Test
    fun `TC-051 a 500 query leaves the stored data untouched`() {
        val d = device()
        d.answer(queryJson())
        d.reload()
        d.api.queryAnswers += status(500)

        val ok = d.reload()

        assertEquals(false to stateOfExample, ok to d.store.load())
    }

    @Test
    fun `TC-051 a malformed body leaves the stored data untouched`() {
        val d = device()
        d.answer(queryJson())
        d.reload()
        d.answer("""{"device_name":"Móvil de ejemplo","activation_id":""")

        val ok = d.reload()

        assertEquals(false to stateOfExample, ok to d.store.load())
    }

    @Test
    fun `TC-052 the same event in two queries and after a restart is alerted once per number`() {
        val d = device()
        repeat(3) { d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)))) }

        d.reload()
        d.reload()
        d.restart()
        d.reload()

        assertEquals(
            listOf(NUM_A.number, NUM_B.number) to listOf(NUM_A.number, NUM_B.number),
            d.sms.numbers to d.dialer.numbers,
        )
    }

    @Test
    fun `TC-075 the query is a GET of route 1 with no body and no query string`() {
        val d = device()
        d.answer(contractExample)

        d.reload()
        val request = d.api.queries.single()

        assertEquals(
            listOf<Any?>("GET", "/anti-theft-alerts/$ALERTS_DEVICE", null, 0L),
            listOf(request.method, request.requestUrl?.encodedPath, request.requestUrl?.query, request.bodySize),
        )
    }

    @Test
    fun `TC-075 the contract example is stored with its numbers in order`() {
        val d = device()
        d.answer(contractExample)

        d.reload()

        assertEquals(stateOfExample, d.store.load())
    }

    @Test
    fun `TC-075 the pending event of the contract example is alerted`() {
        val d = device()
        d.answer(contractExample)

        d.reload()

        assertEquals(listOf("ACTIVADO", "ACTIVADO"), d.sms.words)
    }

    @Test
    fun `TC-076 the example without activation stores no activation and no numbers and alerts nothing`() {
        val d = device()
        d.answer(
            """{ "device_name": "Móvil de ejemplo", "activation_id": null, "active": false, "ends_at": null,
              "numbers": [], "pending": [], "unknown_extra": {"x": 1} }""",
        )

        val ok = d.reload()

        assertEquals(
            listOf<Any?>(true, AlertState(deviceName = "Móvil de ejemplo"), 0, 0),
            listOf(ok, d.store.load(), d.sms.sent.size, d.dialer.dials.size),
        )
    }

    @Test
    fun `TC-077 each failing answer keeps the stored data, alerts nothing and counts as failed`() {
        val failures = listOf(
            status(401, "unauthorized\n"),
            status(503, "database unavailable\n"),
            status(404),
            json("not json"),
            json(
                """{"device_name":"Móvil de ejemplo","activation_id":7,"active":true,"ends_at":1700003900000,""" +
                    """"pending":[${ev("RENEWED", REN_AT)}]}""",
            ),
            okhttp3.mockwebserver.MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AT_START),
        )
        val outcomes = failures.map { failure ->
            val d = device()
            d.answer(queryJson())
            d.reload()
            d.api.queryAnswers += failure
            val ok = d.reload()
            listOf(ok, d.store.load(), d.sms.sent.size)
        }

        assertEquals(List(failures.size) { listOf(false, stateOfExample, 0) }, outcomes)
    }
}

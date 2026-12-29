package com.jorge.locator.alerts

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Long SMS and missing permissions or radio (FR-ANTIALERT-047, 055). */
class AlertSmsTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    private fun device(): AlertsRig = AlertsRig(tmp.newFolder()).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    private val longName = "Móvil de ejemplo con un nombre de dispositivo largo para que el texto no quepa en un SMS"

    private fun alert(d: AlertsRig, numbers: List<AlertNumber> = listOf(NUM_A, NUM_B), name: String = DEVICE_NAME) {
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)), numbers = numbers, name = name))
        d.reload()
    }

    private fun AlertsRig.posted(key: String): Map<String, kotlinx.serialization.json.JsonElement?> =
        api.merged("ACTIVATED", ACT_AT).mapValues { it.value[key] }

    @Test
    fun `TC-059 a text longer than one SMS is handed whole to the sender`() {
        val d = device()

        alert(d, listOf(NUM_A), longName)
        val text = d.sms.sent.single().second

        assertEquals(true to true, (text.length > 160) to text.startsWith("Atalaya: modo antirrobo ACTIVADO en $longName, "))
    }

    @Test
    fun `TC-059 a long text with every part accepted is sent`() {
        val d = device()
        val c0 = d.clock.nowMs

        alert(d, listOf(NUM_A), longName)

        assertEquals(mapOf(NUM_A.number to st("sent", c0, null)), d.posted("sms"))
    }

    @Test
    fun `TC-059 a long text with one part failing is failed with a reason`() {
        val d = device()
        d.sms.script[NUM_A.number] = { SendOutcome.Failed(Reason.ERROR) }
        val c0 = d.clock.nowMs

        alert(d, listOf(NUM_A), longName)

        assertEquals(mapOf(NUM_A.number to st("failed", c0, "error")), d.posted("sms"))
    }

    @Test
    fun `TC-068 without SMS permission every SMS fails no_permission and the calls are still made`() {
        val d = device()
        d.sms.throwSecurity = true
        val c0 = d.clock.nowMs

        alert(d)

        assertEquals(
            mapOf(NUM_A.number to st("failed", c0, "no_permission"), NUM_B.number to st("failed", c0, "no_permission")) to
                listOf(NUM_A.number, NUM_B.number),
            d.posted("sms") to d.dialer.numbers,
        )
    }

    @Test
    fun `TC-068 without call permission every call fails no_permission and the SMS are still sent`() {
        val d = device()
        d.dialer.throwSecurity = true
        val c0 = d.clock.nowMs

        alert(d)

        assertEquals(
            mapOf(NUM_A.number to st("failed", c0, "no_permission"), NUM_B.number to st("failed", c0, "no_permission")) to
                mapOf(NUM_A.number to st("sent", c0, null), NUM_B.number to st("sent", c0, null)),
            d.posted("call") to d.posted("sms"),
        )
    }

    @Test
    fun `TC-068 without the hang-up capability the call is done, left up, and the engine keeps working`() {
        val d = device()
        d.dialer.hangUpThrows = true
        val c0 = d.clock.nowMs

        alert(d, listOf(NUM_A))
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT), ev("RENEWED", REN_AT)), numbers = listOf(NUM_A)))
        val ok = d.reload()

        assertEquals(
            listOf<Any?>(st("done", c0, null), true, listOf("ACTIVADO", "RENOVADO")),
            listOf(d.posted("call")[NUM_A.number], ok, d.sms.words),
        )
    }

    @Test
    fun `TC-068 the failure kinds map to radio_off, no_service and error`() {
        val d = device()
        d.sms.script[NUM_A.number] = { SendOutcome.Failed(Reason.RADIO_OFF) }
        d.sms.script[NUM_B.number] = { SendOutcome.Failed(Reason.NO_SERVICE) }
        d.sms.script[NUM_C.number] = { SendOutcome.Failed(Reason.ERROR) }
        val c0 = d.clock.nowMs

        alert(d, listOf(NUM_A, NUM_B, NUM_C))

        assertEquals(
            mapOf(
                NUM_A.number to st("failed", c0, "radio_off"),
                NUM_B.number to st("failed", c0, "no_service"),
                NUM_C.number to st("failed", c0, "error"),
            ),
            d.posted("sms"),
        )
    }
}

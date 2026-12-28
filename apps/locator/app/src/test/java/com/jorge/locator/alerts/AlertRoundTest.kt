package com.jorge.locator.alerts

import com.jorge.locator.calls.CallDirection
import com.jorge.locator.calls.CallMode
import com.jorge.locator.calls.CallPolicy
import com.jorge.locator.calls.CallVerdict
import com.jorge.locator.calls.CallsRig
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** One alert round: SMS then calls, 30 s each, results posted at once (FR-ANTIALERT-044, 046, 048..051). */
class AlertRoundTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    private fun device(): AlertsRig = AlertsRig(tmp.newFolder()).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    private val abc = listOf(NUM_A, NUM_B, NUM_C)

    private fun alertActivated(d: AlertsRig, numbers: List<AlertNumber> = abc) {
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)), numbers = numbers))
        d.reload()
    }

    @Test
    fun `TC-056 every SMS goes out before the first call, both in list order`() {
        val d = device()

        alertActivated(d)

        assertEquals(
            listOf(NUM_A, NUM_B, NUM_C).map { "sms ${it.number}" } + listOf(NUM_A, NUM_B, NUM_C).map { "dial ${it.number}" },
            d.timeline.filter { it.startsWith("sms") || it.startsWith("dial") },
        )
    }

    @Test
    fun `TC-058 the SMS carries the last fix the device has, without asking for a new one`() {
        val d = device()
        d.fix = com.jorge.locator.location.Fix(40.0, -3.0, 12.4, ACT_AT - 60_000, "fused")

        alertActivated(d, listOf(NUM_A))

        assertEquals(
            "https://www.openstreetmap.org/?mlat=40.00000&mlon=-3.00000#map=17/40.00000/-3.00000",
            d.sms.sent.single().second.lines().last().substringAfter(": "),
        )
    }

    @Test
    fun `TC-060 each call is hung up 30 000 ms after dialing started and the next one starts after it`() {
        val d = device()
        val c0 = d.clock.nowMs

        alertActivated(d, listOf(NUM_A, NUM_B))

        assertEquals(
            listOf(NUM_A.number to c0, NUM_B.number to c0 + 30_000) to listOf(c0 + 30_000, c0 + 60_000),
            d.dialer.dials.toList() to d.dialer.hangUps.toList(),
        )
    }

    @Test
    fun `TC-060 the hang-up waits for exactly the dialing start plus 30 000 ms, not 29 999`() {
        val d = device()
        d.dialer.script[NUM_A.number] = { DialOutcome.Dialing(1_700_000_002_000) }

        alertActivated(d, listOf(NUM_A))

        assertEquals(listOf(1_700_000_032_000L), d.pause.targets.toList())
    }

    @Test
    fun `TC-061 a call that cannot be placed fails no_service and the round goes on`() {
        val d = device()
        d.dialer.script[NUM_B.number] = { DialOutcome.Failed(Reason.NO_SERVICE) }
        val c0 = d.clock.nowMs

        alertActivated(d)
        val calls = d.api.merged("ACTIVATED", ACT_AT).mapValues { it.value["call"] }

        assertEquals(
            mapOf(
                NUM_A.number to st("done", c0, null),
                NUM_B.number to st("failed", c0 + 30_000, "no_service"),
                NUM_C.number to st("done", c0 + 30_000, null),
            ),
            calls,
        )
    }

    @Test
    fun `TC-062 the call policy lets the alert calls through and still screens other calls`() {
        val d = device()
        val calls = CallsRig(tmp.newFolder(), CallPolicy(CallMode.EXPLICIT_LIST, emptyList(), "ES"))
        d.guard = object : AlertCallGuard {
            override fun allow(number: String) = calls.screener.allowAlertCall(number)

            override fun clear() = calls.screener.clearAlertCall()
        }
        val seen = mutableListOf<CallVerdict>()
        d.dialer.beforeDial = { number ->
            seen += calls.screener.decide(CallDirection.OUTGOING, number)
            seen += calls.screener.decide(CallDirection.OUTGOING, NUM_C.number)
            seen += calls.screener.decide(CallDirection.INCOMING, number)
        }

        alertActivated(d, listOf(NUM_A, NUM_B))
        val after = calls.screener.decide(CallDirection.OUTGOING, NUM_A.number)

        assertEquals(
            List(2) { listOf(CallVerdict.ALLOW, CallVerdict.BLOCK, CallVerdict.BLOCK) }.flatten() + CallVerdict.BLOCK,
            seen + after,
        )
    }

    /** Unit tests run from the app module directory. */
    private val callsSources: File =
        listOf(File("src/main/java/com/jorge/locator/calls"), File("apps/locator/app/src/main/java/com/jorge/locator/calls"))
            .first { it.isDirectory }

    @Test
    fun `TC-062 the call screening uses none of the new permissions`() {
        val words = listOf("SEND_SMS", "CALL_PHONE", "ANSWER_PHONE_CALLS", "SmsManager", "TelecomManager", "placeCall", "endCall")
        val found = callsSources.walk().filter { it.extension == "kt" }.flatMap { file ->
            val text = file.readText()
            words.filter { it in text }.map { "${file.name}: $it" }
        }.toList()

        assertEquals(emptyList<String>(), found)
    }

    @Test
    fun `TC-063 each result is posted as soon as it is obtained`() {
        val d = device()

        alertActivated(d, listOf(NUM_A, NUM_B))
        val order = d.timeline.filter { it.startsWith("sms") || it.startsWith("dial") || it.startsWith("post") }

        assertEquals(
            listOf(
                "sms ${NUM_A.number}",
                "post sms ${NUM_A.number}",
                "sms ${NUM_B.number}",
                "post sms ${NUM_B.number}",
                "dial ${NUM_A.number}",
                "post call ${NUM_A.number}",
                "dial ${NUM_B.number}",
                "post call ${NUM_B.number}",
            ),
            order,
        )
    }

    @Test
    fun `TC-063 each posted result names the event and the recipient`() {
        val d = device()

        alertActivated(d, listOf(NUM_A))
        val shapes = d.api.posts.map { p ->
            listOf(p.activationId, p.type, p.at, p.results.map { it.getValue("name").toString() + it.getValue("number") })
        }

        assertEquals(
            List(2) { listOf(7L, "ACTIVATED", ACT_AT, listOf("\"Ejemplo A\"\"+34600000000\"")) },
            shapes,
        )
    }
}

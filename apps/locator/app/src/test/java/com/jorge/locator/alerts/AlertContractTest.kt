package com.jorge.locator.alerts

import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.SocketPolicy
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Route 2 as the locator produces and reads it (`docs/specifications/anti-theft-alerts/contract.md`). */
class AlertContractTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    private fun device(): AlertsRig = AlertsRig(tmp.newFolder()).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    /** The contract's request example: A's SMS sent at 4000, B's SMS failed at 5000, B's call from 6000. */
    private fun contractRound(): AlertsRig {
        val d = device()
        d.sms.script[NUM_A.number] = { SendOutcome.Sent(1_700_000_004_000) }
        d.sms.script[NUM_B.number] = {
            d.clock.nowMs = 1_700_000_005_000
            SendOutcome.Failed(Reason.NO_SERVICE)
        }
        d.dialer.script[NUM_A.number] = {
            d.clock.nowMs = 1_700_000_005_500
            DialOutcome.Failed(Reason.ERROR)
        }
        d.dialer.script[NUM_B.number] = { DialOutcome.Dialing(1_700_000_006_000) }
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))
        d.reload()
        return d
    }

    private fun body(results: String) = tree("""{"activation_id":7,"type":"ACTIVATED","at":1700000000000,"results":[$results]}""")

    @Test
    fun `TC-078 the posted bodies are the contract's request example, one status at a time`() {
        val d = contractRound()

        assertEquals(
            listOf(
                body("""{"name":"Ejemplo A","number":"+34600000000","sms":{"status":"sent","at":1700000004000,"reason":null}}"""),
                body(
                    """{"name":"Ejemplo B","number":"+33600000000",""" +
                        """"sms":{"status":"failed","at":1700000005000,"reason":"no_service"}}""",
                ),
                body("""{"name":"Ejemplo A","number":"+34600000000","call":{"status":"failed","at":1700000005500,"reason":"error"}}"""),
                body("""{"name":"Ejemplo B","number":"+33600000000","call":{"status":"done","at":1700000006000,"reason":null}}"""),
            ),
            d.api.posts.map { tree(it.body) },
        )
    }

    @Test
    fun `TC-078 merged per number, B equals the contract's element`() {
        val d = contractRound()

        assertEquals(
            tree(
                """{ "name": "Ejemplo B", "number": "+33600000000",
                     "sms":  { "status": "failed", "at": 1700000005000, "reason": "no_service" },
                     "call": { "status": "done", "at": 1700000006000, "reason": null } }""",
            ),
            JsonObject(d.api.merged("ACTIVATED", ACT_AT).getValue(NUM_B.number)),
        )
    }

    @Test
    fun `TC-078 each post is JSON under 64 KiB with at most 20 results and no repeated number`() {
        val d = contractRound()
        val checks = d.api.postRequests.map { r ->
            listOf(r.getHeader("Content-Type")?.substringBefore(';')?.trim(), r.bodySize in 1..65_536)
        }
        val sizes = d.api.posts.map { p -> p.results.size in 1..20 && p.results.map { it["number"] }.toSet().size == p.results.size }

        assertEquals(
            List(4) { listOf<Any?>("application/json", true) } to List(4) { true },
            checks to sizes,
        )
    }

    /** Every status object posted, as `key` to the object. */
    private fun AlertsRig.statuses(): List<Pair<String, JsonObject>> =
        api.posts.flatMap { p -> p.results.flatMap { r -> listOf("sms", "call").mapNotNull { k -> (r[k] as? JsonObject)?.let { k to it } } } }

    private val reasons = setOf("no_service", "radio_off", "no_permission", "error")

    private fun valid(key: String, obj: JsonObject): Boolean {
        if (obj.keys != setOf("status", "at", "reason")) return false
        val status = obj.getValue("status").jsonPrimitive.content
        val at = obj.getValue("at")
        val reason = obj.getValue("reason")
        val atInt = (at as? kotlinx.serialization.json.JsonPrimitive)?.takeIf { !it.isString }?.longOrNull
        return when (status) {
            "sent" -> key == "sms" && atInt != null && atInt >= 0 && reason == JsonNull
            "done" -> key == "call" && atInt != null && atInt >= 0 && reason == JsonNull
            "failed" -> atInt != null && atInt >= 0 && reason !is JsonNull && reason.jsonPrimitive.content in reasons
            "not_sent_offline" -> at == JsonNull && reason == JsonNull
            else -> false
        }
    }

    @Test
    fun `TC-080 every status the locator produces is a valid combination of the contract's table`() {
        val produced = mutableListOf<Pair<String, JsonObject>>()
        listOf<(AlertsRig) -> Unit>(
            {},
            { it.sms.throwSecurity = true },
            { it.dialer.throwSecurity = true },
            { it.dialer.hangUpThrows = true },
            {
                it.sms.script[NUM_A.number] = { SendOutcome.Failed(Reason.RADIO_OFF) }
                it.sms.script[NUM_B.number] = { SendOutcome.Failed(Reason.NO_SERVICE) }
                it.dialer.script[NUM_A.number] = { DialOutcome.Failed(Reason.ERROR) }
                it.dialer.script[NUM_B.number] = { DialOutcome.Failed(Reason.RADIO_OFF) }
            },
        ).forEach { setup ->
            val d = device()
            setup(d)
            d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))
            d.reload()
            d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT), ev("RENEWED", REN_AT), ev("RENEWED", REN_AT + 1))))
            d.reload()
            produced += d.statuses()
        }
        val kinds = produced.map { (k, o) -> "$k ${o.getValue("status").jsonPrimitive.content}" }.toSet()

        assertEquals(
            emptyList<Pair<String, JsonObject>>() to
                setOf("sms sent", "sms failed", "sms not_sent_offline", "call done", "call failed", "call not_sent_offline"),
            produced.filterNot { (k, o) -> valid(k, o) } to kinds,
        )
    }

    /** One number; the SMS result gets [first], the call result the default answer. */
    private fun withFirstAnswer(first: MockResponse): AlertsRig {
        val d = device()
        d.api.postAnswers += first
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT)), numbers = listOf(NUM_A)))
        d.reload()
        d.answer(queryJson(pending = emptyList(), numbers = listOf(NUM_A)))
        d.reload()
        return d
    }

    private fun AlertsRig.smsPosts(): List<Int> = api.posts.filter { "sms +34600000000" in it.labels }.map { it.code }

    @Test
    fun `TC-081 a 200 with the contract's response, extra or missing fields removes the result`() {
        val outcomes = listOf(
            json(RESULT_RESPONSE),
            json("""{"type":"ACTIVATED","at":1700000000000,"recipients":[],"extra":true}"""),
            json("{}"),
            status(200),
        ).map { withFirstAnswer(it).smsPosts() }

        assertEquals(List(4) { listOf(200) }, outcomes)
    }

    @Test
    fun `TC-081 a 404 event not found keeps the result and retries it after the next query`() {
        val d = withFirstAnswer(status(404, "event not found\n"))

        assertEquals(listOf(404, 200), d.smsPosts())
    }

    @Test
    fun `TC-081 a 400 drops the result without blocking the later ones`() {
        val d = withFirstAnswer(status(400, "invalid result: example\n"))

        assertEquals(
            listOf(400) to listOf(200),
            d.smsPosts() to d.api.posts.filter { "call +34600000000" in it.labels }.map { it.code },
        )
    }

    @Test
    fun `TC-081 401, 503, 418 and a reset connection keep the result for later`() {
        val outcomes = listOf(
            status(401, "unauthorized\n"),
            status(503, "database unavailable\n"),
            status(418),
            MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AFTER_REQUEST),
        ).map { withFirstAnswer(it).smsPosts().last() }

        assertEquals(List(4) { 200 }, outcomes)
    }

    private val sameAt = 1_700_000_000_123L

    @Test
    fun `TC-084 two events with the same type and at but other activation are two events`() {
        val d = device()
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", sameAt, 6), ev("ACTIVATED", sameAt, 7))))

        d.reload()
        val triples = d.api.posts.map { Triple(it.activationId, it.type, it.at) }.toSet()

        assertEquals(
            setOf(Triple(6L, "ACTIVATED", sameAt), Triple(7L, "ACTIVATED", sameAt)) to 2,
            triples to d.sms.sent.size,
        )
    }

    @Test
    fun `TC-084 the same triple in a repeated pending is one event`() {
        val d = device()
        repeat(2) { d.answer(queryJson(pending = listOf(ev("ACTIVATED", sameAt, 6), ev("ACTIVATED", sameAt, 7)))) }

        d.reload()
        d.reload()

        assertEquals(2, d.sms.sent.size)
    }
}

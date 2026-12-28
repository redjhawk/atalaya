package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.location.Battery
import com.jorge.locator.location.Network
import com.jorge.locator.queue.Answer
import com.jorge.locator.queue.H
import com.jorge.locator.queue.echo
import com.jorge.locator.queue.json
import com.jorge.locator.tracking.P0
import com.jorge.locator.tracking.TrackingTestBase
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.mockwebserver.MockResponse
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.concurrent.TimeUnit

/** The locator side of `docs/specifications/locator-anti-theft-tracking/contract.md`, with its example literals. */
class AntiTheftContractTest : TrackingTestBase() {
    private val rigs = mutableListOf<AntiTheftChannelRig>()

    private fun rig(): AntiTheftChannelRig = AntiTheftChannelRig(tmp.newFolder()).also { rigs += it }

    @After
    fun closeRigs() = rigs.forEach { it.close() }

    private val activeExample = AntiTheftState(true, 1_800_003_600_000L)

    /** Drains the status queries still arriving, so later counts start from zero. */
    private fun AntiTheftChannelRig.settleQueries() {
        while (api.nextQuery(300) != null) Unit
    }

    /**
     * Delivers [commands] in the pending list of a connection that drops before the acks, so they go over HTTP;
     * returns the acks as JSON, in any order.
     */
    private fun AntiTheftChannelRig.pendingOverHttp(vararg commands: String, acks: Int = 1): Set<Any?> {
        api.commands.pendingAnswers += pendingList(*commands)
        val (started, gate) = holdStatusAnswers()
        val (_, socket) = connected()
        started.await(5, TimeUnit.SECONDS)
        socket.close(1001, null)
        awaitTrue { scheduler.pending() == 1 }
        gate.countDown()
        return (1..acks).map { jsonOf(api.commands.nextAck()) }.toSet()
    }

    /** Reconnects with [commands] pending again; returns what the new connection received and the new queries. */
    private fun AntiTheftChannelRig.deliveredAgain(vararg commands: String): Pair<Any?, Int> {
        settleQueries()
        api.commands.pendingAnswers += pendingList(*commands)
        val side = accept()
        scheduler.runNext()
        val received = jsonOf(side.nextMessage())
        settleQueries()
        return received to api.statusRequests.size
    }

    @Test
    fun `TC-074 the query is a GET without body or query to the device route and its example enters the mode`() {
        val d = rig()
        d.api.statusAnswers += statusOk(ACTIVE_EXAMPLE)

        val valid = d.refreshNow()
        val query = d.api.nextQuery()

        assertEquals(
            listOf<Any?>(true, "GET", "/anti-theft-status/$DEVICE", 0L, null, activeExample, true),
            listOf(
                valid,
                query?.method,
                query?.path,
                query?.bodySize,
                query?.requestUrl?.query,
                d.antiTheft.known,
                highFrequencyAt(d.antiTheft.known, Battery(80, false), 1_800_000_000_000L),
            ),
        )
    }

    @Test
    fun `TC-075 the inactive example with a null ends_at is valid, leaves the mode and is acked ok`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        val (side, socket) = d.connected()
        d.api.nextQuery()
        val before = d.antiTheft.known
        d.api.statusAnswers += statusOk(INACTIVE_EXAMPLE)

        socket.send(notice(7))
        val ack = jsonOf(side.nextMessage())

        assertEquals(
            listOf<Any?>(activeExample, ackOf(7, "ok"), AntiTheftState(false, null), false),
            listOf(
                before,
                ack,
                d.antiTheft.known,
                highFrequencyAt(d.antiTheft.known, Battery(80, false), 1_800_000_000_000L),
            ),
        )
    }

    @Test
    fun `TC-076 every answer outside the contract is a failed query, acked error, the state unchanged`() {
        val answers = listOf(
            "no ends_at" to { statusOk("""{"active": true}""") },
            "active string" to { statusOk("""{"active": "true", "ends_at": 1800003600000}""") },
            "ends_at fraction" to { statusOk("""{"active": true, "ends_at": 1.5}""") },
            "ends_at string" to { statusOk("""{"active": true, "ends_at": "x"}""") },
            "array" to { statusOk("[]") },
            "null" to { statusOk("null") },
            "204" to { MockResponse().setResponseCode(204) },
            "503" to { MockResponse().setResponseCode(503).setBody("database unavailable\n") },
            "401" to { MockResponse().setResponseCode(401).setBody("unauthorized\n") },
        )
        val wrong = answers.mapNotNull { (name, answer) ->
            val d = rig()
            d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
            val (side, socket) = d.connected()
            d.api.nextQuery()
            val saved = d.savedBytes()
            d.api.statusAnswers += answer()

            socket.send(notice(7))
            val ok = jsonOf(side.nextMessage()) == ackOf(7, "error") &&
                d.antiTheft.known == activeExample && d.savedBytes() == saved && saved != null
            name.takeUnless { ok }
        }

        assertEquals(emptyList<String>(), wrong)
    }

    @Test
    fun `TC-076 an extra key next to valid active and ends_at is still a valid answer`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        val (side, socket) = d.connected()
        d.api.nextQuery()
        d.api.statusAnswers += statusOk("""{"active": false, "ends_at": null, "extra": 1}""")

        socket.send(notice(7))

        assertEquals(
            listOf<Any?>(ackOf(7, "ok"), AntiTheftState.NONE),
            listOf(jsonOf(side.nextMessage()), d.antiTheft.known),
        )
    }

    @Test
    fun `TC-077 the connection message of the contract is recognised by type and acked with the contract text`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        val (side, socket) = d.connected()
        d.api.nextQuery()

        socket.send("""{"id": 7, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000000000}""")
        val ack = jsonOf(side.nextMessage())
        val query = d.api.nextQuery()

        assertEquals(
            listOf<Any?>(json("""{"id": 7, "status": "ok"}"""), true, activeExample),
            listOf(ack, query != null, d.antiTheft.known),
        )
    }

    @Test
    fun `TC-077 a message of an unknown type makes no query`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        val (side, socket) = d.connected()
        d.api.nextQuery()

        socket.send(notice(11, type = "ANTI_THEFT_SOMETHING"))
        val ack = jsonOf(side.nextMessage())

        assertEquals(listOf<Any?>(ackOf(11, "error"), null), listOf(ack, d.api.nextQuery(300)))
    }

    @Test
    fun `TC-078 the HTTP list example is queried and acked by POST, each command by its type, once per id`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        val list = arrayOf(
            """{"id": 8, "type": "ANTI_THEFT_CHANGED", "status": "sent", "created_at": 1800000100000}""",
            """{"id": 9, "type": "REQUEST_LOCATION", "status": "sent", "created_at": 1800000100000}""",
        )

        val acks = d.pendingOverHttp(*list, acks = 2)
        val known = d.antiTheft.known
        d.settleQueries()
        val before = d.api.statusRequests.size
        val (again, queries) = d.deliveredAgain(list[0])

        assertEquals(
            listOf<Any?>(setOf(ackOf(8, "ok"), ackOf(9, "ok")), activeExample, ackOf(8, "ok"), before + 1),
            listOf(acks, known, again, queries),
        )
    }

    @Test
    fun `TC-079 a 409, 404 or 200 to the ack sends no other ack and no query, and the id again repeats the first ack`() {
        val outcome = listOf(409, 404, 200).map { code ->
            val d = rig()
            d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
            d.api.commands.ackAnswers += MockResponse().setResponseCode(code)
            val first = d.pendingOverHttp(notice(12))
            val extraAck = d.api.commands.ackBodies.poll(300, TimeUnit.MILLISECONDS)
            d.settleQueries()
            val before = d.api.statusRequests.size
            val (again, queries) = d.deliveredAgain(notice(12))
            listOf(first, extraAck, again, queries - before)
        }

        assertEquals(List(3) { listOf(setOf(ackOf(12, "ok")), null, ackOf(12, "ok"), 1) }, outcome)
    }

    @Test
    fun `TC-080 the batch carries the anti_theft state without since, the point as a plain fix, and is confirmed`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.deviceState.batteryState = Battery(80, false)
            d.deviceState.networkState = Network("wifi", -60)
            d.start(BOOT)
            d.at(60_000)
            val before = d.serverSamples().size
            d.activate(H)
            d.at(90_000)
            d.active(P0)
            val sample = d.serverSamples().drop(before).singleOrNull()
            val pointBatch = d.fixRequests.singleOrNull()
            listOf(
                sample?.let { d.trackingOf(it) },
                sample?.get("battery"),
                sample?.get("network"),
                pointBatch?.fixes?.singleOrNull()?.keys,
                pointBatch?.samples?.size,
                d.count(),
            )
        }

        assertEquals(
            listOf(
                json("""{"state": "anti_theft"}"""),
                json("""{"level": 80, "charging": false}"""),
                json("""{"type": "wifi", "signal": -60}"""),
                setOf("id", "lat", "lon", "acc", "ts", "prov"),
                0,
                0,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-081 no batch from any path into the mode breaks the tracking rules of the contract`() {
        val states = setOf("moving", "still", "reduced", "no_permission", "anti_theft")
        val invalid = { sample: JsonObject ->
            val tracking = sample["tracking"] as? JsonObject
            val state = tracking?.get("state")?.jsonPrimitive?.content
            tracking != null && (state !in states || (state != "still" && tracking.containsKey("since")))
        }
        val validating: Answer = { recorded ->
            if (recorded.samples.any(invalid)) MockResponse().setResponseCode(400) else echo(recorded)
        }
        val outcome = run {
            val d = device(antiTheft = true)
            d.responses.otherwise = validating
            d.alwaysActive(H)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            d.at(90_000)
            d.battery(4, false)
            d.at(120_000)
            d.battery(4, true)
            d.at(150_000)
            d.restartInNewProcess()
            d.at(200_000)
            listOf(d.requests.count { it.samples.any(invalid) }, d.serverStates().count { it == "anti_theft" } >= 3)
        }

        assertEquals(listOf(0, true), outcome)
    }

    // Server and panel cases TC-001 to TC-026 (including TC-022, TC-024, TC-026) and TC-073 belong to the
    // `server` component (testcases.md). On the locator side they reduce to sending normal fixes, proved here.
    @Test
    fun `TC-082 four points at the same place offline go as four fixes with own ids, 30 s apart, and are confirmed`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            d.loseNetwork()
            (1..4).forEach { k ->
                d.at(60_000L + 30_000L * k)
                d.active(P0)
            }
            d.networkComesBack()
            val ids = d.requests.flatMap { it.fixIds }
            val ts = d.serverTs()
            listOf(ids.size, ids.toSet().size, ts.zipWithNext { a, b -> b - a }, d.count())
        }

        assertEquals(listOf(4, 4, listOf(30_000L, 30_000L, 30_000L), 0), outcome)
    }
}

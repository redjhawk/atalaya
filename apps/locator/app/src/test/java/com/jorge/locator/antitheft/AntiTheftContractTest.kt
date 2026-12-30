package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.location.Battery
import com.jorge.locator.location.Network
import com.jorge.locator.queue.Answer
import com.jorge.locator.queue.H
import com.jorge.locator.queue.echo
import com.jorge.locator.queue.json as queueJson
import com.jorge.locator.tracking.P0
import com.jorge.locator.tracking.TrackingTestBase
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.mockwebserver.MockResponse
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.concurrent.TimeUnit

/** Consumer side of `docs/specifications/locator-anti-theft-button/contract.md`. */
class AntiTheftContractTest {
    @Test
    fun `TC-037 the query is a bare GET and the inactive example shows inactive`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)

        open()

        val get = api.requests.singleOrNull()
        assertEquals(
            listOf("GET", STATUS_PATH, 0L, null, null, "Modo antirrobo: inactivo"),
            listOf(
                get?.method,
                get?.path,
                get?.bodySize,
                get?.getHeader("Authorization"),
                get?.getHeader("Cookie"),
                section.line,
            ),
        )
    }

    @Test
    fun `TC-038 the active example is read as epoch milliseconds`() = antiTheftTest {
        api.statusAnswers += json(200, ACTIVE_BODY)

        open()

        assertEquals("Modo antirrobo: activo hasta 14:05", section.line)
    }

    @Test
    fun `TC-039 the activation is a POST with an empty body and the 201 example shows the end time`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(201, ACTIVE_BODY)
        open()

        tapActivate()

        val post = api.requests.lastOrNull()
        assertEquals(
            listOf("POST", ACTIVATE_PATH, 0L, null, null, "Modo antirrobo: activo hasta 14:05"),
            listOf(
                post?.method,
                post?.path,
                post?.bodySize,
                post?.getHeader("Authorization"),
                post?.getHeader("Cookie"),
                section.line,
            ),
        )
    }

    @Test
    fun `TC-040 a 201 then a repeated activation answered 200 both show the same end time`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(201, ACTIVE_BODY)
        open()
        tapActivate()
        val first = section
        advance(10 * 60 * 1000L)
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(200, ACTIVE_BODY)
        foreground()

        tapActivate()

        assertEquals(
            Triple(ACTIVE_1405, ACTIVE_1405, 4),
            Triple(first, section, api.requests.size),
        )
    }

    @Test
    fun `TC-041 401 and 503 on the query show could not query`() {
        val shown = listOf(plain(401, ""), plain(503, "database unavailable\n")).map { answer ->
            antiTheftTest {
                api.statusAnswers += answer
                open()
                section
            }
        }

        assertEquals(listOf(QUERY_FAILED, QUERY_FAILED), shown)
    }

    @Test
    fun `TC-041 401 and 503 on the activation show the activation failure`() {
        val shown = listOf(plain(401, ""), plain(503, "database unavailable\n")).map { answer ->
            antiTheftTest {
                api.statusAnswers += json(200, INACTIVE_BODY)
                api.activateAnswers += answer
                open()
                tapActivate()
                section
            }
        }

        assertEquals(listOf(ACTIVATION_FAILED, ACTIVATION_FAILED), shown)
    }

    @Test
    fun `TC-042 inconsistent or malformed bodies are failures on both routes`() = antiTheftTest {
        val bodies = listOf(
            """{"active":true}""",
            """{"active":true,"ends_at":null}""",
            """{"active":false,"ends_at":1893499500000}""",
            """{"active":"yes","ends_at":null}""",
            """{"active":true,"ends_at":"2030-01-01T12:05:00Z"}""",
            "[]",
            "",
            "not json",
        )

        val replies = bodies.flatMap { body ->
            api.statusAnswers += json(200, body)
            api.activateAnswers += json(200, body)
            api.activateAnswers += json(201, body)
            listOf(client.status(url, DEVICE), client.activate(url, DEVICE), client.activate(url, DEVICE))
        }

        assertEquals(List(bodies.size * 3) { AntiTheftReply.Failed }, replies)
    }

    @Test
    fun `TC-042 consistent bodies are accepted and unknown fields ignored`() = antiTheftTest {
        val bodies = listOf(INACTIVE_BODY, ACTIVE_BODY, """{"active":true,"ends_at":1893499500000,"extra":"x"}""")

        val replies = bodies.flatMap { body ->
            api.statusAnswers += json(200, body)
            api.activateAnswers += json(201, body)
            listOf(client.status(url, DEVICE), client.activate(url, DEVICE))
        }

        assertEquals(
            listOf(
                AntiTheftReply.Inactive,
                AntiTheftReply.Inactive,
                AntiTheftReply.Active(ENDS_AT),
                AntiTheftReply.Active(ENDS_AT),
                AntiTheftReply.Active(ENDS_AT),
                AntiTheftReply.Active(ENDS_AT),
            ),
            replies,
        )
    }

    @Test
    fun `TC-043 the query accepts only 200 and the activation only 200 and 201`() = antiTheftTest {
        val statuses = listOf(200, 201, 202, 204, 301, 404, 500)

        val replies = statuses.map { code ->
            val answer = { if (code == 204) json(204, "") else json(code, ACTIVE_BODY) }
            api.statusAnswers += answer()
            api.activateAnswers += answer()
            Triple(code, client.status(url, DEVICE), client.activate(url, DEVICE))
        }

        val active = AntiTheftReply.Active(ENDS_AT)
        val failed = AntiTheftReply.Failed
        assertEquals(
            listOf(
                Triple(200, active, active),
                Triple(201, failed, active),
                Triple(202, failed, failed),
                Triple(204, failed, failed),
                Triple(301, failed, failed),
                Triple(404, failed, failed),
                Triple(500, failed, failed),
            ),
            replies,
        )
    }

    @Test
    fun `TC-044 the device id is percent-encoded in both paths`() = antiTheftTest(deviceId = "device/ex 1") {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(201, ACTIVE_BODY)
        open()

        tapActivate()

        assertEquals(
            listOf("GET /anti-theft-status/device%2Fex%201", "POST /anti-theft-status/device%2Fex%201/activate"),
            api.methodsAndPaths,
        )
    }

    @Test
    fun `TC-044 a timed-out activation is never sent again without a new tap`() = antiTheftTest(timeoutMs = 300) {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += noAnswer()
        open()
        tapActivate()
        api.activateAnswers += json(201, ACTIVE_BODY)
        api.statusAnswers += json(200, INACTIVE_BODY)

        advance(5 * 60 * 1000L)
        foreground()

        assertEquals(
            listOf("GET $STATUS_PATH", "POST $ACTIVATE_PATH", "GET $STATUS_PATH") to INACTIVE,
            api.methodsAndPaths to section,
        )
    }
}

/** The locator side of `docs/specifications/locator-anti-theft-tracking/contract.md`, with its example literals. */
class AntiTheftTrackingContractTest : TrackingTestBase() {
    private val rigs = mutableListOf<AntiTheftChannelRig>()

    private fun rig(): AntiTheftChannelRig = AntiTheftChannelRig(tmp.newFolder()).also { rigs += it }

    @After
    fun closeRigs() = rigs.forEach { it.close() }

    private val activeExample = AntiTheftState(true, 1_800_003_600_000L)

    /** Drains the status queries still arriving; returns how many it drained. */
    private fun AntiTheftChannelRig.settleQueries(): Int {
        var drained = 0
        while (api.nextQuery(300) != null) drained++
        return drained
    }

    /**
     * Delivers [commands] in the pending list of a connection that drops before the acks, so they go over HTTP;
     * returns the acks as JSON, in any order.
     */
    private fun AntiTheftChannelRig.pendingOverHttp(vararg commands: String, acks: Int = 1): Set<Any?> {
        api.commands.pendingAnswers += pendingList(*commands)
        // The query of the connection open passes; the query of the pending notice is held.
        val (started, gate) = holdStatusAnswers(skip = 1)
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
        return received to settleQueries()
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
            listOf<Any?>(queueJson("""{"id": 7, "status": "ok"}"""), true, activeExample),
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

        d.api.commands.pendingAnswers += pendingList(*list)
        // The query of the connection open passes; the query of the pending notice is held.
        val (started, gate) = d.holdStatusAnswers(skip = 1)
        val (side, socket) = d.connected()
        started.await(5, TimeUnit.SECONDS)
        socket.close(1001, null)
        awaitTrue { d.scheduler.pending() == 1 }
        gate.countDown()
        // Command 9 runs in parallel with 8 (#32): its ack may go over the open connection or by POST.
        val overHttp = mutableListOf<Any?>()
        val overSocket = mutableListOf<Any?>()
        val drain = {
            generateSequence { d.api.commands.ackBodies.poll() }.forEach { overHttp += jsonOf(it) }
            generateSequence { side.received.poll() }.forEach { overSocket += jsonOf(it) }
        }
        awaitTrue {
            drain()
            overHttp.size + overSocket.size >= 2
        }
        // A repeated ack would be a second run of the same id.
        d.api.commands.ackBodies.poll(300, TimeUnit.MILLISECONDS)?.let { overHttp += jsonOf(it) }
        drain()
        val known = d.antiTheft.known
        val (again, queries) = d.deliveredAgain(list[0])

        assertEquals(
            listOf<Any?>(true, listOf(ackOf(8, "ok"), ackOf(9, "ok")), activeExample, ackOf(8, "ok"), 1),
            listOf(
                ackOf(8, "ok") in overHttp,
                (overHttp + overSocket).sortedBy { it.toString() },
                known,
                again,
                queries,
            ),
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
            val (again, queries) = d.deliveredAgain(notice(12))
            listOf(first, extraAck, again, queries)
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
                queueJson("""{"state": "anti_theft"}"""),
                queueJson("""{"level": 80, "charging": false}"""),
                queueJson("""{"type": "wifi", "signal": -60}"""),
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

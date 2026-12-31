package com.jorge.locator.antitheft

import com.jorge.locator.commands.ChannelState
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.location.T0
import com.jorge.locator.queue.H
import com.jorge.locator.tracking.P0
import com.jorge.locator.tracking.TrackingTestBase
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.SocketPolicy
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test

/** The notice, the query and their moments (FR-ATTRACK-025, -026, -027), through the real channel and core. */
class AntiTheftNoticeTest : TrackingTestBase() {
    private val rigs = mutableListOf<AntiTheftChannelRig>()

    private fun rig(): AntiTheftChannelRig = AntiTheftChannelRig(tmp.newFolder()).also { rigs += it }

    @After
    fun closeRigs() = rigs.forEach { it.close() }

    @Test
    fun `TC-028 ANTI_THEFT_CHANGED over the connection queries the state once at once and is acked ok over it`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        val (side, socket) = d.connected()
        d.api.nextQuery()

        socket.send(notice(7))
        val ack = jsonOf(side.nextMessage())
        val query = d.api.nextQuery()
        val another = d.api.nextQuery(300)

        assertEquals(
            listOf<Any?>(ackOf(7, "ok"), "/anti-theft-status/$DEVICE", null),
            listOf(ack, query?.path, another),
        )
    }

    @Test
    fun `TC-029 an ANTI_THEFT_CHANGED read from the pending list is queried and acked ok over HTTP`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        d.api.commands.pendingAnswers += pendingList(notice(8, createdAt = 1_800_000_100_000L))
        val (started, gate) = d.holdStatusAnswers()
        val (side, socket) = d.connected()
        started.await(5, java.util.concurrent.TimeUnit.SECONDS)

        socket.close(1001, null)
        awaitTrue { d.channel.state != ChannelState.CONNECTED }
        gate.countDown()
        val ack = jsonOf(d.api.commands.nextAck())

        assertEquals(listOf<Any?>(ackOf(8, "ok"), 0), listOf(ack, side.received.size))
    }

    @Test
    fun `TC-030 the same ANTI_THEFT_CHANGED id again repeats the ok ack without another query`() {
        val d = rig()
        d.api.fallback = { statusOk(ACTIVE_EXAMPLE) }
        val (side, socket) = d.connected()
        d.api.nextQuery()

        socket.send(notice(9))
        val first = jsonOf(side.nextMessage())
        val query = d.api.nextQuery()
        socket.send(notice(9))
        val second = jsonOf(side.nextMessage())
        val again = d.api.nextQuery(300)

        assertEquals(
            listOf<Any?>(ackOf(9, "ok"), ackOf(9, "ok"), true, null),
            listOf(first, second, query != null, again),
        )
    }

    @Test
    fun `TC-030 the same ANTI_THEFT_CHANGED id again repeats the error ack without another query`() {
        val d = rig()
        d.api.fallback = { MockResponse().setResponseCode(500) }
        val (side, socket) = d.connected()
        d.api.nextQuery()

        socket.send(notice(9))
        val first = jsonOf(side.nextMessage())
        val query = d.api.nextQuery()
        socket.send(notice(9))
        val second = jsonOf(side.nextMessage())
        val again = d.api.nextQuery(300)

        assertEquals(
            listOf<Any?>(ackOf(9, "error"), ackOf(9, "error"), true, null),
            listOf(first, second, query != null, again),
        )
    }

    @Test
    fun `TC-031 every invalid answer is acked error and leaves the known and saved state as they were`() {
        val answers = listOf(
            "401" to { MockResponse().setResponseCode(401).setBody("unauthorized\n") },
            "500" to { MockResponse().setResponseCode(500) },
            "network" to { MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AT_START) },
            "empty" to { statusOk("{}") },
            "active string" to { statusOk("""{"active":"yes","ends_at":1}""") },
            "ends_at string" to { statusOk("""{"active":true,"ends_at":"x"}""") },
            "broken" to { statusOk("""{"active": true, "ends_at": 18000""") },
        )
        val wrong = listOf(true, false).flatMap { prior ->
            answers.mapNotNull { (name, answer) ->
                val d = rig()
                d.api.fallback = if (prior) {
                    { statusOk(ACTIVE_EXAMPLE) }
                } else {
                    { MockResponse().setResponseCode(404) }
                }
                if (prior) d.refreshNow()
                val (side, socket) = d.connected()
                d.api.nextQuery()
                val known = d.antiTheft.known
                val saved = d.savedBytes()
                d.api.statusAnswers += answer()

                socket.send(notice(10))
                val ok = jsonOf(side.nextMessage()) == ackOf(10, "error") &&
                    d.antiTheft.known == known && d.savedBytes() == saved &&
                    known == (if (prior) AntiTheftState(true, 1_800_003_600_000L) else AntiTheftState.NONE)
                "$name (prior $prior)".takeUnless { ok }
            }
        }

        assertEquals(emptyList<String>(), wrong)
    }

    @Test
    fun `TC-032 the state is queried at start, on each connection open and on each reconnection, and only then`() {
        val d = rig()
        d.api.fallback = { statusOk(INACTIVE_EXAMPLE) }

        d.startFollowing()
        val atStart = d.api.nextQuery() != null
        val (_, socket) = d.connected()
        val onOpen = d.api.nextQuery() != null
        socket.close(1001, null)
        awaitTrue { d.scheduler.pending() == 1 }
        d.accept()
        d.scheduler.runNext()
        val onReopen = d.api.nextQuery() != null
        val more = d.api.nextQuery(300)

        assertEquals(listOf<Any?>(true, true, true, null), listOf(atStart, onOpen, onReopen, more))
    }

    @Test
    fun `TC-032 the service queries once when it starts and never again with the passing of time`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            val atStart = d.statusQueries
            d.at(H)
            listOf(atStart, d.statusQueries)
        }

        assertEquals(listOf(1, 1), outcome)
    }

    @Test
    fun `TC-033 a failed query at start is not retried and the next one comes with the connection open`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.answerStatus(500, "")
            d.start(BOOT)
            val atStart = d.statusQueries
            d.at(H)
            val afterAnHour = d.statusQueries
            d.connectionOpens()
            listOf(atStart, afterAnHour, d.statusQueries)
        }

        assertEquals(listOf(1, 1, 2), outcome)
    }

    @Test
    fun `TC-034 the first high-frequency point reaches the server within 60 s of the activation, at once when stored`() {
        val sentAt = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(10_000)
            d.active(P0)
            d.at(60_000)
            d.activate(H)
            d.at(90_000)
            d.active(P0)
            d.fixRequests.firstOrNull { T0 + 90_000 in it.fixTs }?.atMs?.minus(T0)
        }

        assertEquals(90_000L, sentAt)
    }
}

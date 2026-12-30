package com.jorge.locator.alerts

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The query at service start, on `RELOAD_ANTI_THEFT` and on regained connectivity (FR-ANTIALERT-036). */
class AlertCommandTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()
    private val channels = mutableListOf<AlertsChannelRig>()

    private fun device(): AlertsRig = AlertsRig(tmp.newFolder()).also { rigs += it }

    private fun channel(rig: AlertsRig): AlertsChannelRig = AlertsChannelRig(tmp.newFolder(), rig).also { channels += it }

    @After
    fun stop() {
        channels.forEach { it.close() }
        rigs.forEach { it.close() }
    }

    @Test
    fun `TC-050 the locator queries once at service start`() {
        val d = device()
        d.answer(queryJson())

        d.started()

        assertEquals(listOf("/anti-theft-alerts/$ALERTS_DEVICE"), d.api.queries.map { it.path })
    }

    @Test
    fun `TC-050 RELOAD_ANTI_THEFT queries and is acked ok after a 200`() {
        val d = device()
        val c = channel(d)
        val (side, socket) = c.connected()
        d.answer(queryJson())

        socket.send(reloadCommand(42))

        assertEquals("""{"id":42,"status":"ok"}""" to 1, side.nextMessage() to d.api.queries.size)
    }

    @Test
    fun `TC-050 RELOAD_ANTI_THEFT is acked error when the query answers 500`() {
        val d = device()
        val c = channel(d)
        val (side, socket) = c.connected()
        d.api.queryAnswers += status(500)

        socket.send(reloadCommand(42))

        assertEquals("""{"id":42,"status":"error"}""" to 1, side.nextMessage() to d.api.queries.size)
    }

    @Test
    fun `TC-050 after a failed query the next regained connectivity queries again`() {
        val d = device()
        d.api.queryAnswers += status(500)
        d.started()
        val before = d.api.queries.size
        d.answer(queryJson())

        d.network()

        assertEquals(1 to 2, before to d.api.queries.size)
    }

    @Test
    fun `TC-082 the command over the websocket queries route 1 and is acked ok`() {
        val d = device()
        val c = channel(d)
        val (side, socket) = c.connected()
        d.answer(queryJson())

        socket.send("""{"id":42,"type":"RELOAD_ANTI_THEFT","status":"sent","created_at":1700000001000}""")

        assertEquals("""{"id":42,"status":"ok"}""" to 1, side.nextMessage() to d.api.queries.size)
    }

    @Test
    fun `TC-082 the command in the pending list queries route 1 and is acked ok`() {
        val d = device()
        val c = channel(d)
        d.api.commands.pendingAnswers += okhttp3.mockwebserver.MockResponse()
            .setBody("""{"commands":[${reloadCommand(42)}]}""")
        d.answer(queryJson())
        val side = c.accept()
        c.channel.start()

        assertEquals("""{"id":42,"status":"ok"}""" to 1, side.nextMessage() to d.api.queries.size)
    }

    @Test
    fun `TC-082 the command is acked error when the query fails`() {
        val d = device()
        val c = channel(d)
        val (side, socket) = c.connected()
        d.api.queryAnswers += status(503, "database unavailable\n")

        socket.send(reloadCommand(42))

        assertEquals("""{"id":42,"status":"error"}""", side.nextMessage())
    }

    @Test
    fun `TC-082 two commands in a row query twice and alert once`() {
        val d = device()
        val c = channel(d)
        val (side, socket) = c.connected()
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))

        socket.send(reloadCommand(42))
        val first = side.nextMessage()
        socket.send(reloadCommand(44))
        val second = side.nextMessage()
        runBlockingIdle(d)

        assertEquals(
            listOf<Any?>("""{"id":42,"status":"ok"}""", """{"id":44,"status":"ok"}""", 2, listOf(NUM_A.number, NUM_B.number)),
            listOf(first, second, d.api.queries.size, d.sms.numbers),
        )
    }

    @Test
    fun `TC-083 a command of an unknown type is acked error and does not query`() {
        val d = device()
        val c = channel(d)
        val (side, socket) = c.connected()

        socket.send("""{"id":43,"type":"SOMETHING_NEW","status":"sent","created_at":1700000001000}""")

        assertEquals("""{"id":43,"status":"error"}""" to 0, side.nextMessage() to d.api.queries.size)
    }

    private fun runBlockingIdle(d: AlertsRig) = kotlinx.coroutines.runBlocking { d.engine.awaitIdle() }
}

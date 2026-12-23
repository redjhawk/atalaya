package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import com.jorge.locator.commands.CommandExecutor
import com.jorge.locator.kiosk.KioskRig
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.MockResponse
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.atomic.AtomicInteger

/** The call policy leaves the location service, its commands and the kiosk as they were (FR-CALLSCREEN-023). */
class CallsCoexistenceTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<CallsChannelRig>()

    @After
    fun stop() = rigs.forEach { it.close() }

    @Test
    fun `TC-045 in every mode a failing policy request at start leaves location requests working`() {
        val results = listOf(policy(OFF), policy(ALL_CONTACTS), policy(EXPLICIT_LIST, "+34600000001")).map { p ->
            val d = CallsChannelRig(tmp.newFolder(), CallsRig(tmp.newFolder(), p)).also { rigs += it }
            val fixes = AtomicInteger()
            d.channel.executor = CommandExecutor {
                fixes.incrementAndGet()
                true
            }
            d.api.policyAnswers += MockResponse().setResponseCode(500)
            val started = runCatching { runBlocking { d.policies.onServiceStarted() } }.isSuccess
            val (side, socket) = d.connected()
            socket.send(callCommand(1, "REQUEST_LOCATION"))
            listOf(started, side.nextMessage(), fixes.get())
        }

        assertEquals(List(3) { listOf(true, ack(1, "ok"), 1) }, results)
    }

    @Test
    fun `TC-046 with the kiosk visible an allowed call rings and the kiosk is left as it was`() {
        val kiosk = KioskRig(tmp.newFolder(), "2026-01-05T16:00")
        kiosk.controller.lock()
        val r = CallsRig(tmp.newFolder(), policy(ALL_CONTACTS))
        r.contacts.entries += "+34600000001"

        val allowed = r.inc("+34600000001")
        val blocked = r.inc("+34600000002")

        assertEquals(
            listOf<Any?>(A, B, true, 1, 0),
            listOf(allowed, blocked, kiosk.visible, kiosk.surface.shows, kiosk.surface.hides),
        )
    }
}

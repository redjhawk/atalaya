package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The call-screening role missing, granted and revoked (FR-CALLSCREEN-021, 022). */
class RoleTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<CallsChannelRig>()

    @After
    fun stop() = rigs.forEach { it.close() }

    @Test
    fun `TC-040 without the role nothing is cut or rejected in either restricted mode`() {
        val verdicts = listOf(policy(EXPLICIT_LIST, "+34600000001"), policy(ALL_CONTACTS)).flatMap { p ->
            val r = CallsRig(tmp.newFolder(), p)
            r.role.isHeld = false
            listOf(r.out("+34600000002"), r.inc("+34600000002"), r.inc(null))
        }

        assertEquals(List(6) { A }, verdicts)
    }

    @Test
    fun `TC-040 without the role the command channel still carries out a location request`() {
        val d = CallsChannelRig(tmp.newFolder(), CallsRig(tmp.newFolder(), policy(EXPLICIT_LIST, "+34600000001")))
            .also { rigs += it }
        d.rig.role.isHeld = false
        val (side, socket) = d.connected()

        socket.send(callCommand(7, "REQUEST_LOCATION"))

        assertEquals(ack(7, "ok"), side.nextMessage())
    }

    @Test
    fun `TC-044 granting and revoking the role takes effect on the next call without a restart`() {
        val r = CallsRig(tmp.newFolder(), policy(EXPLICIT_LIST, "+34600000001"))
        r.role.isHeld = false

        val before = r.out("+34600000002")
        r.role.isHeld = true
        val granted = listOf(r.out("+34600000002"), r.inc(null))
        r.role.isHeld = false
        val revoked = r.out("+34600000002")

        assertEquals(listOf(A, B, B, A), listOf(before) + granted + revoked)
    }
}

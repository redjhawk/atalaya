package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import com.jorge.locator.commands.ChannelState
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.SocketPolicy
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** UPDATE_CALL_POLICY through the real command channel and a local server (FR-CALLSCREEN-014, 015, 017). */
class PolicyCommandTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<CallsChannelRig>()

    private fun device(saved: CallPolicy?): CallsChannelRig =
        CallsChannelRig(tmp.newFolder(), CallsRig(tmp.newFolder(), saved)).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    @Test
    fun `TC-027 UPDATE_CALL_POLICY requests the policy, applies it and is acked ok over the socket`() {
        val d = device(policy(OFF))
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        val (side, socket) = d.connected()

        socket.send(callCommand(1))
        val received = side.nextMessage()

        assertEquals(
            listOf<Any?>(ack(1, "ok"), 1, B),
            listOf(received, d.api.policyRequests.size, d.rig.out("+34600000002")),
        )
    }

    @Test
    fun `TC-027 an UPDATE_CALL_POLICY answered OFF allows every call and is acked ok`() {
        val d = device(policy(EXPLICIT_LIST, "+34600000001"))
        d.api.policyAnswers += policyBody(policyJson("OFF"))
        val (side, socket) = d.connected()

        socket.send(callCommand(2))

        assertEquals(ack(2, "ok") to A, side.nextMessage() to d.rig.out("+34600000002"))
    }

    @Test
    fun `TC-028 an UPDATE_CALL_POLICY pending on connect is applied once and acked ok`() {
        val d = device(policy(OFF))
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        d.api.commands.pendingAnswers += pendingCommands(callCommand(2))
        val (side, _) = d.connected()

        val received = side.nextMessage()

        assertEquals(
            listOf<Any?>(ack(2, "ok"), 1, B),
            listOf(received, d.api.policyRequests.size, d.rig.out("+34600000002")),
        )
    }

    @Test
    fun `TC-029 without the role a restricting policy is saved, acked error and cuts nothing until the role is granted`() {
        val d = device(policy(OFF))
        d.rig.role.isHeld = false
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        val (side, socket) = d.connected()

        socket.send(callCommand(3))
        val received = side.nextMessage()
        val withoutRole = d.rig.out("+34600000002")
        d.rig.role.isHeld = true
        val withRole = d.rig.out("+34600000002")
        d.rig.recreate()
        val afterRestart = d.rig.out("+34600000002")

        assertEquals(
            listOf<Any?>(ack(3, "error"), A, B, B),
            listOf(received, withoutRole, withRole, afterRestart),
        )
    }

    @Test
    fun `TC-029 without the role a policy answered OFF is acked ok`() {
        val d = device(policy(EXPLICIT_LIST, "+34600000001"))
        d.rig.role.isHeld = false
        d.api.policyAnswers += policyBody(policyJson("OFF"))
        val (side, socket) = d.connected()

        socket.send(callCommand(3))

        assertEquals(ack(3, "ok"), side.nextMessage())
    }

    @Test
    fun `TC-030 a failed policy request is acked error and changes neither the file nor the verdicts`() {
        val answers = listOf(
            "404" to MockResponse().setResponseCode(404),
            "500" to MockResponse().setResponseCode(500),
            "reset" to MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AT_START),
            "timeout" to MockResponse().setSocketPolicy(SocketPolicy.NO_RESPONSE),
        )
        val wrong = answers.mapNotNull { (name, answer) ->
            val d = device(policy(EXPLICIT_LIST, "+34600000001"))
            val before = d.rig.policyFile.readBytes().toList()
            d.api.policyAnswers += answer
            val (side, socket) = d.connected()
            socket.send(callCommand(4))
            val ok = side.nextMessage() == ack(4, "error") &&
                d.rig.policyFile.readBytes().toList() == before &&
                d.rig.out("+34600000001") == A && d.rig.out("+34600000002") == B
            name.takeUnless { ok }
        }

        assertEquals(emptyList<String>(), wrong)
    }

    @Test
    fun `TC-031 an UPDATE_CALL_POLICY whose connection dropped is acked over HTTP`() {
        val d = device(policy(OFF))
        val started = CountDownLatch(1)
        val gate = CountDownLatch(1)
        d.beforeFetch = {
            started.countDown()
            gate.await(5, TimeUnit.SECONDS)
        }
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        d.api.commands.pendingAnswers += pendingCommands(callCommand(5))
        val (side, socket) = d.connected()
        assertTrue(started.await(5, TimeUnit.SECONDS))

        socket.close(1001, null)
        waitFor { d.channel.state != ChannelState.CONNECTED }
        gate.countDown()

        assertEquals(ack(5, "ok") to 0, d.api.commands.nextAck() to side.received.size)
    }

    @Test
    fun `TC-032 a repeated UPDATE_CALL_POLICY is acked again with no new request, also after reconnecting`() {
        val d = device(policy(OFF))
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        val (side, socket) = d.connected()
        socket.send(callCommand(5))
        val first = side.nextMessage()
        socket.send(callCommand(5))
        val second = side.nextMessage()

        socket.close(1001, null)
        waitFor { d.scheduler.pending() == 1 }
        d.api.commands.pendingAnswers += pendingCommands(callCommand(5))
        val again = d.accept()
        d.scheduler.runNext()
        val third = again.nextMessage()

        assertEquals(
            listOf<Any?>(List(3) { ack(5, "ok") }, 1),
            listOf(listOf(first, second, third), d.api.policyRequests.size),
        )
    }

    @Test
    fun `TC-032 a repeated UPDATE_CALL_POLICY that failed is acked error again with no new request`() {
        val d = device(policy(OFF))
        d.api.policyAnswers += MockResponse().setResponseCode(500)
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        val (side, socket) = d.connected()
        socket.send(callCommand(6))
        val first = side.nextMessage()
        socket.send(callCommand(6))
        val second = side.nextMessage()

        assertEquals(
            listOf<Any?>(List(2) { ack(6, "error") }, 1),
            listOf(listOf(first, second), d.api.policyRequests.size),
        )
    }

    @Test
    fun `TC-036 a new policy applies to the next call, not to one already decided`() {
        val d = device(policy(OFF))
        val inProgress = d.rig.out("+34600000002")
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))

        val carried = runBlocking { d.policies.updatePolicy() }
        val next = d.rig.out("+34600000002")

        assertEquals(listOf<Any?>(A, true, B), listOf(inProgress, carried, next))
    }
}

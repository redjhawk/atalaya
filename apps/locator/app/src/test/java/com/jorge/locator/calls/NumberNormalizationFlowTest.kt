package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Region normalization through the policy command and the saved policy (FR-CALLSCREEN-026 to 029). */
class NumberNormalizationFlowTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<CallsChannelRig>()

    @After
    fun stop() = rigs.forEach { it.close() }

    @Test
    fun `TC-120 a JP policy applied by UPDATE_CALL_POLICY decides national and international calls offline`() {
        val d = CallsChannelRig(tmp.newFolder(), CallsRig(tmp.newFolder(), policy(OFF))).also { rigs += it }
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+81312345678", region = "JP"))
        val (side, socket) = d.connected()
        socket.send(callCommand(1))
        side.nextMessage()
        val requestsBefore = d.api.all.size
        d.stopServer()

        val verdicts = listOf(d.rig.out("03-1234-5678"), d.rig.out("03-1234-5679"), d.rig.inc("+81 3 1234 5678"))

        assertEquals(listOf<Any>(A, B, A, requestsBefore), verdicts + d.api.all.size)
    }

    @Test
    fun `TC-121 a saved JP policy survives a restart and the dialled number is not saved`() {
        val r = CallsRig(tmp.newFolder(), policy(EXPLICIT_LIST, "+81312345678", region = "JP"))
        r.recreate()

        val verdict = r.out("03-1234-5678")
        val saved = r.policyFile.readText()

        assertEquals(A to false, verdict to saved.contains("03-1234-5678"))
    }
}

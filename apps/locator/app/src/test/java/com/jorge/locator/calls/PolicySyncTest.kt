package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.MockResponse
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/** The saved policy, the request at service start and its failures (FR-CALLSCREEN-009, 013, 016). */
class PolicySyncTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<CallsChannelRig>()

    private fun device(saved: CallPolicy?, enrolled: Boolean = true): CallsChannelRig =
        CallsChannelRig(tmp.newFolder(), CallsRig(tmp.newFolder(), saved), enrolled).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    @Test
    fun `TC-014 without network, enrolment or command channel calls are decided from the saved policy alone`() {
        val d = device(policy(EXPLICIT_LIST, "+34600000001"), enrolled = false)
        val r = d.rig

        val verdicts = listOf(r.out("+34600000001"), r.out("+34600000002"), r.inc("+34600000002"), r.inc(null))

        assertEquals(listOf(A, B, B, B) to 0, verdicts to d.server.requestCount)
    }

    @Test
    fun `TC-023 the saved policy decides before the server answers, and the policy is requested at start`() {
        val d = device(policy(EXPLICIT_LIST, "+34600000001"))
        val gate = CountDownLatch(1)
        d.api.beforePolicyAnswer = { gate.await(5, TimeUnit.SECONDS) }
        val start = thread { runBlocking { d.policies.onServiceStarted() } }

        val request = d.api.policyRequests.poll(5, TimeUnit.SECONDS)
        val verdicts = listOf(d.rig.out("+34600000002"), d.rig.out("+34600000001"))
        gate.countDown()
        start.join(5_000)

        assertEquals(
            listOf<Any?>(listOf(B, A), "GET /policies/$CALLS_DEVICE/call"),
            listOf(verdicts, request?.let { "${it.method} ${it.path}" }),
        )
    }

    @Test
    fun `TC-024 the server policy replaces the saved one and is saved`() {
        val d = device(policy(OFF))
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))

        runBlocking { d.policies.onServiceStarted() }
        val now = d.rig.out("+34600000002")
        d.rig.recreate()
        val afterRestart = d.rig.out("+34600000002")

        assertEquals(listOf(B, B), listOf(now, afterRestart))
    }

    @Test
    fun `TC-025 every failure at start keeps the saved policy and its file`() {
        val failures = listOf<Pair<String, (CallsChannelRig) -> Unit>>(
            "no network" to { d -> d.stopServer() },
            "not enrolled" to { d -> d.enrolled = false },
            "404" to { d -> d.api.policyAnswers += MockResponse().setResponseCode(404) },
            "500" to { d -> d.api.policyAnswers += MockResponse().setResponseCode(500) },
            "401" to { d -> d.api.policyAnswers += MockResponse().setResponseCode(401) },
        )
        val wrong = failures.mapNotNull { (name, arrange) ->
            val d = device(policy(EXPLICIT_LIST, "+34600000001"))
            val before = d.rig.policyFile.readBytes().toList()
            arrange(d)
            runBlocking { d.policies.onServiceStarted() }
            val kept = d.rig.policyFile.readBytes().toList() == before &&
                d.rig.out("+34600000001") == A && d.rig.out("+34600000002") == B
            name.takeUnless { kept }
        }

        assertEquals(emptyList<String>(), wrong)
    }

    @Test
    fun `TC-025 a device that is not enrolled makes no policy request`() {
        val d = device(policy(EXPLICIT_LIST, "+34600000001"), enrolled = false)

        runBlocking { d.policies.onServiceStarted() }

        assertEquals(0, d.server.requestCount)
    }

    @Test
    fun `TC-026 with no saved policy and no answer calls are allowed`() {
        val d = device(saved = null)

        runBlocking { d.policies.onServiceStarted() }

        assertEquals(listOf(A, A), listOf(d.rig.out("+34600000009"), d.rig.inc(null)))
    }

    @Test
    fun `TC-033 a saved policy still decides after a restart without network`() {
        val d = device(policy(OFF))
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        runBlocking { d.policies.onServiceStarted() }

        d.stopServer()
        d.rig.recreate()

        assertEquals(listOf(B, A), listOf(d.rig.out("+34600000002"), d.rig.out("+34600000001")))
    }

    private val malformed = listOf(
        "{not json",
        "",
        """{"mode":"BLOCK_ALL","allowed_numbers":[],"default_region":"ES"}""",
        """{"mode":"EXPLICIT_LIST","allowed_numbers":"+34600000002","default_region":"ES"}""",
        """{"mode":"EXPLICIT_LIST","allowed_numbers":["+34600000002"]}""",
        """{"mode":"EXPLICIT_LIST","allowed_numbers":["600000002"],"default_region":"ES"}""",
    )

    @Test
    fun `TC-034 a body that is not the policy shape changes neither the file nor the verdicts`() {
        val wrong = malformed.filterNot { body ->
            val d = device(policy(EXPLICIT_LIST, "+34600000001"))
            val before = d.rig.policyFile.readBytes().toList()
            d.api.policyAnswers += policyBody(body)
            runBlocking { d.policies.onServiceStarted() }
            d.rig.policyFile.readBytes().toList() == before &&
                d.rig.out("+34600000001") == A && d.rig.out("+34600000002") == B
        }

        assertEquals(emptyList<String>(), wrong)
    }

    @Test
    fun `TC-034 an UPDATE_CALL_POLICY answered with a body that is not the policy shape is not carried out`() {
        val carried = malformed.map { body ->
            val d = device(policy(EXPLICIT_LIST, "+34600000001"))
            d.api.policyAnswers += policyBody(body)
            runBlocking { d.policies.updatePolicy() }
        }

        assertEquals(List(malformed.size) { false }, carried)
    }

    @Test
    fun `TC-035 an unreadable policy file counts as OFF and a later answer replaces it`() {
        val d = device(saved = null)
        d.rig.policyFile.writeText("\u0000\u00ffgarbage")

        val unreadable = d.rig.out("+34600000009")
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        runBlocking { d.policies.onServiceStarted() }
        d.rig.recreate()
        val replaced = d.rig.out("+34600000009")

        assertEquals(listOf(A, B), listOf(unreadable, replaced))
    }
}

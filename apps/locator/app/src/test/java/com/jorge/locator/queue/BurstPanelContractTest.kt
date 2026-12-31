package com.jorge.locator.queue

import com.jorge.locator.location.T0
import kotlinx.coroutines.test.runTest
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.Assert.assertEquals
import org.junit.Test

// Contract `docs/specifications/burst-panel/contract.md`: the locator neither calls nor serves the panel routes and does
// not react to the panel list bodies. All ids and values are fake examples of the contract.
// The server cases TC-001…TC-038 of issue #156 stay in `server/tests/`; this file covers only the locator cases TC-001
// and TC-002 of #268, whose numbering restarts at TC-001.
private const val PANEL_LIST_BODY =
    """{"bursts":[{"id":"burst-0002","ts":1767225600000,"received_at":1767225601000,""" +
        """"fix":{"lat":40.41680,"lon":-3.70380,"acc":12.5,"ts":1767225599000,"prov":"gps"},""" +
        """"files":["front_photo","audio"]}]}"""
private const val PANEL_EMPTY_BODY = """{"bursts":[]}"""

private fun isPanelPath(path: String) = path.startsWith("/anti-theft/") || path.startsWith("/anti-theft-captures/")

class BurstPanelContractTest : QueueTestBase() {
    /** A full send cycle with retries: first sends, then a resend of what is still pending. */
    private fun QueueHarness.fullCycle() {
        enqueue(R1, R2)
        at(T0 + 30_000L)
        enqueue(R3)
        at(T0 + 90_000L)
        at(T0 + 210_000L)
    }

    @Test
    fun `TC-001 a send cycle answered 404 calls no panel route`() = queueTest {
        responses.otherwise = status(404)

        fullCycle()

        assertEquals(0, requests.count { isPanelPath(it.path) })
    }

    @Test
    fun `TC-001 a send cycle answered 503 then confirmed calls no panel route`() = queueTest {
        responses.answer(status(503), status(503))

        fullCycle()

        assertEquals(0, requests.count { isPanelPath(it.path) })
    }

    @Test
    fun `TC-001 a resend after a cut connection calls no panel route`() = queueTest {
        responses.answer(cut)

        fullCycle()

        assertEquals(0, requests.count { isPanelPath(it.path) })
    }

    /** Runs [fullCycle] against a fresh server that answers every request with [answer]; returns what is observable. */
    // The device id is random per installation, so only the request times, the panel calls and the pending count count.
    private fun observe(folder: String, answer: Answer): Triple<List<Long>, Int, Int> {
        val own = MockWebServer()
        own.start()
        try {
            var result: Triple<List<Long>, Int, Int>? = null
            runTest {
                val harness = QueueHarness(this, tmp.newFolder(folder), own)
                harness.responses.otherwise = answer
                harness.fullCycle()
                result = Triple(
                    harness.requests.map { it.atMs },
                    harness.requests.count { isPanelPath(it.path) },
                    harness.count(),
                )
            }
            return result!!
        } finally {
            own.shutdown()
        }
    }

    private fun body(text: String, noStore: Boolean): Answer = {
        MockResponse().setResponseCode(200).setBody(text).also { if (noStore) it.setHeader("Cache-Control", "no-store") }
    }

    @Test
    fun `TC-002 the contract list body is treated like a plain 200`() {
        val plain = observe("plain", status(200))

        assertEquals(plain, observe("list", body(PANEL_LIST_BODY, noStore = false)))
    }

    @Test
    fun `TC-002 the contract list body with no-store is treated like a plain 200`() {
        val plain = observe("plain", status(200))

        assertEquals(plain, observe("list", body(PANEL_LIST_BODY, noStore = true)))
    }

    @Test
    fun `TC-002 the contract empty list body is treated like a plain 200`() {
        val plain = observe("plain", status(200))

        assertEquals(plain, observe("empty", body(PANEL_EMPTY_BODY, noStore = true)))
    }
}

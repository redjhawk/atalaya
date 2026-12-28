package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.PrintStream

/** The emergency return window survives a restart and only its end is stored (FR-CALLSCREEN-018, 031, 032). */
class ReturnWindowPersistenceTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<CallsChannelRig>()

    @After
    fun stop() = rigs.forEach { it.close() }

    private fun f() = CallsRig(tmp.newFolder(), policy(EXPLICIT_LIST, "+34600000001"))

    private val notAllowed = "+34600000002"

    @Test
    fun `TC-021 TC-062 the window survives recreating the locator more than once`() {
        val r = f()
        r.out("112")

        r.at(1 * HOUR)
        r.recreate()
        val afterFirst = listOf(r.inc(notAllowed), r.inc(null))
        r.at(1 * HOUR + 59 * MINUTE + 59 * SECOND)
        r.recreate()
        val afterSecond = listOf(r.inc(notAllowed), r.inc(null))
        r.at(2 * HOUR + 1 * SECOND)
        val afterEnd = listOf(r.inc(notAllowed), r.inc(null))

        assertEquals(listOf(A, A, A, A, B, B), afterFirst + afterSecond + afterEnd)
    }

    @Test
    fun `TC-063 an expired window found by a decision after recreation blocks and is deleted`() {
        val r = f()
        r.out("112")
        r.at(2 * HOUR + 1 * SECOND)
        r.recreate()
        val before = r.storage()

        val verdict = r.inc(notAllowed)

        assertEquals(
            listOf(listOf(POLICY_FILE, WINDOW_FILE), B, listOf(POLICY_FILE)),
            listOf(before, verdict, r.storage()),
        )
    }

    @Test
    fun `TC-063 an expired window is deleted at service start with no decision`() {
        val r = f()
        r.out("112")
        r.at(2 * HOUR + 1 * SECOND)
        r.recreate()
        val before = r.storage()

        r.screener.expireReturnWindow()

        assertEquals(listOf(POLICY_FILE, WINDOW_FILE) to listOf(POLICY_FILE), before to r.storage())
    }

    @Test
    fun `TC-063 an expired end stored before start is gone after the service starts with no calls`() {
        val dir = tmp.newFolder()
        File(dir, WINDOW_FILE).writeText("1767225500000")
        val r = CallsRig(dir, policy(EXPLICIT_LIST, "+34600000001"))

        r.screener.expireReturnWindow()

        assertEquals(listOf(POLICY_FILE), r.storage())
    }

    @Test
    fun `TC-063 a corrupt or empty window file is no window and does not throw`() {
        val verdicts = listOf("", "   ", "not a number", "17672 25600000", "-5").map { content ->
            val dir = tmp.newFolder()
            File(dir, WINDOW_FILE).writeText(content)
            val r = CallsRig(dir, policy(EXPLICIT_LIST, "+34600000001"))
            r.screener.expireReturnWindow()
            r.inc(notAllowed)
        }

        assertEquals(List(5) { B }, verdicts)
    }

    @Test
    fun `TC-064 a restart replaces the stored end and the file holds only the end instant`() {
        val r = f()
        r.out("112")
        r.at(1 * HOUR)
        r.recreate()
        r.at(1 * HOUR + 30 * MINUTE)
        r.out("112")

        // T0 + 3 h 30 min, in epoch milliseconds.
        assertEquals(
            listOf(POLICY_FILE, WINDOW_FILE) to "1767238200000",
            r.storage() to r.windowFile.takeIf { it.isFile }?.readText(),
        )
    }

    @Test
    fun `TC-064 after the restart and another recreation the window ends at the new end and its file is removed`() {
        val r = f()
        r.out("112")
        r.at(1 * HOUR)
        r.recreate()
        r.at(1 * HOUR + 30 * MINUTE)
        r.out("112")
        r.recreate()

        r.at(3 * HOUR + 29 * MINUTE + 59 * SECOND)
        val inside = r.inc(notAllowed)
        r.at(3 * HOUR + 30 * MINUTE + 1 * SECOND)
        val outside = r.inc(notAllowed)

        assertEquals(listOf(A, B, listOf(POLICY_FILE)), listOf(inside, outside, r.storage()))
    }

    @Test
    fun `TC-064 no window file exists when no emergency call was ever dialed`() {
        val r = f()
        r.out("+34600000001")
        r.out("+34600000009")
        r.inc(notAllowed)
        r.inc(null)
        r.recreate()
        r.screener.expireReturnWindow()

        assertEquals(listOf(POLICY_FILE), r.storage())
    }

    @Test
    fun `TC-065 the window end is never sent nor logged and storage holds only the policy and the window`() {
        val d = CallsChannelRig(tmp.newFolder(), f()).also { rigs += it }
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        val captured = ByteArrayOutputStream()
        val sink = PrintStream(captured, true)
        val (out, err) = System.out to System.err
        System.setOut(sink)
        System.setErr(sink)
        val storage = mutableListOf<List<String>>()
        try {
            val r = d.rig
            r.out("112")
            r.recreate()
            r.at(1 * HOUR)
            r.inc(notAllowed)
            r.inc(null)
            storage += r.storage()
            r.at(2 * HOUR + 1 * SECOND)
            r.inc(notAllowed)
            storage += r.storage()
            runBlocking { d.policies.onServiceStarted() }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val requests = d.api.all.map { request ->
            listOf(request.method.orEmpty(), request.path.orEmpty(), "${request.bodySize}", "${request.headers}") +
                d.api.bodies
        }
        val sent = requests.map { it.take(3) }
        // The end instant T0 + 2 h in milliseconds, seconds and ISO form; the dialed number as a whole token.
        val endForms = listOf("1767232800000", "1767232800", "2026-01-01T02:00")
        val number = Regex("\\b112\\b")
        val leakedInRequests = requests.flatten().distinct()
            .filter { field -> endForms.any { it in field } || number.containsMatchIn(field) }
        val logs = captured.toString()
        val leakedInLogs = endForms.filter { it in logs } + listOf("112").filter { number.containsMatchIn(logs) }

        assertEquals(
            listOf(
                listOf(listOf("GET", "/policies/$CALLS_DEVICE/call", "0")),
                emptyList<String>(),
                emptyList<String>(),
                listOf(listOf(POLICY_FILE, WINDOW_FILE), listOf(POLICY_FILE)),
            ),
            listOf(sent, leakedInRequests, leakedInLogs, storage),
        )
    }
}

package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** Emergency numbers, the return window and decisions that fail (FR-CALLSCREEN-010..012). */
class EmergencyTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun rig(policy: CallPolicy?) = CallsRig(tmp.newFolder(), policy)

    @Test
    fun `TC-015 emergency numbers are placed in every mode even when not listed`() {
        val verdicts = listOf(policy(EXPLICIT_LIST, "+34600000001"), policy(ALL_CONTACTS), policy(OFF)).flatMap { p ->
            val r = rig(p)
            listOf("112", "911", "1 1 2", "tel:112").map { r.out(it) }
        }

        assertEquals(List(12) { A }, verdicts)
    }

    @Test
    fun `TC-016 a missing, garbage or truncated policy file counts as OFF and emergencies are placed`() {
        val contents = listOf(
            null,
            "\u0000\u00ffgarbage\u0001",
            """{"mode":"EXPLICIT_LIST","allowed_numbers":["+346""",
        )
        val verdicts = contents.flatMap { content ->
            val dir = tmp.newFolder()
            content?.let { File(dir, POLICY_FILE).writeText(it) }
            val r = CallsRig(dir, policy = null)
            listOf(r.out("112"), r.out("+34600000009"))
        }

        assertEquals(List(6) { A }, verdicts)
    }

    @Test
    fun `TC-017 the detector decides before normalization and only for numbers it recognises`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))
        r.emergency.extra += "+49 110"

        assertEquals(listOf(A, B), listOf(r.out("+49 110"), r.out("999")))
    }

    @Test
    fun `TC-018 after an emergency call incoming calls ring for 5 minutes, hidden ones too`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))
        r.out("112")

        r.at(4 * MINUTE + 59 * SECOND)
        val inside = listOf(r.inc("+34600000002"), r.inc(null))
        r.at(5 * MINUTE + 1 * SECOND)
        val outside = listOf(r.inc("+34600000002"), r.inc(null))

        assertEquals(listOf(A, A, B, B), inside + outside)
    }

    @Test
    fun `TC-019 a non emergency call opens no return window`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))
        r.out("+34600000001")
        r.out("+34600000005")

        r.at(10 * SECOND)

        assertEquals(B, r.inc("+34600000002"))
    }

    @Test
    fun `TC-020 the window is counted from the last emergency call`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))
        r.out("112")
        r.at(3 * MINUTE)
        r.out("112")

        r.at(7 * MINUTE)
        val atSeven = r.inc("+34600000002")
        r.at(8 * MINUTE + 1 * SECOND)
        val afterEight = r.inc("+34600000002")

        assertEquals(listOf(A, B), listOf(atSeven, afterEight))
    }

    @Test
    fun `TC-020 while an emergency call is in progress incoming calls ring and the window starts at its end`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))
        r.screener.emergencyCallStarted()

        r.at(6 * MINUTE)
        val during = r.inc("+34600000002")
        r.screener.emergencyCallEnded()
        r.at(10 * MINUTE)
        val fourMinutesAfterEnd = r.inc("+34600000002")
        r.at(11 * MINUTE + 1 * SECOND)
        val afterWindow = r.inc("+34600000002")

        assertEquals(listOf(A, A, B), listOf(during, fourMinutesAfterEnd, afterWindow))
    }

    @Test
    fun `TC-021 the window survives a service recreation in the same process and writes nothing`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))
        val before = filesUnder(r.dir).associate { it.name to it.readBytes().toList() }
        r.out("112")

        // The screener is process-wide (held by the application), so a new location service keeps it.
        r.at(1 * MINUTE)
        val verdict = r.inc("+34600000002")
        val after = filesUnder(r.dir).associate { it.name to it.readBytes().toList() }

        assertEquals(A to before, verdict to after)
    }

    @Test
    fun `TC-022 a failing agenda never stops an emergency call and restricts the others without throwing`() {
        val r = rig(policy(ALL_CONTACTS))
        r.contacts.entries += "+34600000001"
        r.contacts.failing = true

        assertEquals(
            // Incoming calls go first: the outgoing emergency call opens the return window (FR-CALLSCREEN-011).
            listOf(B, B, B, A),
            listOf(r.out("+34600000001"), r.inc("+34600000001"), r.inc(null), r.out("112")),
        )
    }
}

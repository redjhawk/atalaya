package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.util.concurrent.Callable
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** Emergency numbers, the 2-hour return window and decisions that fail (FR-CALLSCREEN-010..012, 031, 032). */
class EmergencyTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun rig(policy: CallPolicy?) = CallsRig(tmp.newFolder(), policy)

    /** The fixture F: `EXPLICIT_LIST` with `+34600000001`, region `ES`. */
    private fun f() = rig(policy(EXPLICIT_LIST, "+34600000001"))

    private val notAllowed = "+34600000002"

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
        val r = f()
        r.emergency.extra += "+49 110"

        assertEquals(listOf(A, B), listOf(r.out("+49 110"), r.out("999")))
    }

    @Test
    fun `TC-019 a non emergency call opens no return window`() {
        val r = f()
        r.out("+34600000001")
        r.out("+34600000005")

        r.at(10 * SECOND)

        assertEquals(B, r.inc(notAllowed))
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

    @Test
    fun `TC-054 incoming calls ring 10 minutes after dialing an emergency call that never signals an end`() {
        val r = f()
        r.out("112")

        r.at(10 * MINUTE)

        assertEquals(listOf(A, A), listOf(r.inc(notAllowed), r.inc(null)))
    }

    @Test
    fun `TC-018 TC-055 the window is open at 1h59m59s and closed at 2h00m01s, hidden callers included`() {
        val r = f()
        r.out("112")

        r.at(1 * HOUR + 59 * MINUTE + 59 * SECOND)
        val inside = listOf(r.inc(notAllowed), r.inc(null))
        r.at(2 * HOUR + 1 * SECOND)
        val outside = listOf(r.inc(notAllowed), r.inc(null))

        assertEquals(listOf(A, A, B, B), inside + outside)
    }

    @Test
    fun `TC-056 the window lets calls in in every restricted mode and OFF is unaffected after it`() {
        val modes = listOf(policy(OFF), policy(ALL_CONTACTS), policy(EXPLICIT_LIST, "+34600000001"))
        val verdicts = modes.map { p ->
            val r = rig(p)
            r.out("112")
            r.at(30 * MINUTE)
            val inside = r.inc(notAllowed)
            r.at(2 * HOUR + 1 * SECOND)
            inside to r.inc(notAllowed)
        }

        assertEquals(listOf(A to A, A to B, A to B), verdicts)
    }

    @Test
    fun `TC-057 no emergency call, allowed, blocked or unrecognised outgoing calls open no window`() {
        val none = f().run {
            at(10 * SECOND)
            inc(notAllowed)
        }
        val allowedAndBlocked = f().run {
            out("+34600000001")
            at(1 * SECOND)
            out("+34600000009")
            at(10 * SECOND)
            inc(notAllowed)
        }
        val unrecognised = f().run {
            out("999")
            at(10 * SECOND)
            inc(notAllowed)
        }

        assertEquals(listOf(B, B, B), listOf(none, allowedAndBlocked, unrecognised))
    }

    @Test
    fun `TC-058 a policy change neither closes nor extends the window`() {
        val r = f()
        r.out("112")
        r.at(1 * HOUR)
        val beforeChange = r.inc(notAllowed)
        r.screener.replacePolicy(policy(ALL_CONTACTS))

        r.at(1 * HOUR + 30 * MINUTE)
        val afterChange = r.inc(notAllowed)
        r.at(2 * HOUR + 1 * SECOND)
        val afterWindow = r.inc(notAllowed)

        assertEquals(listOf(A, A, B), listOf(beforeChange, afterChange, afterWindow))
    }

    @Test
    fun `TC-020 TC-059 a second emergency dial restarts the window from that dial, not added to the first`() {
        val r = f()
        r.out("112")
        r.at(1 * HOUR + 30 * MINUTE)
        r.out("911")

        r.at(2 * HOUR + 1 * SECOND)
        val pastFirstEnd = r.inc(notAllowed)
        r.at(3 * HOUR + 29 * MINUTE + 59 * SECOND)
        val beforeNewEnd = r.inc(notAllowed)
        r.at(3 * HOUR + 30 * MINUTE + 1 * SECOND)
        val afterNewEnd = r.inc(notAllowed)

        assertEquals(listOf(A, A, B), listOf(pastFirstEnd, beforeNewEnd, afterNewEnd))
    }

    @Test
    fun `TC-060 a dial at the very edge of the window restarts it for 2 hours from that dial`() {
        val r = f()
        r.out("112")
        r.at(1 * HOUR + 59 * MINUTE + 59 * SECOND)
        r.out("112")

        r.at(3 * HOUR + 59 * MINUTE)
        val inside = r.inc(notAllowed)
        r.at(3 * HOUR + 59 * MINUTE + 59 * SECOND + 2 * SECOND)
        val outside = r.inc(notAllowed)

        assertEquals(listOf(A, B), listOf(inside, outside))
    }

    @Test
    fun `TC-060 a dial after the window has closed opens a fresh window of its own`() {
        val r = f()
        r.out("112")
        r.at(2 * HOUR + 1 * SECOND)
        val closed = r.inc(notAllowed)
        r.out("112")

        r.at(2 * HOUR + 10 * MINUTE + 1 * SECOND)

        assertEquals(listOf(B, A), listOf(closed, r.inc(notAllowed)))
    }

    @Test
    fun `TC-061 a non emergency call inside the window does not restart it`() {
        val r = f()
        r.out("112")
        r.at(1 * HOUR)
        r.out("+34600000001")

        r.at(2 * HOUR + 1 * SECOND)

        assertEquals(B, r.inc(notAllowed))
    }

    @Test
    fun `TC-066 an unreadable saved policy does not stop the emergency call nor the window`() {
        val dir = tmp.newFolder()
        File(dir, POLICY_FILE).writeText("\u0000\u00ffgarbage\u0001")
        val r = CallsRig(dir, policy = null)

        val dial = r.out("112")
        r.at(1 * HOUR)

        assertEquals(listOf(A, A, listOf(POLICY_FILE, WINDOW_FILE)), listOf(dial, r.inc(null), r.storage()))
    }

    @Test
    fun `TC-066 a throwing agenda in ALL_CONTACTS does not stop the emergency call nor the window`() {
        val r = rig(policy(ALL_CONTACTS))
        r.contacts.failing = true

        val dial = r.out("112")
        r.at(1 * HOUR)

        assertEquals(listOf(A, A), listOf(dial, r.inc(null)))
    }

    @Test
    fun `TC-066 an unreadable window file at start is no window and does not throw`() {
        val dir = tmp.newFolder()
        File(dir, WINDOW_FILE).writeText("\u0000\u00ffgarbage\u0001")
        val r = CallsRig(dir, policy(EXPLICIT_LIST, "+34600000001"))

        assertEquals(B, r.inc(notAllowed))
    }

    @Test
    fun `TC-067 a clock set backwards keeps the window open until the stored end and forward past it closes it`() {
        val r = f()
        r.out("112")

        r.clock.nowMs = T0 - 1 * HOUR
        val backwards = r.inc(notAllowed)
        r.at(2 * HOUR + 1 * SECOND)
        val forward = r.inc(notAllowed)

        assertEquals(listOf(A, B), listOf(backwards, forward))
    }

    @Test
    fun `TC-067 a dial with the clock set backwards does not make the window end earlier than stored`() {
        val r = f()
        r.out("112")
        r.clock.nowMs = T0 - 1 * HOUR
        r.out("112")

        r.at(1 * HOUR + 30 * MINUTE)
        val beforeStoredEnd = r.inc(notAllowed)
        r.at(2 * HOUR + 1 * SECOND)
        val afterStoredEnd = r.inc(notAllowed)

        assertEquals(listOf(A, B), listOf(beforeStoredEnd, afterStoredEnd))
    }

    @Test
    fun `TC-067 incoming decisions racing with a new emergency dial get a legal verdict and then all allow`() {
        val r = f()
        r.out("112")
        r.at(1 * HOUR + 59 * MINUTE + 59 * SECOND)
        val pool = Executors.newFixedThreadPool(9)
        val start = CountDownLatch(1)
        val racing = try {
            val incoming = (1..8).map { pool.submit(Callable { start.await(); r.inc(notAllowed) }) }
            val dial = pool.submit(Callable { start.await(); r.out("112") })
            start.countDown()
            dial.get(5, TimeUnit.SECONDS)
            incoming.map { it.get(5, TimeUnit.SECONDS) }
        } finally {
            pool.shutdownNow()
        }
        val legal = racing.all { it == A || it == B }

        r.at(3 * HOUR + 59 * MINUTE + 58 * SECOND)
        val after = (1..8).map { r.inc(notAllowed) }

        assertEquals(true to List(8) { A }, legal to after)
    }
}

package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.Callable
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** The decision per mode, direction and hidden caller (FR-CALLSCREEN-001..004, 007). */
class DecisionModesTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun rig(policy: CallPolicy) = CallsRig(tmp.newFolder(), policy)

    @Test
    fun `TC-001 with OFF every call is allowed, hidden callers too`() {
        val r = rig(policy(OFF))

        assertEquals(
            List(4) { A },
            listOf(r.out("+34600000009"), r.out("600 00 00 09"), r.inc("+34600000009"), r.inc(null)),
        )
    }

    @Test
    fun `TC-002 an explicit list allows a listed number dialled nationally and blocks its neighbour`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))

        assertEquals(listOf(A, B), listOf(r.out("600 00 00 01"), r.out("600 00 00 02")))
    }

    @Test
    fun `TC-003 outgoing numbers that cannot be normalized are blocked without throwing`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))

        assertEquals(List(4) { B }, listOf("*#06#", "", "abc", "12").map { r.out(it) })
    }

    // The silent flags of a block (no ring, no notification, no call log) are set by the Android adapter, which the JVM
    // tests cannot run; the README manual checklist covers them (TC-051).
    @Test
    fun `TC-004 an explicit list lets a listed caller ring and rejects another`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))

        assertEquals(listOf(A, B), listOf(r.inc("+34600000001"), r.inc("+34600000002")))
    }

    @Test
    fun `TC-005 with all contacts an incoming number that cannot be normalized is blocked`() {
        val r = rig(policy(ALL_CONTACTS))
        r.contacts.entries += "+34600000001"

        assertEquals(B, r.inc("xyz"))
    }

    @Test
    fun `TC-006 a hidden caller is blocked in both restricted modes`() {
        val verdicts = listOf(policy(EXPLICIT_LIST, "+34600000001"), policy(ALL_CONTACTS)).flatMap { p ->
            val r = rig(p)
            r.contacts.entries += "+34600000001"
            // The adapter passes null for a missing handle and for private, unknown or restricted presentations.
            listOf(r.inc(null), r.inc(""))
        }

        assertEquals(List(4) { B }, verdicts)
    }

    @Test
    fun `TC-010 an explicit list ignores the agenda and does not read it`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001"))
        r.contacts.entries += "+34600000002"

        val verdicts = listOf(r.out("+34600000002"), r.inc("+34600000002"))

        assertEquals(listOf(B, B) to 0, verdicts to r.contacts.reads.get())
    }

    @Test
    fun `TC-053 a large agenda gives the right verdicts in sequence and concurrently with a change`() {
        val r = rig(policy(ALL_CONTACTS))
        (0 until 200).forEach { i ->
            r.contacts.entries += "+3461%07d".format(i)
            r.contacts.entries += "62%07d".format(i)
            r.contacts.entries += "0034 63%07d".format(i)
        }
        val sequential = (0 until 100).map { i ->
            when (i % 4) {
                0 -> r.out("+3461%07d".format(i)) to A
                1 -> r.inc("+3462%07d".format(i)) to A
                2 -> r.out("+3469%07d".format(i)) to B
                else -> r.out("112") to A
            }
        }

        val changing = "+34619999999"
        r.contacts.entries += changing
        val pool = Executors.newFixedThreadPool(8)
        val start = CountDownLatch(1)
        val tasks = (0 until 8).map { i ->
            pool.submit(
                Callable {
                    start.await()
                    listOf(
                        "emergency" to r.out("112"),
                        "stable" to r.inc("+3463%07d".format(i)),
                        "changing" to r.out(changing),
                    )
                },
            )
        }
        start.countDown()
        r.contacts.entries -= changing
        val concurrent = tasks.flatMap { it.get(10, TimeUnit.SECONDS) }
        pool.shutdown()
        val wrong = sequential.filter { (got, expected) -> got != expected } +
            concurrent.filter { (kind, got) -> kind != "changing" && got != A }

        assertEquals(emptyList<Any>(), wrong)
    }
}
